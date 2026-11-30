//! One-click setup for Ask (ask-assistant): install and start Ollama, pull a
//! recommended local model with progress, and notice an API key the moment
//! you copy it from Gemini's, Groq's or Tavily's site (so nothing needs
//! pasting). Progress goes to every window as `ask:setup`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

const OLLAMA_API: &str = "http://127.0.0.1:11434";
const INSTALLER_URL: &str = "https://ollama.com/download/OllamaSetup.exe";

/// Local models Atoll suggests: none has a thinking mode, all see pictures.
pub const CATALOG: [RecommendedModel; 3] = [
    RecommendedModel {
        name: "ministral-3:3b",
        title: "Ministral 3 (3B)",
        blurb: "Quick, reads pictures, no thinking mode.",
        download_gb: 3.0,
        min_ram_gb: 8,
    },
    RecommendedModel {
        name: "ministral-3:8b",
        title: "Ministral 3 (8B)",
        blurb: "Smarter, a little slower. Reads pictures, no thinking mode.",
        download_gb: 6.0,
        min_ram_gb: 16,
    },
    RecommendedModel {
        name: "gemma3:4b",
        title: "Gemma 3 (4B)",
        blurb: "Google's small model. Reads pictures, no thinking mode.",
        download_gb: 3.3,
        min_ram_gb: 8,
    },
];

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecommendedModel {
    pub name: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    pub download_gb: f32,
    pub min_ram_gb: u32,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatus {
    pub ollama_installed: bool,
    pub ollama_running: bool,
    /// Models already in Ollama.
    pub installed: Vec<String>,
    pub catalog: Vec<RecommendedModel>,
    /// This PC's memory, for "fits your PC" hints.
    pub ram_gb: u32,
    /// The model Atoll suggests for this PC.
    pub suggested: String,
}

/// Progress for the Settings page (`ask:setup`).
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SetupEvent {
    /// "ollama" (installing Ollama), a model name, or a provider ("gemini", "groq", "tavily") for keys.
    pub target: String,
    /// "downloading" | "checking" | "installing" | "starting" | "pulling" | "done" | "error" | "saved"
    pub step: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub message: String,
}

fn emit(app: &AppHandle, ev: SetupEvent) {
    let _ = app.emit("ask:setup", ev);
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().connect_timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())
}

// ---------- Ollama ----------

fn local_app_data() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()))
}

/// Where Ollama's installer puts it (per user, no admin rights needed).
pub fn ollama_exe() -> Option<PathBuf> {
    let p = local_app_data().join("Programs").join("Ollama").join("ollama.exe");
    if p.exists() {
        return Some(p);
    }
    // Installed elsewhere and on PATH.
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join("ollama.exe")).find(|p| p.exists()))
}

async fn ollama_running() -> bool {
    match client() {
        Ok(c) => c.get(format!("{OLLAMA_API}/api/tags")).timeout(Duration::from_secs(2)).send().await.is_ok_and(|r| r.status().is_success()),
        Err(_) => false,
    }
}

async fn installed_models() -> Vec<String> {
    let Ok(c) = client() else { return Vec::new() };
    let Ok(r) = c.get(format!("{OLLAMA_API}/api/tags")).timeout(Duration::from_secs(3)).send().await else { return Vec::new() };
    let v: Value = r.json().await.unwrap_or_default();
    crate::ask::ollama_models_from(&v)
}

fn ram_gb() -> u32 {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut m) } == 0 {
        return 0;
    }
    ((m.ullTotalPhys as f64) / 1_073_741_824.0).round() as u32
}

/// The catalog model to suggest. The 3B suits nearly every PC (quick even on
/// built-in graphics); the 8B is offered beside it for PCs with 16 GB or more.
pub fn suggest_for(_ram_gb: u32) -> &'static str {
    "ministral-3:3b"
}

