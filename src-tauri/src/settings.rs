//! User settings: one JSON file at `%APPDATA%\Crest\settings.json`.
//!
//! Rust owns the settings. The dashboard sends a full or partial object,
//! we merge it, clamp every value to a safe range, save it (debounced) and
//! broadcast the result to every window so the island updates live.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const CURRENT_VERSION: u32 = 6;

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    pub general: General,
    pub appearance: Appearance,
    pub modules: Modules,
    pub hotkeys: Hotkeys,
    pub alerts: Alerts,
    pub usage: Usage,
    pub chat_watcher: ChatWatcher,
    pub spotify: Spotify,
    pub clipboard: ClipboardSettings,
    pub whiteboard: Whiteboard,
    pub mascot: Mascot,
    pub claude: Claude,
    pub focus: Focus,
    pub calendar: Calendar,
    /// Hide for a while (snooze.rs).
    pub hide: HideSettings,
    /// Tab order in the expanded island (module keys). Home is always first.
    pub module_order: Vec<String>,
    // ---- search-clipboard: begin ----
    pub search: SearchSettings,
    // ---- search-clipboard: end ----
    // ---- ask-assistant: begin ----
    pub ask: AskSettings,
    // ---- ask-assistant: end ----
}

// ---- ask-assistant: begin ----
/// Ask, the AI assistant tab (src-tauri/src/ask.rs). The API key is NOT
/// stored here; it lives in Windows Credential Manager.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AskSettings {
    /// "gemini" | "groq" | "ollama": who answers first.
    pub provider: String,
    /// When the main cloud provider can't answer, use the other one (if it has a key).
    pub backup: bool,
    /// Gemini model id ("gemini-flash-latest" follows Google's newest Flash).
    pub model: String,
    /// Groq model id ("" = picked automatically).
    pub groq_model: String,
    /// Ollama model name ("" = the first one installed).
    pub ollama_model: String,
    /// Keep the chat on disk between restarts.
    pub keep_history: bool,
    /// Stage 3: what Ask may attach when you ask it to (each off until you switch it on).
    pub context_clipboard: bool,
    pub context_sessions: bool,
    pub context_screen: bool,
    /// Web search service for the Web button: "tavily" | "ollama".
    pub search_provider: String,
    /// Attach the screen or search the web by itself when the question asks
    /// for it (only what is switched on above / has a search key).
    pub auto_context: bool,
    /// When an answer finishes while Ask is closed, open it again (the
    /// compact window or the full tab, whichever the question came from).
    pub popup_on_done: bool,
    /// One-time defaults (the Ask hotkey) have been added.
    pub seeded: bool,
    /// Later one-time changes applied (2 = default model moved to Flash-Lite).
    /// Missing in older files = 0, so those changes still run once.
    #[serde(default)]
    pub seed_version: u32,
}

impl Default for AskSettings {
    fn default() -> Self {
        AskSettings {
            provider: "gemini".into(),
            backup: true,
            model: crate::ask::DEFAULT_MODEL.into(),
            groq_model: String::new(),
            ollama_model: String::new(),
            keep_history: true,
            context_clipboard: false,
            context_sessions: false,
            context_screen: false,
            search_provider: "tavily".into(),
            auto_context: true,
            popup_on_done: true,
            seeded: false,
            seed_version: 2,
        }
    }
}
// ---- ask-assistant: end ----

// ---- search-clipboard: begin ----
/// Universal search and the command palette (src-tauri/src/search).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SearchSettings {
    /// One-time defaults applied (the palette hotkey); see search::seed_settings.
    pub seeded: bool,
}
// ---- search-clipboard: end ----

/// Focus timer (module switch: `modules.focus`). The timer itself runs in
/// `focus.rs`; the sound at the end of a session is `alerts.timer`.
/// Hide for a while (src-tauri/src/snooze.rs).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct HideSettings {
    /// What the hotkey does: "15" | "30" | "60" | "120" minutes,
    /// "app" (until I switch apps) | "manual" (until I bring it back).
    pub length: String,
    /// No alert sounds or Windows notifications while hidden.
    pub silence: bool,
    /// Come back early when Claude needs you (a permission or a question).
    pub wake_for_claude: bool,
}

