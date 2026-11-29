//! "Hide for a while": tuck the island away for a film, a presentation or
//! work that needs quiet, and have it come back by itself.
//!
//! How long: 15 min / 30 min / 1 h / 2 h, until you bring it back, or
//! "until I switch apps" (it stays away while the app in front now stays in
//! front: a film in a window, a slideshow, a game that is not fullscreen).
//!
//! While hidden, alert sounds and Windows notifications can be silenced
//! (Settings → General), the tray icon carries a status dot and says when the
//! island is back, and Claude needing you can bring it back early.
//! Showing the island yourself (hotkey, tray, a module hotkey) ends it.
//! A timed or "until I bring it back" hide survives a restart of Atoll.

use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::menu::MenuItem;
use tauri::{AppHandle, Emitter, Manager, Wry};

use crate::windows::ISLAND;
use crate::AppState;

/// The lengths offered in Settings and the tray ("app" = until I switch apps).
pub const CHOICES: &[&str] = &["15", "30", "60", "120", "app", "manual"];
pub const DEFAULT_CHOICE: &str = "30";
pub const DEFAULT_HOTKEY: &str = "Ctrl+Alt+KeyH";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Until {
    /// Back at this time (ms since the epoch).
    Time { at: u64 },
    /// Back when the user brings it back.
    Manual,
    /// Back once another app comes to the front.
    App { pid: u32, name: String },
}

#[derive(Default)]
struct Snooze {
    until: Option<Until>,
    since: u64,
    /// Alerts silenced while hidden.
    silenced: u32,
}

static STATE: Mutex<Snooze> = Mutex::new(Snooze { until: None, since: 0, silenced: 0 });
/// The last real app in front (not Atoll, the desktop or the taskbar), so
/// "until I switch apps" from the tray menu means the app you were in.
static LAST_APP: Mutex<Option<(u32, String)>> = Mutex::new(None);
static TRAY_ITEM: Mutex<Option<MenuItem<Wry>>> = Mutex::new(None);
static TRAY_TEXT: Mutex<String> = Mutex::new(String::new());

#[derive(Clone, Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SnoozeView {
    pub active: bool,
    /// "time" | "manual" | "app" | "" (not hidden)
    pub kind: &'static str,
    /// When it comes back (timed hides only), ms since the epoch.
    pub until_ms: Option<u64>,
    /// The app it waits for you to leave ("app" hides only).
    pub app: Option<String>,
    pub since: u64,
    pub silenced: u32,
    /// "back in 23 min", "until you bring it back", "until you leave VLC".
    pub label: String,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ---------- pure parts (tested below) ----------

/// Turn a choice ("30", "manual", "app", any minutes 1..=1440) into a hide.
/// "app" with no app known falls back to an hour.
pub fn parse(choice: &str, now: u64, front: Option<(u32, String)>) -> Option<Until> {
    match choice {
        "manual" => Some(Until::Manual),
        "app" => Some(match front {
            Some((pid, name)) => Until::App { pid, name },
            None => Until::Time { at: now + 60 * 60_000 },
        }),
        m => {
            let min: u64 = m.trim().parse().ok()?;
            (1..=24 * 60).contains(&min).then(|| Until::Time { at: now + min * 60_000 })
        }
    }
}

/// Is the hide over? `front_pid` is the real app in front now, if any.
pub fn over(until: &Until, now: u64, front_pid: Option<u32>) -> bool {
    match until {
        Until::Time { at } => *at <= now,
        Until::Manual => false,
        Until::App { pid, .. } => front_pid.is_some_and(|p| p != *pid),
    }
}