pub async fn status() -> SetupStatus {
    let running = ollama_running().await;
    let ram = ram_gb();
    SetupStatus {
        ollama_installed: running || ollama_exe().is_some(),
        ollama_running: running,
        installed: if running { installed_models().await } else { Vec::new() },
        catalog: CATALOG.to_vec(),
        ram_gb: ram,
        suggested: suggest_for(ram).to_string(),
    }
}

/// Start Ollama in the background (its tray app runs the server) and wait
/// until it answers. True when it's up.
pub async fn start_ollama() -> bool {
    if ollama_running().await {
        return true;
    }
    let Some(exe) = ollama_exe() else { return false };
    let tray = exe.with_file_name("ollama app.exe");
    let started = if tray.exists() {
        std::process::Command::new(&tray).spawn().is_ok()
    } else {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new(&exe).arg("serve").creation_flags(CREATE_NO_WINDOW).spawn().is_ok()
    };
    if !started {
        return false;
    }
    for _ in 0..40 {
        tokio::time::sleep(Duration::from_millis(500)).await;
        if ollama_running().await {
            return true;
        }
    }
    false
}

static INSTALLING: AtomicBool = AtomicBool::new(false);

/// Download Ollama's installer (resuming if the connection drops), check it
/// is signed by Ollama, install it silently for this user, then start it.
pub fn install_ollama(app: &AppHandle) {
    if INSTALLING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = install_ollama_inner(&app).await;
        INSTALLING.store(false, Ordering::SeqCst);
        match result {
            Ok(()) => emit(&app, SetupEvent { target: "ollama".into(), step: "done".into(), message: "Ollama is installed and running.".into(), ..Default::default() }),
            Err(e) => emit(&app, SetupEvent { target: "ollama".into(), step: "error".into(), message: e, ..Default::default() }),
        }
    });
}