impl Default for HideSettings {
    fn default() -> Self {
        HideSettings { length: crate::snooze::DEFAULT_CHOICE.into(), silence: true, wake_for_claude: false }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Focus {
    /// One focus session, 5..=90 minutes.
    pub focus_min: u32,
    /// Short break after each session, 1..=30 minutes.
    pub break_min: u32,
    /// Long break, 5..=60 minutes ...
    pub long_min: u32,
    /// ... after every 2..=8 sessions.
    pub long_every: u32,
    /// Sessions run until you end them (the timer counts up).
    pub open_ended: bool,
    /// Do not disturb: during a focus session Atoll's own alerts follow the
    /// three rules below instead of interrupting you.
    pub dnd: bool,
    /// Finished tasks, chat replies and usage warnings:
    /// "hold" (shown together at the break) | "show" | "silent".
    pub finished: String,
    /// Errors: "hold" | "show" | "silent".
    pub errors: String,
    /// Permission requests (Claude is waiting): "quiet" (no sound or
    /// notification) | "show". They always appear, since Claude can't go on.
    pub permissions: String,
    /// Count it, and nudge you, when a listed app comes to the front. Never blocks.
    pub nudge: bool,
    /// App names or words in window titles, matched case-insensitively.
    pub nudge_apps: Vec<String>,
    /// Play Spotify on this PC when a session starts, pause it at the break.
    pub music: bool,
}

impl Default for Focus {
    fn default() -> Self {
        Focus {
            focus_min: 25,
            break_min: 5,
            long_min: 15,
            long_every: 4,
            open_ended: false,
            dnd: true,
            finished: "hold".into(),
            errors: "show".into(),
            permissions: "quiet".into(),
            nudge: false,
            nudge_apps: ["YouTube", "Netflix", "Discord", "Reddit", "Instagram", "TikTok"].iter().map(|s| s.to_string()).collect(),
            music: false,
        }
    }
}

impl Focus {
    fn sanitize(&mut self) {
        self.focus_min = self.focus_min.clamp(5, 90);
        self.break_min = self.break_min.clamp(1, 30);
        self.long_min = self.long_min.clamp(5, 60);
        self.long_every = self.long_every.clamp(2, 8);
        if !["hold", "show", "silent"].contains(&self.finished.as_str()) {
            self.finished = "hold".into();
        }
        if !["hold", "show", "silent"].contains(&self.errors.as_str()) {
            self.errors = "show".into();
        }
        if self.permissions != "show" {
            self.permissions = "quiet".into();
        }
        let mut seen: Vec<String> = Vec::new();
        self.nudge_apps = std::mem::take(&mut self.nudge_apps)
            .into_iter()
            .map(|a| a.trim().chars().take(60).collect::<String>())
            .filter(|a| {
                let key = a.to_lowercase();
                let fresh = !a.is_empty() && !seen.contains(&key);
                if fresh {
                    seen.push(key);
                }
                fresh
            })
            .take(30)
            .collect();
    }
}

/// What the Claude Code module shows and does (module switch: `modules.claude`).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Claude {
    /// Show what the agent is doing (file names, commands). Off = status only.
    pub live_activity: bool,
    /// Ask in the island before Claude Code runs a tool. Off = Claude Code asks itself.
    pub ask_permissions: bool,
    /// Play the "Task done" sound when a turn finishes.
    pub sound_on_done: bool,
    /// Pop the "finished" peek open when a turn finishes. Off = "Done" in the pill only.
    pub popup_on_done: bool,
    /// An error or "needs you" message clears itself after this many minutes
    /// (0 = stays until you clear it).
    pub clear_after_min: u32,
    /// "Done" (a finished turn) clears itself after this many seconds (0 = stays).
    pub done_clear_sec: u32,
    /// Also show Claude chats (claude.ai / desktop Chat tab) in the Agent tab.
    pub show_chats: bool,
    /// What the Agent tab shows: "auto" (Code while it's in use, else chats),
    /// "code" or "chat".
    pub chat_source: String,
}

impl Default for Claude {
    fn default() -> Self {
        Claude {
            live_activity: true,
            ask_permissions: true,
            sound_on_done: true,
            popup_on_done: true,
            clear_after_min: 15,
            done_clear_sec: 15,
            show_chats: true,
            chat_source: "auto".into(),
        }
    }
}

pub fn default_module_order() -> Vec<String> {
    ["claude", "ask", "spotify", "calendar", "clipboard", "whiteboard", "fileTray", "note", "focus", "mascot"].iter().map(|s| s.to_string()).collect()
}

/// Clipboard history (module switch: `modules.clipboard`).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ClipboardSettings {
    /// Keep unpinned history after Crest restarts (pinned items are always kept).
    pub persist: bool,
    /// 10..=200
    pub max_items: u32,
    pub images: bool,
    pub files: bool,
    /// Clicking an item pastes it into the app you were using (otherwise copy only).
    pub click_paste: bool,
    /// New copies are not recorded while paused.
    pub paused: bool,
    /// Never record copies that password managers mark as private.
    pub skip_private: bool,
    /// Store history and images encrypted with Windows DPAPI (your account only).
    pub encrypt: bool,
    // ---- search-clipboard: begin ----
    /// Mask API keys, tokens, passwords and card numbers; keep the real value DPAPI-encrypted.
    pub detect_secrets: bool,
    /// Forget items holding a secret after this many minutes (0 = never).
    pub secret_expiry_min: u32,
    /// Read the text in copied images (Windows OCR, on this PC only).
    pub ocr: bool,
    // ---- search-clipboard: end ----
}

impl Default for ClipboardSettings {
    fn default() -> Self {
        ClipboardSettings {
            persist: false,
            max_items: 50,
            images: true,
            files: true,
            click_paste: true,
            paused: false,
            skip_private: true,
            encrypt: false,
            detect_secrets: true,
            secret_expiry_min: 5,
            ocr: true,
        }
    }
}

/// Whiteboard (module switch: `modules.whiteboard`).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Whiteboard {
    /// Every Ctrl+C also lands on the board.
    pub auto_add_copies: bool,
    /// Clicking a card pastes it into the app you were using (otherwise copy only).
    pub click_paste: bool,
}

impl Default for Whiteboard {
    fn default() -> Self {
        Whiteboard { auto_add_copies: false, click_paste: true }
    }
}

/// Spotify module (module switch: `modules.spotify`). The refresh token is
/// NOT stored here; it lives in Windows Credential Manager.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Spotify {
    /// Read Spotify on this PC through Windows' media session (the Connect button).
    pub connected: bool,
    /// Client ID of your own Spotify developer app (public; PKCE needs no secret).
    /// Only needed for the optional device switching.
    pub client_id: String,
    pub lyrics: bool,
    /// Show what's playing in the collapsed island when Claude is idle.
    pub show_in_pill: bool,
    /// Thin progress line along the bottom of the collapsed island.
    pub progress_line: bool,
    /// What the collapsed music pill says: "track" (title · artist) or
    /// "lyrics" (the current synced line; falls back to the track).
    pub pill_text: String,
    /// Who gets the collapsed pill when Claude Code works while music plays:
    /// "claude" or "spotify". Needs-you and errors always show.
    pub pill_priority: String,
    /// Fixed 127.0.0.1 port for the sign-in redirect. Spotify's dashboard wants
    /// an explicit port, so the redirect URI you register must use this one.
    pub callback_port: u16,
}