/// "3 min", "1 h", "1 h 20 min" (rounded up to the minute).
pub fn span(ms: u64) -> String {
    let min = ms.div_ceil(60_000).max(1);
    match (min / 60, min % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

pub fn describe(until: &Until, now: u64) -> String {
    match until {
        Until::Time { at } => format!("back in {}", span(at.saturating_sub(now))),
        Until::Manual => "until you bring it back".into(),
        Until::App { name, .. } => format!("until you leave {name}"),
    }
}

/// A friendlier name for a program ("msedge" → "Edge", "vlc" → "VLC").
pub fn app_name(exe_stem: &str) -> String {
    let known = [
        ("msedge", "Edge"),
        ("chrome", "Chrome"),
        ("firefox", "Firefox"),
        ("brave", "Brave"),
        ("opera", "Opera"),
        ("vlc", "VLC"),
        ("mpc-hc64", "MPC-HC"),
        ("mpc-hc", "MPC-HC"),
        ("wmplayer", "Media Player"),
        ("microsoft.media.player", "Media Player"),
        ("powerpnt", "PowerPoint"),
        ("winword", "Word"),
        ("excel", "Excel"),
        ("obs64", "OBS"),
        ("zoom", "Zoom"),
        ("ms-teams", "Teams"),
        ("code", "VS Code"),
    ];
    let lower = exe_stem.to_lowercase();
    if let Some((_, nice)) = known.iter().find(|(k, _)| *k == lower) {
        return nice.to_string();
    }
    let mut c = exe_stem.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => "this app".into(),
    }
}

pub fn clean_choice(c: &str) -> String {
    if CHOICES.contains(&c) { c.to_string() } else { DEFAULT_CHOICE.to_string() }
}

// ---------- the app in front ----------

/// The real app in front: not Atoll, not the desktop or taskbar, not a
/// passing tool window (the snip overlay, Alt+Tab).
fn front_app() -> Option<(u32, String)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowThreadProcessId, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(
            class.as_str(),
            "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "XamlExplorerHostIslandWindow"
        ) {
            return None;
        }
        if GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0 {
            return None;
        }
        let mut name = String::new();
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if !process.is_null() {
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) != 0 {
                let path = String::from_utf16_lossy(&buf[..len as usize]);
                name = std::path::Path::new(&path).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            }
            CloseHandle(process);
        }
        // Explorer windows count as an app; the shell itself was filtered above.
        Some((pid, app_name(&name)))
    }
}

// ---------- state ----------

pub fn active() -> bool {
    STATE.lock().unwrap().until.is_some()
}

pub fn view() -> SnoozeView {
    let s = STATE.lock().unwrap();
    let now = now_ms();
    match &s.until {
        None => SnoozeView { active: false, kind: "", until_ms: None, app: None, since: 0, silenced: 0, label: String::new() },
        Some(u) => SnoozeView {
            active: true,
            kind: match u {
                Until::Time { .. } => "time",
                Until::Manual => "manual",
                Until::App { .. } => "app",
            },
            until_ms: match u {
                Until::Time { at } => Some(*at),
                _ => None,
            },
            app: match u {
                Until::App { name, .. } => Some(name.clone()),
                _ => None,
            },
            since: s.since,
            silenced: s.silenced,
            label: describe(u, now),
        },
    }
}

/// For the tray tooltip: "hidden, back in 23 min".
pub fn tray_label() -> Option<String> {
    let v = view();
    v.active.then(|| {
        let held = if v.silenced > 0 { format!(" · {} alert{} silenced", v.silenced, if v.silenced == 1 { "" } else { "s" }) } else { String::new() };
        format!("hidden {}{held}", v.label.replacen("back in", "for another", 1))
    })
}

fn file() -> std::path::PathBuf {
    crate::paths::local_dir().join("snooze.json")
}

#[derive(Serialize, Deserialize)]
struct Saved {
    until: Until,
    since: u64,
}

fn save() {
    let s = STATE.lock().unwrap();
    match &s.until {
        // "Until I switch apps" means this run of that app: not kept.
        Some(u) if !matches!(u, Until::App { .. }) => {
            if let Ok(json) = serde_json::to_vec(&Saved { until: u.clone(), since: s.since }) {
                let _ = std::fs::create_dir_all(crate::paths::local_dir());
                let _ = std::fs::write(file(), json);
            }
        }
        _ => {
            let _ = std::fs::remove_file(file());
        }
    }
}