async fn install_ollama_inner(app: &AppHandle) -> Result<(), String> {
    let ev = |step: &str, done: u64, total: u64, message: &str| SetupEvent {
        target: "ollama".into(),
        step: step.into(),
        done_bytes: done,
        total_bytes: total,
        message: message.into(),
    };
    let dir = crate::paths::local_dir().join("downloads");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make a download folder: {e}"))?;
    let file = dir.join("OllamaSetup.exe");
    download_resuming(INSTALLER_URL, &file, |done, total| emit(app, ev("downloading", done, total, "Downloading Ollama")))
        .await?;

    emit(app, ev("checking", 0, 0, "Checking the installer is really from Ollama"));
    let signer = authenticode_signer(&file)?;
    if !signer_ok(&signer) {
        let _ = std::fs::remove_file(&file);
        return Err(format!("The download isn't signed by Ollama ({signer}), so Atoll didn't run it."));
    }

    emit(app, ev("installing", 0, 0, "Installing Ollama"));
    let code = tokio::task::spawn_blocking({
        let file = file.clone();
        move || {
            std::process::Command::new(&file)
                .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-"])
                .status()
                .map(|s| s.code().unwrap_or(-1))
        }
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| format!("Couldn't run the installer: {e}"))?;
    let _ = std::fs::remove_file(&file);
    if code != 0 {
        return Err(format!("Ollama's installer stopped (code {code}). Try Get Ollama to install it by hand."));
    }
    emit(app, ev("starting", 0, 0, "Starting Ollama"));
    if !start_ollama().await {
        return Err("Ollama installed but didn't start. Open Ollama from the Start menu once.".into());
    }
    Ok(())
}

/// Fetch `url` into `file`, picking up where a dropped connection left off
/// (up to 8 tries). Reports bytes so far and the total.
async fn download_resuming(url: &str, file: &std::path::Path, progress: impl Fn(u64, u64)) -> Result<(), String> {
    use std::io::Write;
    let c = client()?;
    let part = file.with_extension("part");
    let mut total = 0u64;
    let mut last_err = String::new();
    for _ in 0..8 {
        let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let mut req = c.get(url).timeout(Duration::from_secs(60 * 60));
        if have > 0 {
            req = req.header("Range", format!("bytes={have}-"));
        }
        let mut resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("Couldn't download: {e}");
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        let status = resp.status().as_u16();
        let resumed = status == 206;
        if status == 416 && total > 0 && have >= total {
            break; // already complete
        }
        if !(status == 200 || resumed) {
            return Err(format!("The download failed (error {status})."));
        }
        let len = resp.content_length().unwrap_or(0);
        total = if resumed { have + len } else { len };
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(&part)
            .map_err(|e| format!("Couldn't save the download: {e}"))?;
        let mut done = if resumed { have } else { 0 };
        let mut last_report = std::time::Instant::now();
        let ok = loop {
            match tokio::time::timeout(Duration::from_secs(60), resp.chunk()).await {
                Ok(Ok(Some(b))) => {
                    f.write_all(&b).map_err(|e| format!("Couldn't save the download: {e}"))?;
                    done += b.len() as u64;
                    if last_report.elapsed() > Duration::from_millis(250) {
                        progress(done, total);
                        last_report = std::time::Instant::now();
                    }
                }
                Ok(Ok(None)) => break true,
                Ok(Err(e)) => {
                    last_err = format!("The connection dropped ({e}).");
                    break false;
                }
                Err(_) => {
                    last_err = "The download stalled.".into();
                    break false;
                }
            }
        };
        drop(f);
        if ok && (total == 0 || done >= total) {
            progress(done, done.max(total));
            std::fs::rename(&part, file).map_err(|e| format!("Couldn't save the download: {e}"))?;
            return Ok(());
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Err(if last_err.is_empty() { "The download didn't finish. Try again.".into() } else { format!("{last_err} Try again; it carries on where it stopped.") })
}

/// Who signed a file, via Windows' own signature check ("Valid|CN=Ollama Inc., …").
fn authenticode_signer(file: &std::path::Path) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = "$s = Get-AuthenticodeSignature -LiteralPath $env:ATOLL_FILE; \"$($s.Status)|$($s.SignerCertificate.Subject)\"";
    let out = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("ATOLL_FILE", file)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Couldn't check the installer's signature: {e}"))?;
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A valid signature whose signer is Ollama.
pub fn signer_ok(signer: &str) -> bool {
    let (status, subject) = signer.split_once('|').unwrap_or((signer, ""));
    status == "Valid" && subject.to_lowercase().contains("ollama")
}

// ---------- models ----------

/// Bumped by every pull and cancel; an old pull stops.
static PULL_RUN: AtomicU64 = AtomicU64::new(0);

/// Totals from Ollama's pull progress lines: each layer reports its own
/// `total` and `completed`, so the overall figure is their sum.
#[derive(Default)]
pub struct PullProgress {
    layers: Vec<(String, u64, u64)>,
}

impl PullProgress {
    /// Feed one progress line; returns (done, total, status text, finished).
    pub fn feed(&mut self, line: &Value) -> Result<(u64, u64, String, bool), String> {
        if let Some(e) = line.get("error").and_then(Value::as_str) {
            return Err(e.to_string());
        }
        let status = line.get("status").and_then(Value::as_str).unwrap_or("").to_string();
        if let (Some(d), Some(t)) = (line.get("digest").and_then(Value::as_str), line.get("total").and_then(Value::as_u64)) {
            let c = line.get("completed").and_then(Value::as_u64).unwrap_or(0);
            match self.layers.iter_mut().find(|l| l.0 == d) {
                Some(l) => {
                    l.1 = t;
                    l.2 = c.max(l.2);
                }
                None => self.layers.push((d.to_string(), t, c)),
            }
        }
        let total = self.layers.iter().map(|l| l.1).sum();
        let done = self.layers.iter().map(|l| l.2.min(l.1)).sum();
        Ok((done, total, status.clone(), status == "success"))
    }
}

/// Install a model into Ollama with progress, retrying if the connection
/// drops (Ollama keeps what it already has). Starts Ollama first if needed.
pub fn pull_model(app: &AppHandle, model: &str) {
    let run = PULL_RUN.fetch_add(1, Ordering::SeqCst) + 1;
    let model = crate::ask::clean_model_id(model);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let ev = |step: &str, done: u64, total: u64, message: String| SetupEvent { target: model.clone(), step: step.into(), done_bytes: done, total_bytes: total, message };
        if !start_ollama().await {
            emit(&app, ev("error", 0, 0, "Ollama isn't installed or won't start. Install Ollama first.".into()));
            return;
        }
        let mut last_err = String::new();
        for _ in 0..6 {
            if PULL_RUN.load(Ordering::SeqCst) != run {
                return;
            }
            match pull_once(&app, &model, run, &ev).await {
                Ok(true) => {
                    emit(&app, ev("done", 0, 0, format!("{model} is ready.")));
                    return;
                }
                Ok(false) => return, // cancelled
                Err(e) => {
                    last_err = e;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                }
            }
        }
        emit(&app, ev("error", 0, 0, format!("Couldn't download {model}: {last_err} Try again; it carries on where it stopped.")));
    });
}

pub fn cancel_pull() {
    PULL_RUN.fetch_add(1, Ordering::SeqCst);
}

/// A model Ollama has, for Settings' list of downloaded models.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LocalModel {
    pub name: String,
    /// Disk space it takes on this PC (shared layers counted in each model).
    pub size_bytes: u64,
    /// An Ollama cloud model: answered remotely, nothing big stored here.
    pub cloud: bool,
}