pub const DEFAULT_CALLBACK_PORT: u16 = 43117;

impl Default for Spotify {
    fn default() -> Self {
        Spotify {
            connected: false,
            client_id: String::new(),
            lyrics: true,
            show_in_pill: true,
            progress_line: true,
            pill_text: "track".into(),
            pill_priority: "claude".into(),
            callback_port: DEFAULT_CALLBACK_PORT,
        }
    }
}

/// Google Calendar module (module switch: `modules.calendar`). The client
/// secret and refresh token are NOT stored here; they live in Windows
/// Credential Manager.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Calendar {
    /// Client ID of your own Google Cloud OAuth client ("Desktop app").
    pub client_id: String,
    /// Your on/off choice per calendar id; calendars not listed follow
    /// Google's own "show in my list" choice.
    pub shown: BTreeMap<String, bool>,
    /// How many days the island lists, today included (1..=14).
    pub days_ahead: u32,
    /// List events you declined (dimmed).
    pub show_declined: bool,
    /// Show the next event in the collapsed island this many minutes before
    /// it starts (0 = never).
    pub pill_minutes: u32,
    /// Music in the pill (song or lyrics) covers an event reminder (arbiter.rs).
    pub yield_to_music: bool,
    /// Claude Code's status in the pill (working, finished) covers an event reminder.
    pub yield_to_claude: bool,
}

impl Default for Calendar {
    fn default() -> Self {
        Calendar {
            client_id: String::new(),
            shown: BTreeMap::new(),
            days_ahead: 7,
            show_declined: false,
            pill_minutes: 10,
            yield_to_music: false,
            yield_to_claude: false,
        }
    }
}

/// How Atoll tells you something happened (module switch: `modules.alerts`).
/// Each event has its own sound, volume and Windows notification.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Alerts {
    /// Pulse the island in the event's colour.
    pub flash: bool,
    pub done: EventAlert,
    pub error: EventAlert,
    pub permission: EventAlert,
    pub usage: EventAlert,
    pub chat: EventAlert,
    pub timer: EventAlert,
    /// Warn once per window when the 5-hour usage passes this percentage.
    pub usage_threshold: u32,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct EventAlert {
    /// "chime" | "pop" | "bell" | "wood" | "none"
    pub sound: String,
    /// 0..=100
    pub volume: u32,
    /// Show a Windows notification.
    pub notify: bool,
}

impl EventAlert {
    fn new(sound: &str, volume: u32, notify: bool) -> Self {
        EventAlert { sound: sound.into(), volume, notify }
    }
    fn sanitize(&mut self) {
        if !SOUNDS.contains(&self.sound.as_str()) {
            self.sound = "chime".into();
        }
        self.volume = self.volume.min(100);
    }
}

impl Default for EventAlert {
    fn default() -> Self {
        EventAlert::new("chime", 70, true)
    }
}

pub const SOUNDS: [&str; 5] = ["chime", "pop", "bell", "wood", "none"];

/// Usage ring (module switch: `modules.usage_ring`).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Usage {
    pub show_in_pill: bool,
    /// "fiveHour" or "sevenDay": which window the pill ring shows.
    pub ring_window: String,
    /// Ask Anthropic for the usage percentages with Claude Code's own sign-in
    /// (the desktop app has no status line). Off = status line only.
    pub from_sign_in: bool,
}

/// Experimental Chat tab watcher (module switch: `modules.chat_watcher`).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatWatcher {
    /// Only alert while the Claude window is not the active window.
    pub only_when_unfocused: bool,
}

impl Default for Alerts {
    fn default() -> Self {
        // The design's defaults; usage and chat replies are Atoll's own events.
        Alerts {
            flash: true,
            done: EventAlert::new("chime", 70, true),
            error: EventAlert::new("bell", 80, true),
            permission: EventAlert::new("pop", 80, true),
            usage: EventAlert::new("bell", 60, true),
            chat: EventAlert::new("pop", 60, true),
            timer: EventAlert::new("chime", 60, false),
            usage_threshold: 90,
        }
    }
}

impl Default for Usage {
    fn default() -> Self {
        Usage { show_in_pill: true, ring_window: "fiveHour".into(), from_sign_in: true }
    }
}