/// At start-up: pick up a hide that is still running. True if the island
/// should stay hidden.
pub fn restore() -> bool {
    let Ok(bytes) = std::fs::read(file()) else { return false };
    let Ok(saved) = serde_json::from_slice::<Saved>(&bytes) else {
        let _ = std::fs::remove_file(file());
        return false;
    };
    if matches!(saved.until, Until::App { .. }) || over(&saved.until, now_ms(), None) {
        let _ = std::fs::remove_file(file());
        return false;
    }
    *STATE.lock().unwrap() = Snooze { until: Some(saved.until), since: saved.since, silenced: 0 };
    true
}

fn emit(app: &AppHandle) {
    let _ = app.emit("snooze", view());
    update_tray_item();
    crate::system::update_tray(app);
}

// ---------- actions ----------

/// Hide the island. `choice` is one of CHOICES, a number of minutes, or
/// "default" (Settings → General → Hide for).
pub fn hide(app: &AppHandle, choice: &str) {
    let choice = if choice == "default" {
        app.state::<AppState>().settings.lock().unwrap().hide.length.clone()
    } else {
        choice.to_string()
    };
    let front = front_app().or_else(|| LAST_APP.lock().unwrap().clone());
    let Some(until) = parse(&choice, now_ms(), front) else { return };
    println!("[atoll] island hidden {}", describe(&until, now_ms()));
    *STATE.lock().unwrap() = Snooze { until: Some(until), since: now_ms(), silenced: 0 };
    crate::system::forget_fullscreen_hide();
    if let Some(win) = app.get_webview_window(ISLAND) {
        let _ = win.hide();
    }
    crate::backdrop::poke();
    save();
    emit(app);
}

/// Bring the island back (time's up, the tray, the hotkey, Claude needs you).
/// Stays hidden if a fullscreen app is in front and that setting is on.
pub fn wake(app: &AppHandle) {
    if STATE.lock().unwrap().until.take().is_none() {
        return;
    }
    println!("[atoll] island back");
    save();
    crate::system::show_unless_fullscreen(app);
    emit(app);
}

/// The user showed the island some other way: the hide is over, nothing to show.
pub fn clear(app: &AppHandle) {
    if STATE.lock().unwrap().until.take().is_none() {
        return;
    }
    save();
    emit(app);
}

/// The hotkey: hide for the usual length, or bring it back if hidden.
pub fn toggle(app: &AppHandle) {
    if active() { wake(app) } else { hide(app, "default") }
}

/// Called by alerts::fire for every real alert while hidden. Returns true if
/// the alert should be silenced (no sound, no notification, no flash).
pub fn on_alert(app: &AppHandle, kind: crate::alerts::Kind) -> bool {
    if !active() {
        return false;
    }
    let _ = kind; // Claude needing you already woke it (alerts::fire) if that is on.
    let h = app.state::<AppState>().settings.lock().unwrap().hide.clone();
    if !h.silence {
        return false;
    }
    STATE.lock().unwrap().silenced += 1;
    emit(app);
    true
}

// ---------- tray ----------

/// The tray's "Bring the island back" item (created in lib.rs).
pub fn set_tray_item(item: MenuItem<Wry>) {
    *TRAY_ITEM.lock().unwrap() = Some(item);
    update_tray_item();
}

fn update_tray_item() {
    let v = view();
    let text = if v.active {
        match v.kind {
            "time" => format!("Bring the island back ({})", v.label.replacen("back in ", "", 1) + " left"),
            _ => "Bring the island back".to_string(),
        }
    } else {
        "Bring the island back".to_string()
    };
    let key = format!("{}|{text}", v.active);
    {
        let mut last = TRAY_TEXT.lock().unwrap();
        if *last == key {
            return;
        }
        *last = key;
    }
    if let Some(item) = TRAY_ITEM.lock().unwrap().as_ref() {
        let _ = item.set_text(text);
        let _ = item.set_enabled(v.active);
    }
}

// ---------- watcher ----------