/// Models in Ollama's `/api/tags` reply, in its order.
pub fn local_models_from(list: &Value) -> Vec<LocalModel> {
    let Some(models) = list.get("models").and_then(Value::as_array) else { return Vec::new() };
    models
        .iter()
        .filter_map(|m| {
            let name = m.get("name").and_then(Value::as_str)?.to_string();
            let cloud = m.get("remote_host").is_some_and(|h| !h.is_null()) || name.ends_with("-cloud") || name.ends_with(":cloud");
            Some(LocalModel { name, size_bytes: m.get("size").and_then(Value::as_u64).unwrap_or(0), cloud })
        })
        .collect()
}

/// The models Ollama has. Errors when Ollama isn't running.
pub async fn local_models() -> Result<Vec<LocalModel>, String> {
    let resp = client()?
        .get(format!("{OLLAMA_API}/api/tags"))
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .map_err(|_| "Ollama isn't running.".to_string())?;
    let v: Value = resp.json().await.map_err(|_| "Ollama sent a reply Atoll couldn't read.".to_string())?;
    Ok(local_models_from(&v))
}

/// Uninstall a model from Ollama and free its disk space (files another
/// model still uses are kept by Ollama). Tells every window (`removed`).
pub async fn delete_model(app: &AppHandle, model: &str) -> Result<(), String> {
    let model = model.trim().to_string();
    delete_from_ollama(&model).await?;
    emit(app, SetupEvent { target: model.clone(), step: "removed".into(), message: format!("{model} uninstalled."), ..Default::default() });
    Ok(())
}