impl Default for ChatWatcher {
    fn default() -> Self {
        ChatWatcher { only_when_unfocused: true }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct General {
    pub start_with_windows: bool,
    /// Show Atoll's icon in the taskbar's notification area.
    pub show_tray: bool,
    /// Hide the island while a fullscreen app (game, video) is in front.
    pub hide_fullscreen: bool,
    /// Interface language. English only for now.
    pub language: String,
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Appearance {
    /// "compact" | "standard" | "large" | "custom"
    pub preset: String,
    /// Overall size of the island, 25..=100 % (the whole island zooms, text stays sharp).
    pub scale: u32,
    /// Horizontal position of the island's centre, 0..=100 % of the screen width (50 = centre).
    pub position_x: u32,
    /// Gap between the top of the screen and the island, 0..=400 logical px.
    pub position_y: u32,
    /// Collapsed island with a status showing (logical px). Idle is one third of the width.
    pub collapsed_width: u32,
    pub collapsed_height: u32,
    /// Expanded panel (logical px).
    pub expanded_width: u32,
    pub expanded_height: u32,
    /// 0..=100 % of a full pill.
    pub roundness: u32,
    /// Glass opacity, 50..=100 %.
    pub opacity: u32,
    /// Background blur, 0..=48 px (0 = off, or clear glass when Liquid).
    pub blur: u32,
    /// "liquid" (refracting glass drawn by Atoll) | "frosted" (Windows' blur).
    pub glass: String,
    /// Liquid only: how far the rim bends what lies behind it, 0..=100 %.
    pub distortion: u32,
    /// Liquid only: rim light, colour split and saturation, 0..=100 %.
    pub liquid: u32,
    /// "follow" (Windows) | "dark" | "light"
    pub theme: String,
    pub accent: ColorChoice,
    pub busy: ColorChoice,
    pub done: ColorChoice,
    pub error: ColorChoice,
    /// 50..=200 %; durations are divided by this.
    pub animation_speed: u32,
    /// Replace movement with short fades.
    pub reduce_motion: bool,
    /// "primary" or a monitor name from the monitor list.
    pub monitor: String,
    /// The round side button beside the pill (one click opens Ask).
    pub orb: bool,
    /// "left" | "right": which side of the pill it sits on.
    pub orb_side: String,
    /// Outlines around the pill and the side button.
    pub outline: Outlines,
}

/// Outlines around the island (the pill, and its peeks and panel when
/// `keep_open`) and around the round side button.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Outlines {
    pub pill: Outline,
    pub orb: Outline,
    /// The side button copies the pill's outline. Turning this off in Settings
    /// starts the button's own outline from a copy of the pill's.
    pub orb_same: bool,
    /// The pill's outline stays while the island is open (peeks, panel, compact Ask).
    pub keep_open: bool,
}

/// One outline. Any colour is allowed: it is a line, not text, so no contrast rule.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Outline {
    pub on: bool,
    /// "custom" (`color`) | "accent" | "status" (follows Busy / Done / Error, else the accent).
    pub source: String,
    /// "#rrggbb", used when `source` is "custom".
    pub color: String,
    /// Thickness, 0.5..=8 logical px in steps of 0.5.
    pub width: f32,
    /// 0..=95 %: 0 is a solid line.
    pub transparency: u32,
    /// "solid" | "dashed" | "dotted" | "double"
    pub style: String,
    /// "inside" (on the edge, inwards) | "outside" (around the edge, `gap` away).
    pub placement: String,
    /// Outside only: space between the edge and the line, 0..=10 px.
    pub gap: u32,
    /// Soft light around the line in its colour, 0..=100 %.
    pub glow: u32,
}

/// A status or accent colour: a named preset, or a custom hex the UI has
/// checked for 4.5:1 contrast.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ColorChoice {
    pub preset: String,
    pub custom: String,
    pub custom_on: bool,
}

impl ColorChoice {
    fn preset(id: &str) -> Self {
        ColorChoice { preset: id.into(), custom: String::new(), custom_on: false }
    }
}

impl Default for ColorChoice {
    fn default() -> Self {
        ColorChoice::preset("")
    }
}

/// Pip, the mascot (module switch: `modules.mascot`).
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Mascot {
    /// "peri" | "mint" | "peach" | "lilac"
    pub tone: String,
    pub react_music: bool,
    pub react_pokes: bool,
    /// "none" | "headphones" | "beanie" | "glasses" | "bow" | "party"
    pub outfit: String,
    /// Pip wears headphones while music plays (over its outfit).
    pub headphones_with_music: bool,
    /// Pip falls asleep after the island has been quiet this many minutes (0 = never).
    pub nap_after: u32,
    /// Pip blinks now and then.
    pub blink: bool,
    /// Pip hops when it turns happy (e.g. Claude finished).
    pub celebrate: bool,
}

impl Default for Mascot {
    fn default() -> Self {
        Mascot {
            tone: "peri".into(),
            react_music: true,
            react_pokes: true,
            outfit: "none".into(),
            headphones_with_music: true,
            nap_after: 10,
            blink: true,
            celebrate: true,
        }
    }
}

/// One switch per module. Modules that are not built yet keep their switch
/// so the choice is remembered for when they ship.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Modules {
    pub claude: bool,
    pub alerts: bool,
    pub usage_ring: bool,
    pub chat_watcher: bool,
    pub spotify: bool,
    pub clipboard: bool,
    pub whiteboard: bool,
    pub file_tray: bool,
    pub note: bool,
    pub focus: bool,
    pub calendar: bool,
    pub mascot: bool,
    pub screen_question: bool,
    pub ask: bool, // ask-assistant
}

/// Global hotkeys as strings like "Ctrl+Alt+Space" (key part = KeyboardEvent.code).
/// Empty string = not set.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Hotkeys {
    pub toggle_island: String,
    pub expand_island: String,
    pub open_settings: String,
    /// Per-module hotkeys, keyed by the module's field name in `Modules`.
    pub modules: BTreeMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: CURRENT_VERSION,
            general: General::default(),
            appearance: Appearance::default(),
            modules: Modules::default(),
            hotkeys: Hotkeys::default(),
            alerts: Alerts::default(),
            usage: Usage::default(),
            chat_watcher: ChatWatcher::default(),
            spotify: Spotify::default(),
            clipboard: ClipboardSettings::default(),
            search: SearchSettings::default(), // search-clipboard
            ask: AskSettings::default(), // ask-assistant
            whiteboard: Whiteboard::default(),
            mascot: Mascot::default(),
            claude: Claude::default(),
            focus: Focus::default(),
            calendar: Calendar::default(),
            hide: HideSettings::default(),
            module_order: default_module_order(),
        }
    }
}

