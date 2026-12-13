#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod profile;
mod storage;

use profile::{Profile, ProfileView, SecretChange};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use storage::AppSettings;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};
use uuid::Uuid;

struct SessionEntry {
    pid: u32,
    profile_id: String,
    profile_name: String,
    started_secs: u64,
    log_path: PathBuf,
    /// X11 id of the session window, filled in once the WM maps it
    #[cfg(target_os = "linux")]
    xwindow: Arc<Mutex<Option<u32>>>,
    exited: Arc<AtomicBool>,
    killed_by_user: Arc<AtomicBool>,
}

struct AppState {
    running: Mutex<HashMap<String, SessionEntry>>,
    minimize_to_tray: AtomicBool,
    freerdp_override: Mutex<String>,
    bundled_freerdp: Mutex<Option<PathBuf>>,
    diagnostics: Mutex<Option<Diagnostics>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            running: Mutex::new(HashMap::new()),
            minimize_to_tray: AtomicBool::new(false),
            freerdp_override: Mutex::new(String::new()),
            bundled_freerdp: Mutex::new(None),
            diagnostics: Mutex::new(None),
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct RunningSession {
    session_id: String,
    profile_id: String,
    profile_name: String,
    started_secs: u64,
    pid: u32,
    /// whether the session window can be raised from here
    has_window: bool,
    log_name: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct FinishedSession {
    profile_id: String,
    profile_name: String,
    /// exited within seconds of launch — almost certainly a failure
    failed_fast: bool,
    error: String,
    log_path: String,
    log_name: String,
    /// set when the failure was a TLS host-key mismatch against a pinned cert
    cert_change: Option<CertChange>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CertChange {
    host: String,
    fingerprint: String,
    pem_path: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SaveProfileResult {
    id: String,
    profiles: Vec<ProfileView>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Diagnostics {
    platform: String,
    client_name: String,
    bundled: bool,
    freerdp_found: bool,
    freerdp_path: Option<String>,
    freerdp_version: Option<String>,
    args_from_stdin: bool,
    session_type: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct SessionLogInfo {
    name: String,
    modified_secs: u64,
    size_bytes: u64,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ProbeResult {
    reachable: bool,
    latency_ms: Option<u64>,
    resolved_ip: Option<String>,
    error: Option<String>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct MonitorInfo {
    id: String,
    primary: bool,
    label: String,
}

/// FreeRDP aborts with tls_print_certificate_error when the server's key no
/// longer matches the pin under ~/.config/freerdp/server/. Parse the pin path
/// and the new fingerprint out of the session log.
fn detect_cert_change(log_path: &Path) -> Option<CertChange> {
    let text = fs::read_to_string(log_path).ok()?;
    let pem_path = text
        .lines()
        .find(|l| l.contains("Add correct host key in "))?
        .split("Add correct host key in ")
        .nth(1)?
        .split(" to get rid")
        .next()?
        .trim()
        .to_string();
    let fingerprint = text
        .lines()
        .find(|l| l.contains("fingerprint for the host key sent by the remote host is"))
        .and_then(|l| l.rsplit(" is ").next())
        .map(|s| s.trim().trim_end_matches('.').to_string())
        .unwrap_or_default();
    // "…/server/192.0.2.10_3389.pem" → "192.0.2.10:3389"
    let host = PathBuf::from(&pem_path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .map(|s| match s.rsplit_once('_') {
            Some((h, p)) => format!("{h}:{p}"),
            None => s,
        })
        .unwrap_or_default();
    Some(CertChange { host, fingerprint, pem_path })
}

fn freerdp_server_cert_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        let mut cands = Vec::new();
        if let Some(h) = std::env::var_os("HOME") {
            let home = PathBuf::from(h);
            cands.push(home.join("Library").join("Application Support").join("freerdp").join("server"));
            if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
                if !xdg.trim().is_empty() {
                    cands.push(PathBuf::from(xdg).join("freerdp").join("server"));
                }
            }
            cands.push(home.join(".config").join("freerdp").join("server"));
        }
        return cands
            .iter()
            .find(|p| p.exists())
            .cloned()
            .or_else(|| cands.into_iter().last());
    }
    #[cfg(not(target_os = "macos"))]
    {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            if !xdg.trim().is_empty() {
                return Some(PathBuf::from(xdg).join("freerdp").join("server"));
            }
        }
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config").join("freerdp").join("server"))
    }
}

/// Accept a changed host key by dropping the stale pin; the next connect
/// re-pins via trust-on-first-use. Strictly restricted to canonical `.pem`
/// files inside FreeRDP's `server/` pin directory.
#[tauri::command]
fn accept_cert(app: AppHandle, path: String) -> Result<(), String> {
    let server_dir = freerdp_server_cert_dir()
        .ok_or_else(|| "Could not locate FreeRDP certificate directory".to_string())?;
    let canon_dir = fs::canonicalize(&server_dir)
        .map_err(|_| format!("FreeRDP host pin directory does not exist: {}", server_dir.display()))?;
    let target = PathBuf::from(&path);
    if !target.exists() {
        return Ok(());
    }
    let canon_target = fs::canonicalize(&target)
        .map_err(|e| format!("Could not resolve host pin path {path}: {e}"))?;
    let is_valid = canon_target.extension().is_some_and(|e| e == "pem")
        && canon_target.parent() == Some(canon_dir.as_path());
    if !is_valid {
        return Err(format!("Refusing to delete {path}: not a FreeRDP host pin in {}", canon_dir.display()));
    }
    match fs::remove_file(&canon_target) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => {
            log_event(&app, "INFO", &format!("Accepted new host key — removed stale pin {}", canon_target.display()));
            Ok(())
        }
    }
}

/// Last `n` [ERROR] lines from an xfreerdp log, stripped of the log prefix.
fn error_lines(log_path: &Path, n: usize) -> Vec<String> {
    let Ok(text) = fs::read_to_string(log_path) else { return Vec::new() };
    let mut errors: Vec<String> = text
        .lines()
        .filter(|l| l.contains("[ERROR]"))
        .map(|l| l.rsplit("] - ").next().unwrap_or(l).trim().to_string())
        .collect();
    errors.split_off(errors.len().saturating_sub(n))
}

/// Short error summary for notifications.
fn extract_errors(log_path: &Path) -> String {
    error_lines(log_path, 2).join(" · ")
}

fn fmt_duration(secs: u64) -> String {
    if secs >= 3600 {
        format!("{}h {}m", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else {
        format!("{secs}s")
    }
}

/// Application event log: one timestamped line per event in rdpdesk.log,
/// rotated once at ~1 MB (rdpdesk.log.1 keeps the previous megabyte).
fn app_log_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("rdpdesk.log"))
}

/// Append an entry to the app log and push it live to the frontend.
/// Continuation lines in `msg` (separated by \n) should be pre-indented.
fn log_event(app: &AppHandle, level: &str, msg: &str) {
    let Ok(path) = app_log_path(app) else { return };
    if fs::metadata(&path).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        let _ = fs::rename(&path, path.with_extension("log.1"));
    }
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let line = format!("{ts} [{level}] {msg}");
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        storage::set_private_permissions(&path);
        let _ = writeln!(f, "{line}");
    }
    let _ = app.emit("log", line);
}

#[tauri::command]
fn read_log(app: AppHandle) -> Result<String, String> {
    let path = app_log_path(&app)?;
    if !path.exists() {
        return Ok(String::new());
    }
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    // cap what the viewer loads; the full file stays on disk
    const MAX: usize = 512 * 1024;
    if text.len() > MAX {
        let cut = text.len() - MAX;
        let start = text[cut..].find('\n').map(|i| cut + i + 1).unwrap_or(cut);
        return Ok(text[start..].to_string());
    }
    Ok(text)
}

#[tauri::command]
fn clear_log(app: AppHandle) -> Result<(), String> {
    let path = app_log_path(&app)?;
    let _ = fs::remove_file(path.with_extension("log.1"));
    fs::write(&path, "").map_err(|e| e.to_string())?;
    storage::set_private_permissions(&path);
    Ok(())
}

#[tauri::command]
fn log_path(app: AppHandle) -> Result<String, String> {
    Ok(app_log_path(&app)?.display().to_string())
}

#[tauri::command]
fn list_session_logs(app: AppHandle) -> Result<Vec<SessionLogInfo>, String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut items: Vec<SessionLogInfo> = fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if !(name.starts_with("session-") && name.ends_with(".log")) {
                return None;
            }
            let meta = e.metadata().ok()?;
            let modified_secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            Some(SessionLogInfo {
                name,
                modified_secs,
                size_bytes: meta.len(),
            })
        })
        .collect();
    items.sort_by(|a, b| b.modified_secs.cmp(&a.modified_secs));
    Ok(items)
}