async fn delete_from_ollama(model: &str) -> Result<(), String> {
    if model.is_empty() {
        return Err("No model given.".into());
    }
    if !start_ollama().await {
        return Err("Ollama isn't running and won't start, so the model can't be uninstalled now.".into());
    }
    let c = client()?;
    // A model Ask has loaded keeps its file open; unload it first. Only if it
    // is loaded: asking to unload one that isn't would load it first.
    let loaded = match c.get(format!("{OLLAMA_API}/api/ps")).timeout(Duration::from_secs(3)).send().await {
        Ok(r) => r.json::<Value>().await.map(|v| ollama_models_loaded(&v)).unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    if loaded.iter().any(|m| m == model) {
        let _ = c
            .post(format!("{OLLAMA_API}/api/generate"))
            .json(&json!({ "model": model, "keep_alive": 0 }))
            .timeout(Duration::from_secs(15))
            .send()
            .await;
    }
    // "name" for Ollama versions before "model" was added.
    let resp = c
        .delete(format!("{OLLAMA_API}/api/delete"))
        .json(&json!({ "model": model, "name": model }))
        .timeout(Duration::from_secs(60))
        .send()
        .await
        .map_err(|e| format!("Couldn't reach Ollama: {e}"))?;
    match resp.status().as_u16() {
        200 => Ok(()),
        404 => Ok(()), // already gone
        _ => {
            let body = resp.text().await.unwrap_or_default();
            let why = serde_json::from_str::<Value>(&body).ok().and_then(|v| v["error"].as_str().map(str::to_string)).unwrap_or(body);
            Err(format!("Ollama couldn't uninstall {model}: {why}"))
        }
    }
}

/// Names of the models Ollama has in memory (`/api/ps`).
fn ollama_models_loaded(ps: &Value) -> Vec<String> {
    ps.get("models")
        .and_then(Value::as_array)
        .map(|ms| ms.iter().filter_map(|m| m.get("name").or_else(|| m.get("model")).and_then(Value::as_str)).map(str::to_string).collect())
        .unwrap_or_default()
}

async fn pull_once(
    app: &AppHandle,
    model: &str,
    run: u64,
    ev: &impl Fn(&str, u64, u64, String) -> SetupEvent,
) -> Result<bool, String> {
    let mut resp = client()?
        .post(format!("{OLLAMA_API}/api/pull"))
        .json(&json!({ "model": model, "stream": true }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(serde_json::from_str::<Value>(&body).ok().and_then(|v| v["error"].as_str().map(str::to_string)).unwrap_or(body));
    }
    let mut buf = Vec::<u8>::new();
    let mut progress = PullProgress::default();
    let mut last = std::time::Instant::now() - Duration::from_secs(1);
    loop {
        if PULL_RUN.load(Ordering::SeqCst) != run {
            return Ok(false);
        }
        let chunk = match tokio::time::timeout(Duration::from_secs(90), resp.chunk()).await {
            Ok(Ok(Some(c))) => c,
            Ok(Ok(None)) => return Err("the download ended early".into()),
            Ok(Err(e)) => return Err(e.to_string()),
            Err(_) => return Err("the download stalled".into()),
        };
        buf.extend_from_slice(&chunk);
        while let Some(nl) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=nl).collect();
            let Ok(v) = serde_json::from_slice::<Value>(&line) else { continue };
            let (done, total, status, finished) = progress.feed(&v)?;
            if finished {
                return Ok(true);
            }
            if last.elapsed() > Duration::from_millis(250) {
                emit(app, ev("pulling", done, total, status));
                last = std::time::Instant::now();
            }
        }
    }
}

// ---------- keys you copy ----------

/// What a copied key looks like, per provider.
pub fn key_kind(text: &str) -> Option<&'static str> {
    let t = text.trim();
    if t.len() > 200 || t.chars().any(char::is_whitespace) {
        return None;
    }
    let tail_ok = |rest: &str, min: usize| rest.len() >= min && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if let Some(rest) = t.strip_prefix("AIza") {
        return (rest.len() == 35 && tail_ok(rest, 35)).then_some("gemini");
    }
    if let Some(rest) = t.strip_prefix("gsk_") {
        return tail_ok(rest, 30).then_some("groq");
    }
    if let Some(rest) = t.strip_prefix("tvly-") {
        return tail_ok(rest, 20).then_some("tavily");
    }
    None
}

/// Bumped by every watch; an old watch stops.
static WATCH_RUN: AtomicU64 = AtomicU64::new(0);