impl Default for General {
    fn default() -> Self {
        // A fresh install starts with Windows, so the island is still there after
        // a restart. Development builds don't: Windows would run them from target\debug.
        let start_with_windows = !cfg!(debug_assertions);
        General { start_with_windows, show_tray: true, hide_fullscreen: true, language: "en-GB".into() }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            preset: "standard".into(),
            scale: 85,
            position_x: 50,
            position_y: 8,
            collapsed_width: 384,
            collapsed_height: 40,
            expanded_width: 720,
            expanded_height: 440,
            roundness: 100,
            opacity: 85,
            blur: 24,
            glass: "liquid".into(),
            distortion: 60,
            liquid: 60,
            theme: "follow".into(),
            accent: ColorChoice::preset("peri"),
            busy: ColorChoice::preset("amber"),
            done: ColorChoice::preset("green"),
            error: ColorChoice::preset("red"),
            animation_speed: 100,
            reduce_motion: false,
            monitor: "primary".into(),
            orb: true,
            orb_side: "left".into(),
            outline: Outlines::default(),
        }
    }
}

impl Default for Outlines {
    fn default() -> Self {
        Outlines { pill: Outline::default(), orb: Outline::default(), orb_same: true, keep_open: true }
    }
}

impl Default for Outline {
    fn default() -> Self {
        Outline {
            on: false,
            source: "accent".into(),
            color: "#ffffff".into(),
            width: 1.5,
            transparency: 30,
            style: "solid".into(),
            placement: "inside".into(),
            gap: 2,
            glow: 0,
        }
    }
}

impl Outline {
    fn sanitize(&mut self) {
        let d = Outline::default();
        if !["custom", "accent", "status"].contains(&self.source.as_str()) {
            self.source = d.source;
        }
        self.color = self.color.trim().to_ascii_lowercase();
        if !is_hex_color(&self.color) {
            self.color = d.color;
        }
        self.width = if self.width.is_finite() { (self.width.clamp(0.5, 8.0) * 2.0).round() / 2.0 } else { d.width };
        self.transparency = self.transparency.min(95);
        if !["solid", "dashed", "dotted", "double"].contains(&self.style.as_str()) {
            self.style = d.style;
        }
        if !["inside", "outside"].contains(&self.placement.as_str()) {
            self.placement = d.placement;
        }
        self.gap = self.gap.min(10);
        self.glow = self.glow.min(100);
    }
}

impl Default for Modules {
    fn default() -> Self {
        Modules {
            claude: true,
            alerts: true,
            usage_ring: true,
            chat_watcher: false, // experimental, opt-in
            spotify: true,
            clipboard: true,
            whiteboard: true,
            file_tray: true,
            note: true,
            focus: true,
            calendar: true,
            mascot: true,
            screen_question: true,
            ask: true, // ask-assistant
        }
    }
}

impl Default for Hotkeys {
    fn default() -> Self {
        Hotkeys {
            toggle_island: "Ctrl+Alt+Space".into(),
            expand_island: "Ctrl+Alt+Period".into(),
            open_settings: "Ctrl+Alt+KeyS".into(),
            modules: default_module_hotkeys(),
        }
    }
}

