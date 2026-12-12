// Is the screen in front of you on? An event reminder stays in the pill until
// the screen has been on for a few minutes after the event starts
// (src/lib/calendar.ts), so a reminder that comes due while you are away is
// still there when you come back.
//
// "On" = the display is on (or dimmed), the session is unlocked and the PC is
// not asleep. One hidden window hears all three:
// - RegisterPowerSettingNotification(GUID_CONSOLE_DISPLAY_STATE): Windows
//   sends the current state right after registering, then every change;
// - WTSRegisterSessionNotification: lock and unlock;
// - WM_POWERBROADCAST: suspend and resume.
// The spans of "on" time (the last 24 h, in memory only) go to the page as
// `screen-state`; `screen_state` returns them on request.

use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Spans that ended longer ago than this are dropped.
const KEEP_MS: f64 = 24.0 * 3600.0 * 1000.0;

#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct ScreenState {
    pub on: bool,
    /// When the screen was on, as wall-clock ms (like `Date.now()`):
    /// `[from, to]`, `to` null while it still is.
    pub spans: Vec<(f64, Option<f64>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Display(bool),
    Locked(bool),
    Asleep(bool),
}

pub struct Tracker {
    display: bool,
    locked: bool,
    asleep: bool,
    spans: Vec<(f64, Option<f64>)>,
}

impl Tracker {
    /// The app just started: you are most likely at the PC. Windows corrects
    /// the display state at once if not.
    pub fn new(now: f64) -> Self {
        Self { display: true, locked: false, asleep: false, spans: vec![(now, None)] }
    }

    pub fn on(&self) -> bool {
        self.display && !self.locked && !self.asleep
    }

    /// Apply a change; true when the screen went on or off.
    pub fn apply(&mut self, change: Change, now: f64) -> bool {
        let before = self.on();
        match change {
            Change::Display(v) => self.display = v,
            Change::Locked(v) => self.locked = v,
            Change::Asleep(v) => self.asleep = v,
        }
        let after = self.on();
        if before == after {
            return false;
        }
        if after {
            self.spans.push((now, None));
        } else if let Some(last) = self.spans.last_mut() {
            if last.1.is_none() {
                last.1 = Some(now.max(last.0));
            }
        }
        self.spans.retain(|(_, to)| to.map_or(true, |t| now - t <= KEEP_MS));
        true
    }

    pub fn state(&self) -> ScreenState {
        ScreenState { on: self.on(), spans: self.spans.clone() }
    }
}

fn wall_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

static TRACKER: Mutex<Option<Tracker>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();
/// Display notices heard so far (the probe checks the first one arrives).
static DISPLAY_NOTICES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn record(change: Change) {
    let now = wall_ms();
    let state = {
        let mut guard = TRACKER.lock().unwrap();
        let t = guard.get_or_insert_with(|| Tracker::new(now));
        if !t.apply(change, now) {
            return;
        }
        t.state()
    };
    eprintln!("[crest] screen {} ({change:?})", if state.on { "on" } else { "off" });
    if let Some(app) = APP.get() {
        let _ = app.emit("screen-state", state);
    }
}