#[tauri::command]
fn read_session_log(app: AppHandle, name: String) -> Result<String, String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    let file_name = Path::new(&name)
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Invalid session log name".to_string())?;
    if !(file_name.starts_with("session-") && file_name.ends_with(".log")) {
        return Err("Refusing to read non-session log file".into());
    }
    let path = dir.join(file_name);
    let canon_dir = fs::canonicalize(&dir).map_err(|e| e.to_string())?;
    let canon_file = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    if canon_file.parent() != Some(canon_dir.as_path()) {
        return Err("Refusing to read outside log directory".into());
    }
    let text = fs::read_to_string(&canon_file).map_err(|e| e.to_string())?;
    const MAX: usize = 512 * 1024;
    if text.len() > MAX {
        let cut = text.len() - MAX;
        let start = text[cut..].find('\n').map(|i| cut + i + 1).unwrap_or(cut);
        return Ok(text[start..].to_string());
    }
    Ok(text)
}

/// Let the frontend record its own notes (dialog outcomes, skipped prompts).
#[tauri::command]
fn log_note(app: AppHandle, level: String, message: String) {
    let level = match level.as_str() {
        "ERROR" | "WARN" => level,
        _ => "INFO".into(),
    };
    log_event(&app, &level, &message);
}

fn snapshot_running(state: &AppState) -> Vec<RunningSession> {
    let map = state.running.lock().unwrap();
    let mut list: Vec<RunningSession> = map
        .iter()
        .map(|(sid, e)| {
            #[cfg(target_os = "linux")]
            let has_window = e.xwindow.lock().unwrap().is_some();
            #[cfg(target_os = "macos")]
            let has_window = true;
            #[cfg(not(any(target_os = "linux", target_os = "macos")))]
            let has_window = false;
            RunningSession {
                session_id: sid.clone(),
                profile_id: e.profile_id.clone(),
                profile_name: e.profile_name.clone(),
                started_secs: e.started_secs,
                pid: e.pid,
                has_window,
                log_name: e
                    .log_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
            }
        })
        .collect();
    list.sort_by_key(|r| r.started_secs);
    list
}

fn emit_sessions_updated(app: &AppHandle) {
    let state: State<AppState> = app.state();
    let list = snapshot_running(&state);
    let _ = app.emit("sessions-updated", list);
}