/// Design defaults: clipboard V, note N, focus F, music P (all Ctrl+Alt).
fn default_module_hotkeys() -> BTreeMap<String, String> {
    [
        ("clipboard", "Ctrl+Alt+KeyV"),
        ("note", "Ctrl+Alt+KeyN"),
        ("focus", "Ctrl+Alt+KeyF"),
        ("spotify", "Ctrl+Alt+KeyP"),
        // Answer a permission request from anywhere (the island never takes focus).
        ("allowPermission", "Ctrl+Alt+KeyY"),
        ("denyPermission", "Ctrl+Alt+KeyX"),
        // Clear whatever message the island is showing.
        ("dismissMessage", "Ctrl+Alt+KeyD"),
        // Hide the island for a while (press again to bring it back).
        ("hideFor", "Ctrl+Alt+KeyH"),
    ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn fix_choice(c: &mut ColorChoice, presets: &[&str]) {
    if !presets.contains(&c.preset.as_str()) {
        c.preset = presets[0].into();
    }
    c.custom = c.custom.trim().chars().take(7).collect();
    if !is_hex_color(&c.custom) {
        c.custom_on = false;
    }
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}


impl Settings {
    /// Clamp every value into its allowed range so a bad file or a bug in
    /// the UI can never make the island unusable.
    pub fn sanitize(&mut self) {
        let a = &mut self.appearance;
        if !["compact", "standard", "large", "custom"].contains(&a.preset.as_str()) {
            a.preset = "custom".into();
        }
        a.scale = a.scale.clamp(25, 100);
        a.position_x = a.position_x.min(100);
        a.position_y = a.position_y.min(400);
        a.collapsed_width = a.collapsed_width.clamp(160, 560);
        a.collapsed_height = a.collapsed_height.clamp(28, 56);
        a.expanded_width = a.expanded_width.clamp(480, 960);
        a.expanded_height = a.expanded_height.clamp(280, 640);
        a.roundness = a.roundness.min(100);
        a.opacity = a.opacity.clamp(50, 100);
        a.blur = a.blur.min(48);
        if !["liquid", "frosted"].contains(&a.glass.as_str()) {
            a.glass = "liquid".into();
        }
        a.distortion = a.distortion.min(100);
        a.liquid = a.liquid.min(100);
        if !["follow", "dark", "light"].contains(&a.theme.as_str()) {
            a.theme = "follow".into();
        }
        fix_choice(&mut a.accent, &["peri", "teal", "orchid", "coral"]);
        fix_choice(&mut a.busy, &["amber", "orange"]);
        fix_choice(&mut a.done, &["green", "teal"]);
        fix_choice(&mut a.error, &["red", "pink"]);
        a.animation_speed = a.animation_speed.clamp(50, 200);
        if a.monitor.trim().is_empty() {
            a.monitor = "primary".into();
        }
        if !["left", "right"].contains(&a.orb_side.as_str()) {
            a.orb_side = "left".into();
        }
        a.outline.pill.sanitize();
        a.outline.orb.sanitize();
        if !["peri", "mint", "peach", "lilac"].contains(&self.mascot.tone.as_str()) {
            self.mascot.tone = "peri".into();
        }
        if !["none", "headphones", "beanie", "glasses", "bow", "party"].contains(&self.mascot.outfit.as_str()) {
            self.mascot.outfit = "none".into();
        }
        if ![0, 5, 10, 30].contains(&self.mascot.nap_after) {
            self.mascot.nap_after = 10;
        }
        let known = default_module_order();
        self.module_order.retain(|m| known.contains(m));
        self.module_order.dedup();
        for m in known {
            if !self.module_order.contains(&m) {
                self.module_order.push(m);
            }
        }
        self.hotkeys.modules.retain(|_, v| !v.trim().is_empty());
        for e in [
            &mut self.alerts.done,
            &mut self.alerts.error,
            &mut self.alerts.permission,
            &mut self.alerts.usage,
            &mut self.alerts.chat,
            &mut self.alerts.timer,
        ] {
            e.sanitize();
        }
        self.general.language = "en-GB".into();
        self.alerts.usage_threshold = self.alerts.usage_threshold.clamp(50, 100);
        // Spotify client IDs are 32 hex chars; keep only safe characters.
        self.spotify.client_id = self.spotify.client_id.trim().chars().filter(|c| c.is_ascii_alphanumeric()).take(64).collect();
        self.clipboard.max_items = self.clipboard.max_items.clamp(10, 200);
        self.clipboard.secret_expiry_min = self.clipboard.secret_expiry_min.min(24 * 60); // search-clipboard
        if self.spotify.callback_port < 1024 {
            self.spotify.callback_port = DEFAULT_CALLBACK_PORT;
        }
        if self.spotify.pill_text != "lyrics" {
            self.spotify.pill_text = "track".into();
        }
        if self.spotify.pill_priority != "spotify" {
            self.spotify.pill_priority = "claude".into();
        }
        if self.usage.ring_window != "sevenDay" {
            self.usage.ring_window = "fiveHour".into();
        }
        self.claude.clear_after_min = self.claude.clear_after_min.min(24 * 60);
        self.claude.done_clear_sec = self.claude.done_clear_sec.min(60 * 60);
        if !matches!(self.claude.chat_source.as_str(), "code" | "chat") {
            self.claude.chat_source = "auto".into();
        }
        self.focus.sanitize();
        // Google client IDs look like 1234-abc.apps.googleusercontent.com.
        self.calendar.client_id =
            self.calendar.client_id.trim().chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')).take(200).collect();
        self.calendar.days_ahead = self.calendar.days_ahead.clamp(1, 14);
        // ---- ask-assistant: begin ----
        self.ask.model = crate::ask::clean_model(&self.ask.model);
        if !["tavily", "ollama"].contains(&self.ask.search_provider.as_str()) {
            self.ask.search_provider = "tavily".into();
        }
        if !["gemini", "groq", "ollama"].contains(&self.ask.provider.as_str()) {
            self.ask.provider = "gemini".into();
        }
        self.ask.groq_model = crate::ask::clean_model_id(&self.ask.groq_model);
        self.ask.ollama_model = crate::ask::clean_model_id(&self.ask.ollama_model);
        // ---- ask-assistant: end ----
        self.calendar.pill_minutes = self.calendar.pill_minutes.min(60);
        self.hide.length = crate::snooze::clean_choice(&self.hide.length);
        self.calendar.shown.retain(|k, _| !k.is_empty() && k.len() <= 300);
        self.version = CURRENT_VERSION;
    }

    /// Apply a (partial) JSON object on top of these settings.
    pub fn merged(&self, patch: &Value) -> Result<Settings, String> {
        let mut base = serde_json::to_value(self).map_err(|e| e.to_string())?;
        merge(&mut base, patch);
        let mut next: Settings = serde_json::from_value(base).map_err(|e| format!("invalid settings: {e}"))?;
        next.sanitize();
        Ok(next)
    }
}

/// Deep-merge `patch` into `base` (objects merge, everything else replaces).
fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, p) => *b = p.clone(),
    }
}

pub fn path() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into()))
        .join("Crest")
        .join("settings.json")
}

/// Load from disk; a missing or broken file gives defaults (a broken one is
/// kept aside as `settings.json.broken` so nothing is silently lost).
pub fn load() -> Settings {
    let p = path();
    let raw: Option<Value> = std::fs::read_to_string(&p).ok().and_then(|text| match serde_json::from_str::<Value>(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            eprintln!("[atoll] settings.json unreadable ({e}); using defaults");
            let _ = std::fs::rename(&p, p.with_extension("json.broken"));
            None
        }
    });
    let mut s = match raw.as_ref().map(|v| serde_json::from_value::<Settings>(v.clone())) {
        Some(Ok(s)) => s,
        Some(Err(e)) => {
            eprintln!("[atoll] settings.json has an unexpected shape ({e}); using defaults");
            let _ = std::fs::rename(&p, p.with_extension("json.broken"));
            Settings::default()
        }
        None => Settings::default(),
    };
    if s.version < 2 {
        migrate_v1(&mut s);
    }
    if s.version < 3 {
        // v3 adds the Allow / Deny hotkeys.
        s.hotkeys.modules.entry("allowPermission".into()).or_insert_with(|| "Ctrl+Alt+KeyY".into());
        s.hotkeys.modules.entry("denyPermission".into()).or_insert_with(|| "Ctrl+Alt+KeyX".into());
    }
    if s.version < 4 {
        if let Some(old) = raw.as_ref().and_then(|v| v.get("alerts")) {
            migrate_alerts_v3(&mut s.alerts, old);
        }
    }
    if s.version < 5 {
        // v5 adds the Dismiss hotkey, unless that combination is already yours.
        let taken = s.hotkeys.modules.values().chain([&s.hotkeys.toggle_island, &s.hotkeys.expand_island, &s.hotkeys.open_settings]).any(|v| v.eq_ignore_ascii_case("Ctrl+Alt+KeyD"));
        if !taken {
            s.hotkeys.modules.entry("dismissMessage".into()).or_insert_with(|| "Ctrl+Alt+KeyD".into());
        }
    }
    if s.version < 6 {
        seed_hide_hotkey(&mut s);
    }
    crate::search::seed_settings(&mut s); // search-clipboard
    crate::ask::seed_settings(&mut s); // ask-assistant
    s.sanitize();
    s
}