#[tauri::command]
pub fn screen_state() -> ScreenState {
    TRACKER.lock().unwrap().get_or_insert_with(|| Tracker::new(wall_ms())).state()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn same_guid(a: &windows_sys::core::GUID, b: &windows_sys::core::GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

unsafe extern "system" fn wndproc(
    hwnd: windows_sys::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::System::Power::POWERBROADCAST_SETTING;
    use windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, PBT_POWERSETTINGCHANGE, WM_POWERBROADCAST,
        WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
    };
    match msg {
        WM_POWERBROADCAST => {
            let change = match wparam as u32 {
                PBT_POWERSETTINGCHANGE if lparam != 0 => {
                    let s = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
                    if same_guid(&s.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) && s.DataLength >= 4 {
                        // 0 off, 1 on, 2 dimmed.
                        let v = unsafe { std::ptr::read_unaligned(s.Data.as_ptr() as *const u32) };
                        DISPLAY_NOTICES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        Some(Change::Display(v != 0))
                    } else {
                        None
                    }
                }
                PBT_APMSUSPEND => Some(Change::Asleep(true)),
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => Some(Change::Asleep(false)),
                _ => None,
            };
            if let Some(c) = change {
                record(c);
            }
            return 1;
        }
        WM_WTSSESSION_CHANGE => {
            match wparam as u32 {
                WTS_SESSION_LOCK => record(Change::Locked(true)),
                WTS_SESSION_UNLOCK => record(Change::Locked(false)),
                _ => {}
            }
            return 0;
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Start listening (one hidden window and its message loop).
pub fn start(app: AppHandle) {
    let _ = APP.set(app);
    TRACKER.lock().unwrap().get_or_insert_with(|| Tracker::new(wall_ms()));
    spawn_window();
}

fn spawn_window() {
    let _ = std::thread::Builder::new().name("screen-watch".into()).spawn(|| unsafe {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::System::Power::RegisterPowerSettingNotification;
        use windows_sys::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
        use windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DispatchMessageW, GetMessageW, RegisterClassW, TranslateMessage, DEVICE_NOTIFY_WINDOW_HANDLE, MSG, WNDCLASSW,
        };
        let class = wide("CrestScreenWatchWindow");
        let instance = GetModuleHandleW(std::ptr::null());
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance;
        wc.lpszClassName = class.as_ptr();
        RegisterClassW(&wc);
        // A normal top-level window that is never shown (message-only windows
        // miss some broadcasts).
        let title = wide("Crest screen watch");
        let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), instance, std::ptr::null());
        if hwnd.is_null() {
            eprintln!("[crest] screen watch: could not create window");
            return;
        }
        if RegisterPowerSettingNotification(hwnd, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE) == 0 {
            eprintln!("[crest] screen watch: display notifications unavailable");
        }
        if WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) == 0 {
            eprintln!("[crest] screen watch: lock notifications unavailable");
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_follow_the_screen() {
        let mut t = Tracker::new(1_000.0);
        assert_eq!(t.state(), ScreenState { on: true, spans: vec![(1_000.0, None)] });
        // The first display notice says "on": nothing changes.
        assert!(!t.apply(Change::Display(true), 1_010.0));
        // [change, at, flipped, on]
        let rows = [
            (Change::Display(false), 5_000.0, true, false),  // display off
            (Change::Locked(true), 6_000.0, false, false),   // locked while off: still off
            (Change::Display(true), 7_000.0, false, false),  // display on at the lock screen: still off
            (Change::Locked(false), 8_000.0, true, true),    // unlocked: on
            (Change::Asleep(true), 9_000.0, true, false),    // sleep
            (Change::Display(false), 9_001.0, false, false), // display goes off while asleep
            (Change::Asleep(false), 20_000.0, false, false), // woke, display still off
            (Change::Display(true), 20_500.0, true, true),   // display on: on
        ];
        for (change, at, flipped, on) in rows {
            assert_eq!(t.apply(change, at), flipped, "{change:?} at {at}");
            assert_eq!(t.on(), on, "{change:?} at {at}");
        }
        assert_eq!(t.state().spans, vec![(1_000.0, Some(5_000.0)), (8_000.0, Some(9_000.0)), (20_500.0, None)]);
    }

    #[test]
    fn old_spans_are_dropped() {
        let mut t = Tracker::new(0.0);
        t.apply(Change::Display(false), 1_000.0);
        t.apply(Change::Display(true), KEEP_MS);
        t.apply(Change::Display(false), KEEP_MS + 500.0);
        // The first span ended less than 24 h ago: kept.
        assert_eq!(t.state().spans.len(), 2);
        t.apply(Change::Display(true), KEEP_MS + 2_000.0);
        assert_eq!(t.state().spans, vec![(KEEP_MS, Some(KEEP_MS + 500.0)), (KEEP_MS + 2_000.0, None)]);
    }

    /// Live: the hidden window registers and Windows sends the display state
    /// it promises right after registering. Changes nothing on screen.
    /// Run: cargo test -p crest --lib probe_screen_watch -- --ignored --nocapture
    #[test]
    #[ignore]
    fn probe_screen_watch() {
        TRACKER.lock().unwrap().get_or_insert_with(|| Tracker::new(wall_ms()));
        spawn_window();
        let start = std::time::Instant::now();
        while DISPLAY_NOTICES.load(std::sync::atomic::Ordering::Relaxed) == 0 && start.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let heard = DISPLAY_NOTICES.load(std::sync::atomic::Ordering::Relaxed);
        let state = screen_state();
        println!("display notices: {heard} after {:?}; state: {state:?}", start.elapsed());
        assert!(heard > 0, "no display notice within 5 s");
        assert!(state.on, "the screen is on while this runs");
    }

    #[test]
    fn the_wire_shape_matches_the_page() {
        let s = ScreenState { on: true, spans: vec![(1.0, Some(2.0)), (3.0, None)] };
        assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"on":true,"spans":[[1.0,2.0],[3.0,null]]}"#);
    }
}