/// Take charge of a session window once the window manager has mapped it:
/// size it, optionally keep it out of the taskbar, and remember its id so it
/// can be raised from the sessions list.
#[cfg(target_os = "linux")]
fn manage_session_window(
    app: AppHandle,
    pid: u32,
    want: Option<(u32, u32)>,
    skip_taskbar: bool,
    slot: Arc<Mutex<Option<u32>>>,
    exited: Arc<AtomicBool>,
    name: String,
) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, Window,
    };

    std::thread::spawn(move || {
        let (conn, screen_num) = match x11rb::connect(None) {
            Ok(c) => c,
            Err(e) => {
                log_event(&app, "WARN", &format!("No X11 connection for \"{name}\": {e}"));
                return;
            }
        };
        let root = conn.setup().roots[screen_num].root;
        let atom = |n: &[u8]| -> Option<u32> {
            conn.intern_atom(false, n).ok()?.reply().ok().map(|r| r.atom)
        };
        let (Some(client_list), Some(wm_pid)) = (atom(b"_NET_CLIENT_LIST"), atom(b"_NET_WM_PID"))
        else {
            log_event(&app, "WARN", "Session window unavailable: no EWMH support");
            return;
        };

        // Stop immediately if the child exits before mapping a window.
        for _ in 0..60 {
            if exited.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
            if exited.load(Ordering::Relaxed) {
                return;
            }
            let Some(win) = managed_windows(&conn, root, client_list)
                .into_iter()
                .find(|w| window_pid(&conn, *w, wm_pid) == Some(pid))
            else {
                continue;
            };
            *slot.lock().unwrap() = Some(win);
            emit_sessions_updated(&app);

            if let Some((w, h)) = want {
                let aux = ConfigureWindowAux::new().width(w).height(h);
                let ok = conn
                    .configure_window(win, &aux)
                    .map(|c| c.check().is_ok())
                    .unwrap_or(false);
                if ok {
                    log_event(&app, "INFO", &format!("Sized \"{name}\" window to {w}x{h}"));
                } else {
                    log_event(&app, "WARN", &format!(
                        "Window manager refused to size \"{name}\" to {w}x{h}"
                    ));
                }
            }

            if skip_taskbar {
                let hints = (
                    atom(b"_NET_WM_STATE"),
                    atom(b"_NET_WM_STATE_SKIP_TASKBAR"),
                    atom(b"_NET_WM_STATE_SKIP_PAGER"),
                );
                let mut applied = false;
                if let (Some(state), Some(skip_tb), Some(skip_pg)) = hints {
                    for source in [1u32, 2, 0] {
                        let ev = ClientMessageEvent::new(
                            32, win, state, [1, skip_tb, skip_pg, source, 0],
                        );
                        let _ = conn.send_event(
                            false,
                            root,
                            EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
                            ev,
                        );
                        let _ = conn.flush();
                        std::thread::sleep(Duration::from_millis(250));
                        applied = conn
                            .get_property(false, win, state, AtomEnum::ATOM, 0, 16)
                            .ok()
                            .and_then(|c| c.reply().ok())
                            .and_then(|r| r.value32().map(|mut v| v.any(|a| a == skip_tb)))
                            .unwrap_or(false);
                        if applied {
                            break;
                        }
                    }
                }
                log_event(&app, if applied { "INFO" } else { "WARN" }, &format!(
                    "{} \"{name}\" out of the taskbar",
                    if applied { "Kept" } else { "Could not keep" }
                ));
            }

            let _ = conn.flush();
            return;
        }
        if !exited.load(Ordering::Relaxed) {
            log_event(&app, "WARN", &format!("Never found a window for \"{name}\""));
        }

        fn managed_windows(
            conn: &impl Connection, root: Window, client_list: u32,
        ) -> Vec<Window> {
            conn.get_property(false, root, client_list, AtomEnum::WINDOW, 0, u32::MAX)
                .ok()
                .and_then(|c| c.reply().ok())
                .and_then(|r| r.value32().map(|v| v.collect()))
                .unwrap_or_default()
        }

        fn window_pid(conn: &impl Connection, win: Window, wm_pid: u32) -> Option<u32> {
            conn.get_property(false, win, wm_pid, AtomEnum::CARDINAL, 0, 1)
                .ok()?
                .reply()
                .ok()?
                .value32()?
                .next()
        }
    });
}

/// Bring a session window to the front — the sessions list stands in for the
/// taskbar entry we hid.
#[cfg(target_os = "linux")]
fn x11_raise(win: u32) -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{
        ClientMessageEvent, ConfigureWindowAux, ConnectionExt, EventMask, StackMode,
    };

    let (conn, screen_num) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let root = conn.setup().roots[screen_num].root;
    let active = conn
        .intern_atom(false, b"_NET_ACTIVE_WINDOW")
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?
        .atom;

    let ev = ClientMessageEvent::new(32, win, active, [2, 0, 0, 0, 0]);
    conn.send_event(
        false,
        root,
        EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
        ev,
    )
    .map_err(|e| e.to_string())?;
    let _ = conn.configure_window(win, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
    conn.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn focus_session_by_id(state: &AppState, session_id: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let win = state
            .running
            .lock()
            .unwrap()
            .get(session_id)
            .and_then(|e| *e.xwindow.lock().unwrap())
            .ok_or("That session has no window yet")?;
        return x11_raise(win);
    }
    #[cfg(target_os = "macos")]
    {
        let pid = state
            .running
            .lock()
            .unwrap()
            .get(session_id)
            .map(|e| e.pid)
            .ok_or("Session is no longer running")?;
        let script = format!(
            "tell application \"System Events\" to set frontmost of first process whose unix id is {pid} to true"
        );
        let out = Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| format!("Failed to focus session: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        return Ok(());
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (state, session_id);
        Err("Raising windows is only supported on Linux and macOS".into())
    }
}

#[tauri::command]
fn focus_session(state: State<AppState>, session_id: String) -> Result<(), String> {
    focus_session_by_id(&state, &session_id)
}

/// Keep only the newest 30 xfreerdp session logs (never touching the logs of
/// sessions still running).
fn prune_session_logs(dir: &Path, keep: &[PathBuf]) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut logs: Vec<(SystemTime, PathBuf)> = rd
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with("session-") && name.ends_with(".log")
        })
        .filter(|e| !keep.contains(&e.path()))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if logs.len() <= 30 {
        return;
    }
    logs.sort_by_key(|(t, _)| *t);
    for (_, p) in logs.iter().take(logs.len() - 30) {
        let _ = fs::remove_file(p);
    }
}

fn default_client_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "sdl-freerdp3"
    } else {
        "xfreerdp"
    }
}