/// v6 adds the Hide for a while hotkey, unless that combination is already yours.
fn seed_hide_hotkey(s: &mut Settings) {
    let hk = crate::snooze::DEFAULT_HOTKEY;
    let taken = s.hotkeys.modules.values().chain([&s.hotkeys.toggle_island, &s.hotkeys.expand_island, &s.hotkeys.open_settings]).any(|v| v.eq_ignore_ascii_case(hk));
    if !taken {
        s.hotkeys.modules.entry("hideFor".into()).or_insert_with(|| hk.into());
    }
}

/// Version 1 had a free background colour and transparency; version 2 uses
/// the design's opacity / blur / theme. Old hotkeys that were never changed
/// move to the design's defaults.
fn migrate_v1(s: &mut Settings) {
    s.appearance = Appearance::default();
    if s.hotkeys.open_settings == "Ctrl+Alt+Comma" {
        s.hotkeys.open_settings = "Ctrl+Alt+KeyS".into();
    }
    for (k, v) in default_module_hotkeys() {
        s.hotkeys.modules.entry(k).or_insert(v);
    }
}

/// Version 3 had one sound / toast switch for everything plus per-trigger
/// switches; version 4 has a sound, volume and notification per event.
fn migrate_alerts_v3(a: &mut Alerts, old: &Value) {
    let flag = |k: &str| old.get(k).and_then(Value::as_bool);
    let sound_on = flag("sound").unwrap_or(true);
    let toast_on = flag("toast").unwrap_or(true);
    if let Some(f) = flag("flash") {
        a.flash = f;
    }
    let volume = old.get("volume").and_then(Value::as_u64).map(|v| v.min(100) as u32);
    for (event, trigger) in [
        (&mut a.done, "onDone"),
        (&mut a.permission, "onAttention"),
        (&mut a.error, "onError"),
        (&mut a.usage, "onUsage"),
        (&mut a.chat, ""),
    ] {
        let wanted = trigger.is_empty() || flag(trigger).unwrap_or(true);
        if !sound_on || !wanted {
            event.sound = "none".into();
        }
        if !toast_on || !wanted {
            event.notify = false;
        }
        if let Some(v) = volume {
            event.volume = v;
        }
    }
}