/// After you open a provider's key page: for the next 10 minutes, a key of
/// that kind copied to the clipboard is checked and saved by itself.
pub fn watch_for_key(app: &AppHandle, provider: &str) {
    let run = WATCH_RUN.fetch_add(1, Ordering::SeqCst) + 1;
    let provider = provider.to_string();
    let app = app.clone();
    std::thread::spawn(move || {
        let seq = || unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() };
        let mut last = seq();
        let deadline = std::time::Instant::now() + Duration::from_secs(600);
        while std::time::Instant::now() < deadline && WATCH_RUN.load(Ordering::SeqCst) == run {
            std::thread::sleep(Duration::from_millis(400));
            let now = seq();
            if now == last {
                continue;
            }
            last = now;
            let Some(crate::winclip::Content::Text(text)) = crate::winclip::read_with(false) else { continue };
            if key_kind(&text) != Some(provider.as_str()) {
                continue;
            }
            let key = text.trim().to_string();
            let app2 = app.clone();
            let provider2 = provider.clone();
            let result = tauri::async_runtime::block_on(async move {
                match provider2.as_str() {
                    "gemini" => crate::ask::set_key(&app2, &key).await.map(|_| ()),
                    "groq" => crate::ask::set_groq_key(&app2, &key).await.map(|_| ()),
                    _ => crate::ask::set_search_key(&app2, "tavily", &key).await,
                }
            });
            let (step, message) = match result {
                Ok(()) => ("saved", "Key saved from your clipboard.".to_string()),
                Err(e) => ("error", e),
            };
            emit(&app, SetupEvent { target: provider.clone(), step: step.into(), message, ..Default::default() });
            if step == "saved" {
                return;
            }
        }
    });
}