fn discover_bundled_freerdp(app: &AppHandle) -> Option<PathBuf> {
    let rels = [
        "freerdp/sdl-freerdp3",
        "freerdp/sdl3-freerdp",
        "freerdp/sdl-freerdp",
        "macos-bundle/freerdp/sdl-freerdp3",
    ];
    if let Ok(res_dir) = app.path().resource_dir() {
        for rel in rels {
            let cand = res_dir.join(rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in ["../Resources/freerdp/sdl-freerdp3", "freerdp/sdl-freerdp3"] {
                let cand = dir.join(rel);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

/// Locate the FreeRDP client. Checks `RDPDESK_FREERDP`, then user settings override,
/// then any bundled client inside the app resources, then standard binary names on PATH
/// (plus Homebrew/MacPorts paths on macOS because GUI `.app` bundles do not inherit `$PATH`).
fn find_freerdp(override_path: &str, bundled_path: Option<&Path>) -> Result<PathBuf, String> {
    if let Ok(p) = std::env::var("RDPDESK_FREERDP") {
        let cand = PathBuf::from(p);
        if cand.is_file() {
            return Ok(cand);
        }
    }
    let custom = override_path.trim();
    if !custom.is_empty() {
        let cand = PathBuf::from(custom);
        if cand.is_file() {
            return Ok(cand);
        }
        return Err(format!("Configured FreeRDP binary not found: {custom}"));
    }
    if let Some(bundled) = bundled_path {
        if bundled.is_file() {
            return Ok(bundled.to_path_buf());
        }
    }

    #[cfg(target_os = "macos")]
    let names = ["sdl-freerdp3", "sdl3-freerdp", "sdl-freerdp", "xfreerdp3", "xfreerdp"];
    #[cfg(not(target_os = "macos"))]
    let names = ["xfreerdp3", "xfreerdp"];

    #[allow(unused_mut)]
    let mut search_dirs: Vec<PathBuf> = std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    )
    .collect();
    #[cfg(target_os = "macos")]
    {
        for extra in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"] {
            let p = PathBuf::from(extra);
            if !search_dirs.contains(&p) {
                search_dirs.push(p);
            }
        }
    }

    for name in names {
        for dir in &search_dirs {
            let cand = dir.join(name);
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }

    #[cfg(target_os = "macos")]
    return Err("FreeRDP not found — install it first via Homebrew (`brew install freerdp`)".into());
    #[cfg(not(target_os = "macos"))]
    Err("FreeRDP not found — install it first (Fedora: `dnf install freerdp`, \
         Ubuntu: `apt install freerdp3-x11`)"
        .into())
}

fn probe_diagnostics(override_path: &str, bundled_path: Option<&Path>) -> Diagnostics {
    let platform = std::env::consts::OS.to_string();
    #[cfg(target_os = "macos")]
    let session_type = "cocoa".to_string();
    #[cfg(not(target_os = "macos"))]
    let session_type = std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "unknown".into());

    let Ok(bin) = find_freerdp(override_path, bundled_path) else {
        return Diagnostics {
            platform,
            client_name: default_client_name().to_string(),
            bundled: false,
            freerdp_found: false,
            freerdp_path: None,
            freerdp_version: None,
            args_from_stdin: false,
            session_type,
        };
    };
    let bundled = bundled_path.is_some_and(|bp| bp == bin.as_path());
    let client_name = bin
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| default_client_name().to_string());
    let version = Command::new(&bin)
        .arg("--version")
        .output()
        .ok()
        .map(|o| {
            let out = String::from_utf8_lossy(&o.stdout);
            let err = String::from_utf8_lossy(&o.stderr);
            let combined = if out.trim().is_empty() { err } else { out };
            combined.lines().next().unwrap_or("").trim().to_string()
        })
        .filter(|s| !s.is_empty());

    let args_from_stdin = Command::new(&bin)
        .arg("/help")
        .output()
        .ok()
        .map(|o| {
            let stdout = String::from_utf8_lossy(&o.stdout);
            let stderr = String::from_utf8_lossy(&o.stderr);
            stdout.contains("/args-from") || stderr.contains("/args-from")
        })
        .unwrap_or(false);

    Diagnostics {
        platform,
        client_name,
        bundled,
        freerdp_found: true,
        freerdp_path: Some(bin.display().to_string()),
        freerdp_version: version,
        args_from_stdin,
        session_type,
    }
}

fn cached_diagnostics(state: &AppState) -> Diagnostics {
    let override_path = state.freerdp_override.lock().unwrap().clone();
    let bundled_path = state.bundled_freerdp.lock().unwrap().clone();
    let mut guard = state.diagnostics.lock().unwrap();
    if let Some(d) = guard.as_ref() {
        if d.freerdp_found {
            return d.clone();
        }
    }
    let probed = probe_diagnostics(&override_path, bundled_path.as_deref());
    *guard = Some(probed.clone());
    probed
}

#[tauri::command]
fn diagnostics(state: State<AppState>) -> Diagnostics {
    cached_diagnostics(&state)
}

#[tauri::command]
async fn probe_host(host: String, port: u16) -> Result<ProbeResult, String> {
    let host_trim = host.trim().to_string();
    if host_trim.is_empty() {
        return Err("Enter a host to check".into());
    }
    let port = if port == 0 { 3389 } else { port };
    tauri::async_runtime::spawn_blocking(move || {
        use std::net::{TcpStream, ToSocketAddrs};
        let target = if host_trim.starts_with('[') || !host_trim.contains(':') {
            format!("{host_trim}:{port}")
        } else {
            format!("[{host_trim}]:{port}")
        };
        let addrs: Vec<_> = match target.to_socket_addrs() {
            Ok(iter) => iter.collect(),
            Err(e) => {
                return ProbeResult {
                    reachable: false,
                    latency_ms: None,
                    resolved_ip: None,
                    error: Some(format!("DNS lookup failed: {e}")),
                };
            }
        };
        if addrs.is_empty() {
            return ProbeResult {
                reachable: false,
                latency_ms: None,
                resolved_ip: None,
                error: Some("Host did not resolve to any address".into()),
            };
        }
        let timeout = Duration::from_millis(1800);
        let mut last_err = String::new();
        for addr in &addrs {
            let t0 = Instant::now();
            match TcpStream::connect_timeout(addr, timeout) {
                Ok(_) => {
                    return ProbeResult {
                        reachable: true,
                        latency_ms: Some(t0.elapsed().as_millis().max(1) as u64),
                        resolved_ip: Some(addr.ip().to_string()),
                        error: None,
                    };
                }
                Err(e) => last_err = e.to_string(),
            }
        }
        ProbeResult {
            reachable: false,
            latency_ms: None,
            resolved_ip: addrs.first().map(|a| a.ip().to_string()),
            error: Some(last_err),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_monitors(state: State<'_, AppState>) -> Result<Vec<MonitorInfo>, String> {
    let override_path = state.freerdp_override.lock().unwrap().clone();
    let bundled_path = state.bundled_freerdp.lock().unwrap().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bin = find_freerdp(&override_path, bundled_path.as_deref())?;
        let out = Command::new(&bin)
            .arg("/list:monitor")
            .output()
            .map_err(|e| format!("Failed to list monitors: {e}"))?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let mut monitors = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            // Matches lines like "* [0] 2560x1440\t+0+0" or "[1] 1920x1080 +2560+0"
            let (primary, rest) = if let Some(r) = line.strip_prefix('*') {
                (true, r.trim())
            } else {
                (false, line)
            };
            let Some(after_open) = rest.strip_prefix('[') else { continue };
            let Some((id_str, desc)) = after_open.split_once(']') else { continue };
            let id = id_str.trim();
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
                continue;
            }
            let clean_desc = desc.split_whitespace().collect::<Vec<_>>().join(" ");
            let label = if clean_desc.is_empty() {
                format!("Monitor {id}")
            } else {
                format!("Monitor {id} — {clean_desc}{}", if primary { " (primary)" } else { "" })
            };
            monitors.push(MonitorInfo {
                id: id.to_string(),
                primary,
                label,
            });
        }
        Ok(monitors)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn default_profile() -> Profile {
    Profile::default()
}

fn profiles_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("profiles.json"))
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("settings.json"))
}

fn read_profiles(app: &AppHandle) -> Result<Vec<Profile>, String> {
    storage::read_profiles(&profiles_path(app)?)
}

fn read_profiles_sorted(app: &AppHandle) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(app)?;
    profiles.sort_by(|a, b| {
        (a.group.trim().to_lowercase(), a.name.to_lowercase())
            .cmp(&(b.group.trim().to_lowercase(), b.name.to_lowercase()))
    });
    Ok(profiles)
}

#[tauri::command]
fn load_profiles(app: AppHandle) -> Result<Vec<ProfileView>, String> {
    storage::load_profile_views(&profiles_path(&app)?)
}

/// Tray menu mirroring the sidebar: active sessions at top, pinned connections,
/// ungrouped profiles, case-insensitively merged group submenus, then Show / Quit.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    let state: State<AppState> = app.state();
    let active_sessions = snapshot_running(&state);
    let profiles = read_profiles_sorted(app).unwrap_or_default();

    if !active_sessions.is_empty() {
        let active_sub = Submenu::new(
            app,
            format!("Active sessions ({})", active_sessions.len()),
            true,
        )?;
        for s in &active_sessions {
            let item_sub = Submenu::new(app, &s.profile_name, true)?;
            item_sub.append(&MenuItem::with_id(
                app,
                format!("focus:{}", s.session_id),
                "Bring to front",
                s.has_window,
                None::<&str>,
            )?)?;
            item_sub.append(&MenuItem::with_id(
                app,
                format!("kill:{}", s.session_id),
                "Disconnect",
                true,
                None::<&str>,
            )?)?;
            active_sub.append(&item_sub)?;
        }
        menu.append(&active_sub)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }

    let pinned: Vec<&Profile> = profiles.iter().filter(|p| p.pinned).collect();
    if !pinned.is_empty() {
        for p in &pinned {
            menu.append(&MenuItem::with_id(
                app,
                format!("launch:{}", p.id),
                format!("★ {}", p.name),
                true,
                None::<&str>,
            )?)?;
        }
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }

    // Merge groups case-insensitively while preserving first-seen display casing
    let mut groups: Vec<(String, String, Vec<&Profile>)> = Vec::new();
    for p in &profiles {
        let display = p.group.trim().to_string();
        let key = display.to_lowercase();
        match groups.last_mut() {
            Some((k, _, list)) if *k == key => list.push(p),
            _ => groups.push((key, display, vec![p])),
        }
    }

    for (key, display, list) in &groups {
        if key.is_empty() {
            for p in list {
                menu.append(&MenuItem::with_id(
                    app,
                    format!("launch:{}", p.id),
                    &p.name,
                    true,
                    None::<&str>,
                )?)?;
            }
        } else {
            let sub = Submenu::new(app, display, true)?;
            for p in list {
                sub.append(&MenuItem::with_id(
                    app,
                    format!("launch:{}", p.id),
                    &p.name,
                    true,
                    None::<&str>,
                )?)?;
            }
            menu.append(&sub)?;
        }
    }

    if !profiles.is_empty() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    menu.append(&MenuItem::with_id(app, "show", "Show Window", true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?)?;
    Ok(menu)
}

fn refresh_tray_menu(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id("tray") {
        if let Ok(menu) = tray_menu(app) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn save_profile(
    app: AppHandle,
    profile: Profile,
    password_change: Option<SecretChange>,
    gateway_password_change: Option<SecretChange>,
) -> Result<SaveProfileResult, String> {
    let pw_change = password_change.unwrap_or(SecretChange::Keep);
    let gw_change = gateway_password_change.unwrap_or(SecretChange::Keep);
    let (id, profiles) =
        storage::save_profile_view(&profiles_path(&app)?, profile, pw_change, gw_change)?;
    refresh_tray_menu(&app);
    Ok(SaveProfileResult { id, profiles })
}

#[tauri::command]
fn delete_profile(app: AppHandle, id: String) -> Result<Vec<ProfileView>, String> {
    let profiles = storage::delete_profile_view(&profiles_path(&app)?, id)?;
    refresh_tray_menu(&app);
    Ok(profiles)
}

#[tauri::command]
fn preview_command(
    state: State<AppState>,
    profile: Profile,
    has_password: Option<bool>,
    has_gateway_password: Option<bool>,
) -> Result<String, String> {
    let args = profile.build_args_full(
        None,
        None,
        true,
        has_password.unwrap_or(false),
        has_gateway_password.unwrap_or(false),
    )?;
    let bin = cached_diagnostics(&state).client_name;
    Ok(format!("{bin} {}", shell_words::join(&args)))
}

#[tauri::command]
fn launch_session(app: AppHandle, id: String, password: Option<String>) -> Result<String, String> {
    spawn_session(&app, &id, password)
}

#[tauri::command]
fn launch_session_override(
    app: AppHandle,
    id: String,
    username: Option<String>,
    domain: Option<String>,
    password: Option<String>,
) -> Result<String, String> {
    let profiles = read_profiles(&app)?;
    let mut profile = profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or("Profile not found")?;
    if let Some(u) = username {
        if !u.trim().is_empty() {
            profile.username = u.trim().to_string();
        }
    }
    if let Some(d) = domain {
        profile.domain = d.trim().to_string();
    }
    let stored_gateway_password = if !profile.gateway_host.trim().is_empty() {
        if profile.gateway_password.is_empty() {
            storage::read_secret(&profile.id, "gateway-password")?
        } else {
            Some(profile.gateway_password.clone())
        }
    } else {
        None
    };
    let pw = password.filter(|s| !s.is_empty());
    let res = spawn_profile_inner(&app, &profile, pw.as_deref(), stored_gateway_password.as_deref(), true);
    if let Err(e) = &res {
        log_event(&app, "ERROR", &format!("Launch failed: {e}"));
    }
    res
}

#[tauri::command]
fn launch_ad_hoc(app: AppHandle, mut profile: Profile) -> Result<String, String> {
    if profile.name.trim().is_empty() {
        profile.name = profile.host.trim().to_string();
    }
    let pw = (!profile.password.is_empty()).then(|| profile.password.clone());
    let gw_pw = (!profile.gateway_password.is_empty()).then(|| profile.gateway_password.clone());
    let res = spawn_profile_inner(&app, &profile, pw.as_deref(), gw_pw.as_deref(), false);
    if let Err(e) = &res {
        log_event(&app, "ERROR", &format!("Quick connect failed: {e}"));
    }
    res
}

fn spawn_session(app: &AppHandle, id: &str, password: Option<String>) -> Result<String, String> {
    let result = spawn_saved_session_inner(app, id, password);
    if let Err(e) = &result {
        log_event(app, "ERROR", &format!("Launch failed: {e}"));
    }
    result
}

fn spawn_saved_session_inner(
    app: &AppHandle,
    id: &str,
    password: Option<String>,
) -> Result<String, String> {
    let profiles = read_profiles(app)?;
    let profile = profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or("Profile not found")?;

    let stored_password = match password {
        Some(value) => Some(value),
        None if profile.password.is_empty() => storage::read_secret(&profile.id, "password")?,
        None => Some(profile.password.clone()),
    };
    let stored_gateway_password = if !profile.gateway_host.trim().is_empty() {
        if profile.gateway_password.is_empty() {
            storage::read_secret(&profile.id, "gateway-password")?
        } else {
            Some(profile.gateway_password.clone())
        }
    } else {
        None
    };

    spawn_profile_inner(
        app,
        &profile,
        stored_password.as_deref(),
        stored_gateway_password.as_deref(),
        true,
    )
}

fn spawn_profile_inner(
    app: &AppHandle,
    profile: &Profile,
    password: Option<&str>,
    gateway_password: Option<&str>,
    touch_saved: bool,
) -> Result<String, String> {
    let state: State<AppState> = app.state();
    let args = profile.build_args_full(password, gateway_password, false, false, false)?;

    let session_id = Uuid::new_v4().to_string();
    let log_dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    let active: Vec<PathBuf> = state
        .running
        .lock()
        .unwrap()
        .values()
        .map(|e| e.log_path.clone())
        .collect();
    prune_session_logs(&log_dir, &active);
    let log_path = log_dir.join(format!("session-{session_id}.log"));
    let log_file = fs::File::create(&log_path).map_err(|e| e.to_string())?;
    storage::set_private_permissions(&log_path);
    let log_file2 = log_file.try_clone().map_err(|e| e.to_string())?;

    let override_path = state.freerdp_override.lock().unwrap().clone();
    let bundled_path = state.bundled_freerdp.lock().unwrap().clone();
    let bin = find_freerdp(&override_path, bundled_path.as_deref())?;
    let diag = cached_diagnostics(&state);
    let use_stdin = diag.args_from_stdin
        && args.iter().all(|a| !a.contains('\n') && !a.contains('\r'));

    let mut child = if use_stdin {
        let mut c = Command::new(&bin)
            .arg("/args-from:stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_file2))
            .spawn()
            .map_err(|e| format!("Failed to start xfreerdp: {e}"))?;
        if let Some(mut stdin) = c.stdin.take() {
            for arg in &args {
                writeln!(stdin, "{arg}").map_err(|e| format!("Failed to pass args to xfreerdp: {e}"))?;
            }
            let _ = stdin.flush();
        }
        c
    } else {
        Command::new(&bin)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(log_file2))
            .spawn()
            .map_err(|e| format!("Failed to start xfreerdp: {e}"))?
    };

    let client_name = bin
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| default_client_name().to_string());
    let pid = child.id();
    let masked = profile
        .build_args_full(password, gateway_password, true, false, false)
        .unwrap_or_default();
    log_event(
        app,
        "INFO",
        &format!(
            "Launched \"{}\" (pid {pid}{}): {client_name} {}",
            profile.name,
            if use_stdin { ", args via stdin" } else { "" },
            shell_words::join(&masked)
        ),
    );

    let started = Instant::now();
    let started_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    if touch_saved && !profile.id.is_empty() {
        if let Ok(path) = profiles_path(app) {
            let _ = storage::touch_last_connected(&path, &profile.id, started_secs);
            let _ = app.emit(
                "profile-connected",
                serde_json::json!({ "id": profile.id, "lastConnected": started_secs }),
            );
        }
    }

    #[cfg(target_os = "linux")]
    let xwindow: Arc<Mutex<Option<u32>>> = Arc::new(Mutex::new(None));
    let exited = Arc::new(AtomicBool::new(false));
    let killed_by_user = Arc::new(AtomicBool::new(false));

    #[cfg(target_os = "linux")]
    {
        let want = (profile.smart_sizing
            && !profile.fullscreen
            && profile.width > 0
            && profile.height > 0)
            .then_some((profile.width, profile.height));
        manage_session_window(
            app.clone(),
            pid,
            want,
            profile.hide_from_taskbar && !profile.fullscreen,
            Arc::clone(&xwindow),
            Arc::clone(&exited),
            profile.name.clone(),
        );
    }

    let entry = SessionEntry {
        pid,
        #[cfg(target_os = "linux")]
        xwindow,
        exited: Arc::clone(&exited),
        killed_by_user: Arc::clone(&killed_by_user),
        profile_id: profile.id.clone(),
        profile_name: profile.name.clone(),
        started_secs,
        log_path: log_path.clone(),
    };
    state.running.lock().unwrap().insert(session_id.clone(), entry);
    emit_sessions_updated(app);
    refresh_tray_menu(app);

    // Event-driven reaper: waits for the child to exit, logs outcome immediately,
    // notifies frontend, and keeps the tray menu synchronized even when UI is hidden.
    let app_watch = app.clone();
    let sid_watch = session_id.clone();
    let pid_profile = profile.id.clone();
    let pname_watch = profile.name.clone();
    std::thread::spawn(move || {
        let _ = child.wait();
        exited.store(true, Ordering::Relaxed);

        let state: State<AppState> = app_watch.state();
        state.running.lock().unwrap().remove(&sid_watch);

        let dur = fmt_duration(started.elapsed().as_secs());
        let user_killed = killed_by_user.load(Ordering::Relaxed);
        let log_name = log_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        if user_killed {
            log_event(
                &app_watch,
                "INFO",
                &format!("Disconnected \"{pname_watch}\" ({dur}, closed from app)"),
            );
        } else {
            let failed_fast = started.elapsed().as_secs() < 10;
            let errs = error_lines(&log_path, 8);
            let cert_change = if failed_fast {
                detect_cert_change(&log_path)
            } else {
                None
            };
            if failed_fast || !errs.is_empty() {
                let mut msg = if failed_fast {
                    format!("\"{pname_watch}\" failed {dur} after launch")
                } else {
                    format!("Session ended: {pname_watch} ({dur}, with errors)")
                };
                for l in &errs {
                    msg.push_str("\n    ");
                    msg.push_str(l);
                }
                msg.push_str(&format!("\n    full log: {}", log_path.display()));
                log_event(&app_watch, if failed_fast { "ERROR" } else { "WARN" }, &msg);
            } else {
                log_event(&app_watch, "INFO", &format!("Session ended: {pname_watch} ({dur})"));
            }
            if let Some(cc) = &cert_change {
                log_event(
                    &app_watch,
                    "INFO",
                    &format!(
                        "Host key for {} changed — asking whether to accept {}",
                        cc.host, cc.fingerprint
                    ),
                );
                show_main_window(&app_watch);
            }
            let finished = FinishedSession {
                profile_id: pid_profile,
                profile_name: pname_watch,
                failed_fast,
                error: extract_errors(&log_path),
                log_path: log_path.display().to_string(),
                log_name,
                cert_change,
            };
            let _ = app_watch.emit("session-finished", finished);
        }

        emit_sessions_updated(&app_watch);
        refresh_tray_menu(&app_watch);
    });

    Ok(session_id)
}

#[tauri::command]
fn running_sessions(state: State<AppState>) -> Vec<RunningSession> {
    snapshot_running(&state)
}

fn terminate_session_blocking(app: &AppHandle, session_id: &str) -> Result<(), String> {
    let state: State<AppState> = app.state();
    let target = {
        let map = state.running.lock().unwrap();
        map.get(session_id).map(|e| {
            e.killed_by_user.store(true, Ordering::Relaxed);
            (e.pid, Arc::clone(&e.exited))
        })
    };
    let Some((pid, exited)) = target else {
        return Ok(());
    };

    #[cfg(unix)]
    {
        // Graceful SIGTERM first, then SIGKILL fallback after 1.5s
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
        for _ in 0..30 {
            if exited.load(Ordering::Relaxed) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if !exited.load(Ordering::Relaxed) {
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGKILL);
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = (pid, exited);
        return Err("Disconnecting sessions is only supported on Unix systems".into());
    }
    Ok(())
}

#[tauri::command]
async fn kill_session(app: AppHandle, session_id: String) -> Result<(), String> {
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || terminate_session_blocking(&app_clone, &session_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn import_rdp(content: String, fallback_name: String) -> Result<Profile, String> {
    Profile::from_rdp_file(&content, &fallback_name)
}

#[tauri::command]
fn export_rdp(profile: Profile) -> Result<String, String> {
    if profile.host.trim().is_empty() {
        return Err("Set a host before exporting an .rdp file".into());
    }
    Ok(profile.to_rdp_file())
}

#[cfg(not(target_os = "macos"))]
fn find_on_path(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let cand = dir.join(bin);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

#[cfg(not(target_os = "macos"))]
fn prefers_kdialog() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP")
        .map(|v| v.to_ascii_lowercase().contains("kde"))
        .unwrap_or(false)
        && find_on_path("kdialog").is_some()
}

#[tauri::command]
async fn pick_folder() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        #[cfg(target_os = "macos")]
        {
            let out = Command::new("osascript")
                .args(["-e", "POSIX path of (choose folder with prompt \"Choose shared folder\")"])
                .output()
                .map_err(|e| format!("Failed to open folder picker: {e}"))?;
            if !out.status.success() {
                return Ok(None);
            }
            let chosen = String::from_utf8_lossy(&out.stdout)
                .trim()
                .trim_end_matches('/')
                .to_string();
            return Ok((!chosen.is_empty()).then_some(chosen));
        }

        #[cfg(not(target_os = "macos"))]
        {
            let output = if prefers_kdialog() {
                Command::new("kdialog")
                    .args(["--getexistingdirectory", ".", "--title", "Choose shared folder"])
                    .output()
            } else if find_on_path("zenity").is_some() {
                Command::new("zenity")
                    .args(["--file-selection", "--directory", "--title=Choose shared folder"])
                    .output()
            } else if find_on_path("kdialog").is_some() {
                Command::new("kdialog")
                    .args(["--getexistingdirectory", ".", "--title", "Choose shared folder"])
                    .output()
            } else {
                return Err("No native folder picker found (install zenity or kdialog)".into());
            };

            let out = output.map_err(|e| format!("Failed to open folder picker: {e}"))?;
            if !out.status.success() {
                return Ok(None); // user cancelled
            }
            let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if chosen.is_empty() {
                Ok(None)
            } else {
                Ok(Some(chosen))
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_text_file(default_name: String, content: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let safe_name = default_name
            .chars()
            .map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' })
            .collect::<String>();

        #[cfg(target_os = "macos")]
        let chosen = {
            let script = format!(
                "POSIX path of (choose file name with prompt \"Export RDP connection\" default name \"{safe_name}\")"
            );
            let out = Command::new("osascript")
                .args(["-e", &script])
                .output()
                .map_err(|e| format!("Failed to open save dialog: {e}"))?;
            if !out.status.success() {
                return Ok(None);
            }
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        #[cfg(not(target_os = "macos"))]
        let chosen = {
            let output = if prefers_kdialog() {
                Command::new("kdialog")
                    .args(["--getsavefilename", &safe_name, "*.rdp|RDP Connection Files"])
                    .output()
            } else if find_on_path("zenity").is_some() {
                Command::new("zenity")
                    .args([
                        "--file-selection",
                        "--save",
                        "--confirm-overwrite",
                        &format!("--filename={safe_name}"),
                        "--file-filter=RDP files | *.rdp",
                    ])
                    .output()
            } else if find_on_path("kdialog").is_some() {
                Command::new("kdialog")
                    .args(["--getsavefilename", &safe_name, "*.rdp|RDP Connection Files"])
                    .output()
            } else {
                return Err("NO_DIALOG".into());
            };

            let out = output.map_err(|e| format!("Failed to open save dialog: {e}"))?;
            if !out.status.success() {
                return Ok(None);
            }
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        if chosen.is_empty() {
            return Ok(None);
        }
        fs::write(&chosen, content.as_bytes()).map_err(|e| format!("Failed to write file: {e}"))?;
        Ok(Some(chosen))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn get_settings(app: AppHandle) -> Result<AppSettings, String> {
    Ok(storage::load_settings(&settings_path(&app)?))
}

#[tauri::command]
fn set_minimize_to_tray(
    app: AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<AppSettings, String> {
    let mut settings = storage::load_settings(&settings_path(&app)?);
    settings.minimize_to_tray = enabled;
    state.minimize_to_tray.store(enabled, Ordering::Relaxed);
    storage::save_settings(&settings_path(&app)?, &settings)?;
    Ok(settings)
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, String> {
    settings.freerdp_path = settings.freerdp_path.trim().to_string();
    if !matches!(settings.theme.as_str(), "system" | "dark" | "light") {
        settings.theme = "system".into();
    }
    state
        .minimize_to_tray
        .store(settings.minimize_to_tray, Ordering::Relaxed);
    *state.freerdp_override.lock().unwrap() = settings.freerdp_path.clone();
    *state.diagnostics.lock().unwrap() = None;
    storage::save_settings(&settings_path(&app)?, &settings)?;
    Ok(settings)
}

#[tauri::command]
fn minimize_to_tray_now(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .setup(|app| {
            {
                let state: State<AppState> = app.state();
                *state.bundled_freerdp.lock().unwrap() = discover_bundled_freerdp(app.handle());
                // Load persisted settings
                if let Ok(sp) = settings_path(app.handle()) {
                    let settings = storage::load_settings(&sp);
                    state
                        .minimize_to_tray
                        .store(settings.minimize_to_tray, Ordering::Relaxed);
                    *state.freerdp_override.lock().unwrap() = settings.freerdp_path;
                }
            }

            let icon = app
                .default_window_icon()
                .expect("bundled window icon")
                .clone();
            TrayIconBuilder::with_id("tray")
                .icon(icon)
                .tooltip("RDPDesk")
                .menu(&tray_menu(app.handle())?)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main_window(app),
                    "quit" => app.exit(0),
                    id if id.starts_with("focus:") => {
                        let sid = &id["focus:".len()..];
                        let state: State<AppState> = app.state();
                        if let Err(e) = focus_session_by_id(&state, sid) {
                            log_event(app, "WARN", &format!("Could not focus session: {e}"));
                        }
                    }
                    id if id.starts_with("kill:") => {
                        let sid = id["kill:".len()..].to_string();
                        let app_clone = app.clone();
                        std::thread::spawn(move || {
                            if let Err(e) = terminate_session_blocking(&app_clone, &sid) {
                                log_event(&app_clone, "WARN", &format!("Could not disconnect session: {e}"));
                            }
                        });
                    }
                    id => {
                        let Some(pid) = id.strip_prefix("launch:") else { return };
                        let profiles = read_profiles(app).unwrap_or_default();
                        let Some(p) = profiles.iter().find(|p| p.id == pid) else { return };
                        let secret_res = if p.password.is_empty() {
                            storage::read_secret(&p.id, "password")
                        } else {
                            Ok(Some(p.password.clone()))
                        };
                        match secret_res {
                            Err(e) => {
                                log_event(app, "ERROR", &format!("{}: {e}", p.name));
                                show_main_window(app);
                                let _ = app.emit("launch-error", format!("{}: {e}", p.name));
                            }
                            Ok(None) => {
                                // Needs the GUI password prompt — hand off to the frontend
                                show_main_window(app);
                                let _ = app.emit("tray-launch", pid.to_string());
                            }
                            Ok(Some(pw)) => {
                                if let Err(e) = spawn_session(app, pid, Some(pw)) {
                                    show_main_window(app);
                                    let _ = app.emit("launch-error", format!("{}: {e}", p.name));
                                }
                            }
                        }
                    }
                })
                .build(app)?;

            log_event(
                app.handle(),
                "INFO",
                concat!("RDPDesk ", env!("CARGO_PKG_VERSION"), " started"),
            );
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let state: State<AppState> = app.state();
                if state.minimize_to_tray.load(Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = window.hide();
                    return;
                }
                let active_count = state.running.lock().unwrap().len();
                if active_count > 0 {
                    api.prevent_close();
                    let _ = app.emit("confirm-quit", active_count);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            default_profile,
            diagnostics,
            probe_host,
            list_monitors,
            load_profiles,
            save_profile,
            delete_profile,
            preview_command,
            launch_session,
            launch_session_override,
            launch_ad_hoc,
            running_sessions,
            kill_session,
            read_log,
            clear_log,
            log_path,
            list_session_logs,
            read_session_log,
            log_note,
            accept_cert,
            focus_session,
            import_rdp,
            export_rdp,
            pick_folder,
            save_text_file,
            get_settings,
            set_minimize_to_tray,
            update_settings,
            minimize_to_tray_now,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