pub fn save(s: &Settings) -> Result<(), String> {
    let p = path();
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn v6_seeds_the_hide_hotkey_unless_taken() {
        let mut s = Settings::default();
        s.hotkeys.modules.remove("hideFor");
        seed_hide_hotkey(&mut s);
        assert_eq!(s.hotkeys.modules.get("hideFor").map(String::as_str), Some("Ctrl+Alt+KeyH"));

        let mut s = Settings::default();
        s.hotkeys.modules.remove("hideFor");
        s.hotkeys.modules.insert("note".into(), "Ctrl+Alt+KeyH".into());
        seed_hide_hotkey(&mut s);
        assert!(!s.hotkeys.modules.contains_key("hideFor"), "kept the user's own Ctrl+Alt+H");

        // A cleared hotkey stays cleared.
        let mut s = Settings::default();
        s.hotkeys.modules.insert("hideFor".into(), String::new());
        seed_hide_hotkey(&mut s);
        assert_eq!(s.hotkeys.modules.get("hideFor").map(String::as_str), Some(""));
    }

    #[test]
    fn bad_hide_length_is_cleaned() {
        let mut s = Settings::default();
        s.hide.length = "forever!".into();
        s.sanitize();
        assert_eq!(s.hide.length, "30");
        assert!(s.hide.silence && !s.hide.wake_for_claude);
    }

    #[test]
    fn partial_patch_merges_and_clamps() {
        let s = Settings::default();
        let next = s
            .merged(&json!({ "appearance": { "collapsedWidth": 5000, "opacity": 10, "theme": "neon", "busy": { "preset": "nope", "custom": "#ABCDEF", "customOn": true } } }))
            .unwrap();
        assert_eq!(next.appearance.collapsed_width, 560);
        assert_eq!(next.appearance.scale, 85);
        assert_eq!(next.appearance.opacity, 50);
        assert_eq!(next.appearance.theme, "follow");
        assert_eq!(next.appearance.busy.preset, "amber");
        assert!(next.appearance.busy.custom_on);
        assert_eq!(next.appearance.done.preset, "green"); // untouched
        assert_eq!(next.hotkeys.toggle_island, "Ctrl+Alt+Space");
    }

    #[test]
    fn mascot_choices_fall_back_and_old_files_get_defaults() {
        let s = Settings::default()
            .merged(&json!({ "mascot": { "outfit": "tuxedo", "napAfter": 7 } }))
            .unwrap();
        assert_eq!((s.mascot.outfit.as_str(), s.mascot.nap_after), ("none", 10));
        let s = Settings::default()
            .merged(&json!({ "mascot": { "outfit": "party", "napAfter": 0, "blink": false } }))
            .unwrap();
        assert_eq!((s.mascot.outfit.as_str(), s.mascot.nap_after, s.mascot.blink), ("party", 0, false));
        assert!(s.mascot.celebrate && s.mascot.headphones_with_music);
        // A settings file from before outfits keeps its colour and gains the new defaults.
        let old: Settings = serde_json::from_value(json!({ "mascot": { "tone": "mint", "reactMusic": false, "reactPokes": true } })).unwrap();
        assert_eq!(old.mascot.tone, "mint");
        assert!(!old.mascot.react_music);
        assert_eq!((old.mascot.outfit.as_str(), old.mascot.nap_after), ("none", 10));
    }

    #[test]
    fn unknown_pill_choices_fall_back() {
        let mut s: Settings = serde_json::from_value(json!({ "spotify": { "pillText": "karaoke", "pillPriority": "both" } })).unwrap();
        s.sanitize();
        assert_eq!((s.spotify.pill_text.as_str(), s.spotify.pill_priority.as_str()), ("track", "claude"));
        let mut s: Settings = serde_json::from_value(json!({ "spotify": { "pillText": "lyrics", "pillPriority": "spotify" } })).unwrap();
        s.sanitize();
        assert_eq!((s.spotify.pill_text.as_str(), s.spotify.pill_priority.as_str()), ("lyrics", "spotify"));
    }

    #[test]
    fn focus_choices_are_clamped_and_cleaned() {
        let s = Settings::default()
            .merged(&json!({ "focus": {
                "focusMin": 500, "breakMin": 0, "longMin": 2, "longEvery": 99,
                "finished": "later", "errors": "silent", "permissions": "loud",
                "nudgeApps": ["  YouTube ", "youtube", "", "Discord"]
            } }))
            .unwrap();
        let f = &s.focus;
        assert_eq!((f.focus_min, f.break_min, f.long_min, f.long_every), (90, 1, 5, 8));
        assert_eq!((f.finished.as_str(), f.errors.as_str(), f.permissions.as_str()), ("hold", "silent", "quiet"));
        assert_eq!(f.nudge_apps, vec!["YouTube".to_string(), "Discord".to_string()]);
        // Old settings files have no focus section: defaults fill it in.
        let old: Settings = serde_json::from_value(json!({ "appearance": {} })).unwrap();
        assert_eq!(old.focus, Focus::default());
    }

    #[test]
    fn v3_alert_switches_carry_over() {
        let mut a = Alerts::default();
        migrate_alerts_v3(&mut a, &json!({ "sound": true, "toast": false, "onError": false, "volume": 40 }));
        assert_eq!(a.done.sound, "chime");
        assert!(!a.done.notify);
        assert_eq!(a.error.sound, "none");
        assert_eq!(a.permission.volume, 40);
    }

    #[test]
    fn old_or_partial_file_fills_defaults() {
        let s: Settings = serde_json::from_value(json!({ "modules": { "spotify": false } })).unwrap();
        assert!(!s.modules.spotify);
        assert!(s.modules.claude);
        assert_eq!(s.appearance.expanded_width, 720);
        assert_eq!(s.module_order[0], "claude");
    }

    #[test]
    fn reminder_cover_choices_default_off_and_merge() {
        // A file from before the choices existed: nothing covers a reminder.
        let s: Settings = serde_json::from_value(json!({ "calendar": { "pillMinutes": 15 } })).unwrap();
        assert_eq!((s.calendar.pill_minutes, s.calendar.yield_to_music, s.calendar.yield_to_claude), (15, false, false));
        let s = s.merged(&json!({ "calendar": { "yieldToMusic": true } })).unwrap();
        assert_eq!((s.calendar.pill_minutes, s.calendar.yield_to_music, s.calendar.yield_to_claude), (15, true, false));
    }

    #[test]
    fn outline_defaults_off_and_fills_in_for_old_files() {
        // A settings file from before outlines existed.
        let s: Settings = serde_json::from_value(json!({ "appearance": { "opacity": 70 } })).unwrap();
        let o = &s.appearance.outline;
        assert!(!o.pill.on && !o.orb.on);
        assert!(o.orb_same && o.keep_open);
        assert_eq!(o.pill.width, 1.5);
        // Only some outline fields: the rest stay default.
        let next = s.merged(&json!({ "appearance": { "outline": { "pill": { "on": true, "color": "#FF00AA" } } } })).unwrap();
        assert!(next.appearance.outline.pill.on);
        assert_eq!(next.appearance.outline.pill.color, "#ff00aa");
        assert_eq!(next.appearance.outline.pill.style, "solid");
        assert!(!next.appearance.outline.orb.on);
    }

    #[test]
    fn outline_values_are_clamped() {
        let next = Settings::default()
            .merged(&json!({ "appearance": { "outline": { "orb": {
                "source": "rainbow", "color": "red", "width": 30.0, "transparency": 100,
                "style": "groove", "placement": "middle", "gap": 99, "glow": 500
            }, "pill": { "width": 0.1 } } } }))
            .unwrap();
        let o = &next.appearance.outline.orb;
        assert_eq!(o.source, "accent");
        assert_eq!(o.color, "#ffffff");
        assert_eq!(o.width, 8.0);
        assert_eq!(o.transparency, 95);
        assert_eq!(o.style, "solid");
        assert_eq!(o.placement, "inside");
        assert_eq!(o.gap, 10);
        assert_eq!(o.glow, 100);
        assert_eq!(next.appearance.outline.pill.width, 0.5);
        // Thickness snaps to half pixels.
        let next = Settings::default().merged(&json!({ "appearance": { "outline": { "pill": { "width": 2.3 } } } })).unwrap();
        assert_eq!(next.appearance.outline.pill.width, 2.5);
    }
}