pub fn stop_watch() {
    WATCH_RUN.fetch_add(1, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_keys_are_recognised_by_shape() {
        assert_eq!(key_kind("AIzaSyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q"), Some("gemini"));
        assert_eq!(key_kind("  AIzaSyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q\n"), Some("gemini"), "spaces around a copy are fine");
        assert_eq!(key_kind("AIzaSyTooShort"), None);
        assert_eq!(key_kind("gsk_7aBcDeFgHiJkLmNoPqRsTuVwXyZ0123456789abcdEFGH"), Some("groq"));
        assert_eq!(key_kind("tvly-dev-AbCdEfGhIjKlMnOpQrStUv"), Some("tavily"));
        assert_eq!(key_kind("tvly-short"), None);
        assert_eq!(key_kind("my password is AIzaSyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q"), None, "only a key on its own");
        assert_eq!(key_kind("hello world"), None);
    }

    #[test]
    fn only_ollamas_valid_signature_is_trusted() {
        assert!(signer_ok("Valid|CN=\"Ollama, Inc.\", O=\"Ollama, Inc.\", L=Palo Alto, S=California, C=US"));
        assert!(!signer_ok("NotSigned|"));
        assert!(!signer_ok("HashMismatch|CN=\"Ollama, Inc.\""));
        assert!(!signer_ok("Valid|CN=Someone Else"));
    }

    #[test]
    fn pull_progress_adds_up_layers() {
        let mut p = PullProgress::default();
        let (d, t, s, f) = p.feed(&json!({ "status": "pulling manifest" })).unwrap();
        assert_eq!((d, t, s.as_str(), f), (0, 0, "pulling manifest", false));
        p.feed(&json!({ "status": "pulling a", "digest": "a", "total": 1000, "completed": 250 })).unwrap();
        p.feed(&json!({ "status": "pulling b", "digest": "b", "total": 100 })).unwrap();
        let (d, t, _, _) = p.feed(&json!({ "status": "pulling a", "digest": "a", "total": 1000, "completed": 600 })).unwrap();
        assert_eq!((d, t), (600, 1100));
        // A late, smaller "completed" never moves the bar back.
        let (d, _, _, _) = p.feed(&json!({ "status": "pulling a", "digest": "a", "total": 1000, "completed": 500 })).unwrap();
        assert_eq!(d, 600);
        assert!(p.feed(&json!({ "status": "success" })).unwrap().3);
        assert_eq!(p.feed(&json!({ "error": "pull model manifest: file does not exist" })).unwrap_err(), "pull model manifest: file does not exist");
    }

    /// Real signatures on this PC: `cargo test -p crest --lib probe_setup -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn probe_setup() {
        let exe = ollama_exe().expect("Ollama not installed");
        for f in [exe.clone(), exe.with_file_name("ollama app.exe"), exe.with_file_name("unins000.exe")] {
            let s = authenticode_signer(&f).unwrap();
            println!("{} -> trusted={} ({s})", f.file_name().unwrap().to_string_lossy(), signer_ok(&s));
        }
        let notepad = std::path::PathBuf::from(r"C:\Windows\System32\notepad.exe");
        let s = authenticode_signer(&notepad).unwrap();
        println!("notepad.exe -> trusted={} ({s})", signer_ok(&s));
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let st = status().await;
            println!("installed={} running={} ram={} GB models={:?} suggested={}", st.ollama_installed, st.ollama_running, st.ram_gb, st.installed, st.suggested);
            let t = std::time::Instant::now();
            let mut resp = client().unwrap().post(format!("{OLLAMA_API}/api/pull")).json(&json!({ "model": "ministral-3:3b", "stream": true })).send().await.unwrap();
            let mut buf = Vec::new();
            let mut p = PullProgress::default();
            let mut lines = 0;
            'out: while let Ok(Some(c)) = resp.chunk().await {
                buf.extend_from_slice(&c);
                while let Some(nl) = buf.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = buf.drain(..=nl).collect();
                    let v: Value = serde_json::from_slice(&line).unwrap();
                    lines += 1;
                    let (d, tot, s, fin) = p.feed(&v).unwrap();
                    if fin {
                        println!("pull finished after {lines} lines in {} ms: {d}/{tot} bytes", t.elapsed().as_millis());
                        break 'out;
                    }
                    let _ = s;
                }
            }
        });
    }

    #[test]
    fn local_models_list_sizes_and_cloud_models() {
        let tags = json!({ "models": [
            { "name": "ministral-3:3b", "size": 2953840808u64 },
            { "name": "gpt-oss:120b-cloud", "size": 384, "remote_host": "https://ollama.com:443" },
            { "name": "odd" },
            { "size": 5 }
        ]});
        let m = local_models_from(&tags);
        assert_eq!(m.len(), 3, "an entry without a name is skipped");
        assert_eq!(m[0], LocalModel { name: "ministral-3:3b".into(), size_bytes: 2953840808, cloud: false });
        assert!(m[1].cloud);
        assert_eq!((m[2].size_bytes, m[2].cloud), (0, false));
        assert!(local_models_from(&json!({})).is_empty());
        let ps = json!({ "models": [ { "name": "ministral-3:3b", "model": "ministral-3:3b" }, { "model": "gemma3:4b" } ] });
        assert_eq!(ollama_models_loaded(&ps), vec!["ministral-3:3b", "gemma3:4b"]);
    }

    /// Real uninstall against this PC's Ollama, on a throwaway copy of an installed
    /// model (a copy shares its files, so deleting it frees nothing and keeps the original):
    /// `cargo test -p crest --lib probe_uninstall -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn probe_uninstall() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async {
            let before = local_models().await.expect("Ollama not running");
            let source = before.iter().find(|m| !m.cloud).expect("no local model to copy").name.clone();
            let copy = "atoll-uninstall-probe:latest";
            let r = client().unwrap().post(format!("{OLLAMA_API}/api/copy")).json(&json!({ "source": source, "destination": copy })).send().await.unwrap();
            assert!(r.status().is_success(), "copy failed: {}", r.status());
            assert!(local_models().await.unwrap().iter().any(|m| m.name == copy), "copy not listed");
            let t = std::time::Instant::now();
            delete_from_ollama(copy).await.expect("uninstall failed");
            let after = local_models().await.unwrap();
            println!("uninstalled {copy} in {} ms; still listed: {:?}", t.elapsed().as_millis(), after.iter().map(|m| &m.name).collect::<Vec<_>>());
            assert!(!after.iter().any(|m| m.name == copy), "copy still there");
            assert_eq!(after, before, "the other models are untouched");
            delete_from_ollama(copy).await.expect("uninstalling a model that's already gone is fine");
        });
    }

    #[test]
    fn catalog_has_no_thinking_models_and_a_suggestion() {
        assert!(CATALOG.iter().all(|m| !m.name.starts_with("qwen")));
        assert!(CATALOG.iter().any(|m| m.name == suggest_for(8)));
        assert!(CATALOG.iter().any(|m| m.name == suggest_for(32)));
    }
}