/// Once a second: remember the app in front, end a hide that is over, and
/// keep the island hidden while hiding (it is shown at start-up).
pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("snooze".into())
        .spawn(move || loop {
            std::thread::sleep(Duration::from_secs(1));
            let front = front_app();
            if front.is_some() {
                *LAST_APP.lock().unwrap() = front.clone();
            }
            let until = STATE.lock().unwrap().until.clone();
            let Some(until) = until else { continue };
            if over(&until, now_ms(), front.map(|f| f.0)) {
                let app2 = app.clone();
                let _ = app.run_on_main_thread(move || wake(&app2));
                continue;
            }
            if let Some(win) = app.get_webview_window(ISLAND) {
                if win.is_visible().unwrap_or(false) && active() {
                    let _ = win.hide();
                    crate::backdrop::poke();
                }
            }
            update_tray_item();
            crate::system::update_tray(&app);
        })
        .expect("could not start the snooze thread");
}

// ---------- commands ----------

#[tauri::command]
pub fn snooze_status() -> SnoozeView {
    view()
}

#[tauri::command]
pub fn snooze_hide(app: AppHandle, choice: String) {
    hide(&app, &choice);
}

#[tauri::command]
pub fn snooze_wake(app: AppHandle) {
    wake(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;

    #[test]
    fn parses_choices() {
        assert_eq!(parse("30", NOW, None), Some(Until::Time { at: NOW + 30 * 60_000 }));
        assert_eq!(parse("120", NOW, None), Some(Until::Time { at: NOW + 120 * 60_000 }));
        assert_eq!(parse("manual", NOW, None), Some(Until::Manual));
        assert_eq!(parse("app", NOW, Some((42, "VLC".into()))), Some(Until::App { pid: 42, name: "VLC".into() }));
        // No app known: an hour instead.
        assert_eq!(parse("app", NOW, None), Some(Until::Time { at: NOW + 60 * 60_000 }));
        assert_eq!(parse("0", NOW, None), None);
        assert_eq!(parse("2000", NOW, None), None);
        assert_eq!(parse("soon", NOW, None), None);
    }

    #[test]
    fn knows_when_it_is_over() {
        let t = Until::Time { at: NOW + 1000 };
        assert!(!over(&t, NOW, None));
        assert!(over(&t, NOW + 1000, None));
        assert!(!over(&Until::Manual, u64::MAX, Some(1)));
        let a = Until::App { pid: 7, name: "VLC".into() };
        assert!(!over(&a, NOW, Some(7)), "same app in front");
        assert!(!over(&a, NOW, None), "desktop / taskbar / Atoll in front");
        assert!(over(&a, NOW, Some(8)), "another app in front");
    }

    #[test]
    fn describes_time_left() {
        assert_eq!(span(1), "1 min");
        assert_eq!(span(60_000), "1 min");
        assert_eq!(span(60_001), "2 min");
        assert_eq!(span(60 * 60_000), "1 h");
        assert_eq!(span(80 * 60_000), "1 h 20 min");
        assert_eq!(describe(&Until::Time { at: NOW + 23 * 60_000 }, NOW), "back in 23 min");
        assert_eq!(describe(&Until::Manual, NOW), "until you bring it back");
        assert_eq!(describe(&Until::App { pid: 1, name: "VLC".into() }, NOW), "until you leave VLC");
    }

    #[test]
    fn names_apps_nicely() {
        assert_eq!(app_name("msedge"), "Edge");
        assert_eq!(app_name("VLC"), "VLC");
        assert_eq!(app_name("spotify"), "Spotify");
        assert_eq!(app_name(""), "this app");
    }

    #[test]
    fn cleans_choices() {
        assert_eq!(clean_choice("60"), "60");
        assert_eq!(clean_choice("app"), "app");
        assert_eq!(clean_choice("45"), DEFAULT_CHOICE);
    }

    /// Reads (never changes) the window in front: `cargo test probe_front_app -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn probe_front_app() {
        println!("front app: {:?}", front_app());
    }

    #[test]
    fn saved_hide_round_trips() {
        let json = serde_json::to_string(&Saved { until: Until::Time { at: 5 }, since: 1 }).unwrap();
        let back: Saved = serde_json::from_str(&json).unwrap();
        assert_eq!(back.until, Until::Time { at: 5 });
        let json = serde_json::to_string(&Saved { until: Until::Manual, since: 1 }).unwrap();
        assert_eq!(serde_json::from_str::<Saved>(&json).unwrap().until, Until::Manual);
    }
}
