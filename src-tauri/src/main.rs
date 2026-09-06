#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod profile;

use profile::Profile;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use keyring::Entry;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, Wry};
use uuid::Uuid;

struct SessionEntry {
    child: Child,
    profile_id: String,
    profile_name: String,
    started: Instant,
    started_secs: u64,
    log_path: PathBuf,
    /// X11 id of the session window, filled in once the WM maps it
    xwindow: Arc<Mutex<Option<u32>>>,
}

#[derive(Default)]
struct Sessions {
    running: Mutex<HashMap<String, SessionEntry>>,
    finished: Mutex<Vec<FinishedSession>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RunningSession {
    session_id: String,
    profile_id: String,
    profile_name: String,
    started_secs: u64,
    pid: u32,
    /// whether the session window can be raised from here
    has_window: bool,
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

/// FreeRDP aborts with tls_print_certificate_error when the server's key no
/// longer matches the pin under ~/.config/freerdp/server/. Parse the pin path
/// and the new fingerprint out of the session log.
fn detect_cert_change(log_path: &PathBuf) -> Option<CertChange> {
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
    // "…/server/192.168.2.69_3389.pem" → "192.168.2.69:3389"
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

/// Accept a changed host key by dropping the stale pin; the next connect
/// re-pins via trust-on-first-use. Only ever deletes FreeRDP .pem pins.
#[tauri::command]
fn accept_cert(app: AppHandle, path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let is_pin = p.extension().is_some_and(|e| e == "pem")
        && p.components().any(|c| c.as_os_str() == "freerdp");
    if !is_pin {
        return Err(format!("Refusing to delete {path}: not a FreeRDP host pin"));
    }
    match fs::remove_file(&p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => {
            log_event(&app, "INFO", &format!("Accepted new host key — removed stale pin {path}"));
            Ok(())
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionsPoll {
    running: Vec<RunningSession>,
    finished: Vec<FinishedSession>,
}

/// Last `n` [ERROR] lines from an xfreerdp log, stripped of the log prefix.
fn error_lines(log_path: &PathBuf, n: usize) -> Vec<String> {
    let Ok(text) = fs::read_to_string(log_path) else { return Vec::new() };
    let mut errors: Vec<String> = text
        .lines()
        .filter(|l| l.contains("[ERROR]"))
        .map(|l| l.rsplit("] - ").next().unwrap_or(l).trim().to_string())
        .collect();
    errors.split_off(errors.len().saturating_sub(n))
}

/// Short error summary for toasts.
fn extract_errors(log_path: &PathBuf) -> String {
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
        use std::io::Write;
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
    fs::write(&path, "").map_err(|e| e.to_string())
}

#[tauri::command]
fn log_path(app: AppHandle) -> Result<String, String> {
    Ok(app_log_path(&app)?.display().to_string())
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

/// Take charge of a session window once the window manager has mapped it:
/// size it, optionally keep it out of the taskbar, and remember its id so it
/// can be raised from the sessions list.
///
/// Sizing matters because servers that mirror a physical monitor (GNOME screen
/// sharing) ignore the desktop size we ask for with /size, so the window opens
/// at the remote resolution regardless. With smart sizing on, FreeRDP scales
/// the desktop into whatever size the window ends up.
#[cfg(target_os = "linux")]
fn manage_session_window(
    app: AppHandle,
    pid: u32,
    want: Option<(u32, u32)>,
    skip_taskbar: bool,
    slot: Arc<Mutex<Option<u32>>>,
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

        // the window only appears once the RDP connection is up, which can take
        // a while behind a password prompt or a slow link
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let Some(win) = managed_windows(&conn, root, client_list)
                .into_iter()
                .find(|w| window_pid(&conn, *w, wm_pid) == Some(pid))
            else {
                continue;
            };
            *slot.lock().unwrap() = Some(win);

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
                // _NET_WM_STATE_ADD both skip hints, then read the state back:
                // a window manager can ignore the request, and the source
                // indication it accepts varies, so try each and verify.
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
                        std::thread::sleep(std::time::Duration::from_millis(250));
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
        log_event(&app, "WARN", &format!("Never found a window for \"{name}\""));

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

    // source indication 2 = pager, which window managers honour without
    // focus-stealing prevention getting in the way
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

#[tauri::command]
fn focus_session(state: State<Sessions>, session_id: String) -> Result<(), String> {
    let win = state
        .running
        .lock()
        .unwrap()
        .get(&session_id)
        .and_then(|e| *e.xwindow.lock().unwrap())
        .ok_or("That session has no window yet")?;
    #[cfg(target_os = "linux")]
    return x11_raise(win);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = win;
        Err("Raising windows is only supported on Linux".into())
    }
}

/// Keep only the newest 30 xfreerdp session logs (never touching the logs of
/// sessions still running).
fn prune_session_logs(dir: &std::path::Path, keep: &[PathBuf]) {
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

/// Locate the FreeRDP client. Prefers xfreerdp3 (Debian/Ubuntu's name for the
/// v3 client) over xfreerdp, which on those distros can be the incompatible v2.
fn find_freerdp() -> Result<PathBuf, String> {
    if let Ok(p) = std::env::var("RDPDESK_FREERDP") {
        return Ok(PathBuf::from(p));
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    for name in ["xfreerdp3", "xfreerdp"] {
        for dir in std::env::split_paths(&path) {
            let cand = dir.join(name);
            if cand.is_file() {
                return Ok(cand);
            }
        }
    }
    Err("FreeRDP not found — install it first (Fedora: `dnf install freerdp`, \
         Ubuntu: `apt install freerdp3-x11`)"
        .into())
}

fn profiles_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("profiles.json"))
}

const KEYRING_SERVICE: &str = "dev.matt.rdpdesk";

fn secret_entry(profile_id: &str, kind: &str) -> Result<Entry, String> {
    Entry::new(KEYRING_SERVICE, &format!("profile:{profile_id}:{kind}"))
        .map_err(|e| format!("Could not access the desktop keyring: {e}"))
}

fn read_secret(profile_id: &str, kind: &str) -> Option<String> {
    secret_entry(profile_id, kind).ok()?.get_password().ok()
}

fn write_secret(profile_id: &str, kind: &str, value: &str) -> Result<(), String> {
    let entry = secret_entry(profile_id, kind)?;
    if value.is_empty() {
        let _ = entry.delete_credential();
    } else {
        entry
            .set_password(value)
            .map_err(|e| format!("Could not save the {kind} in the desktop keyring: {e}"))?;
    }
    Ok(())
}

/// Move legacy plaintext secrets into the keyring and hydrate the copy sent
/// to the frontend. The profile file remains useful even if the keyring is
/// unavailable, but new secrets are never written there.
fn profiles_with_secrets(app: &AppHandle) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(app)?;
    let mut migrated = false;
    for profile in &mut profiles {
        if !profile.password.is_empty() {
            let password = profile.password.clone();
            write_secret(&profile.id, "password", &password)?;
            profile.password.clear();
            migrated = true;
        }
        if !profile.gateway_password.is_empty() {
            let password = profile.gateway_password.clone();
            write_secret(&profile.id, "gateway-password", &password)?;
            profile.gateway_password.clear();
            migrated = true;
        }
        if profile.password.is_empty() {
            profile.password = read_secret(&profile.id, "password").unwrap_or_default();
        }
        if profile.gateway_password.is_empty() {
            profile.gateway_password =
                read_secret(&profile.id, "gateway-password").unwrap_or_default();
        }
    }
    if migrated {
        let mut disk_profiles = profiles.clone();
        for profile in &mut disk_profiles {
            profile.password.clear();
            profile.gateway_password.clear();
        }
        write_profiles(app, &disk_profiles)?;
    }
    Ok(profiles)
}

fn read_profiles(app: &AppHandle) -> Result<Vec<Profile>, String> {
    let path = profiles_path(app)?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let data = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&data).map_err(|e| format!("profiles.json is corrupt: {e}"))
}

fn write_profiles(app: &AppHandle, profiles: &[Profile]) -> Result<(), String> {
    let path = profiles_path(app)?;
    let data = serde_json::to_string_pretty(profiles).map_err(|e| e.to_string())?;
    fs::write(&path, data).map_err(|e| e.to_string())
}

fn read_profiles_sorted(app: &AppHandle) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(app)?;
    profiles.sort_by(|a, b| (a.group.to_lowercase(), a.name.to_lowercase())
        .cmp(&(b.group.to_lowercase(), b.name.to_lowercase())));
    Ok(profiles)
}

#[tauri::command]
fn load_profiles(app: AppHandle) -> Result<Vec<Profile>, String> {
    let mut profiles = profiles_with_secrets(&app)?;
    profiles.sort_by(|a, b| (a.group.to_lowercase(), a.name.to_lowercase())
        .cmp(&(b.group.to_lowercase(), b.name.to_lowercase())));
    Ok(profiles)
}

/// Tray menu mirroring the sidebar: ungrouped profiles at the top level,
/// groups as submenus, then Show Window / Quit.
fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    let profiles = read_profiles_sorted(app).unwrap_or_default();

    // profiles arrive sorted by group, so equal groups are consecutive
    let mut groups: Vec<(String, Vec<&Profile>)> = Vec::new();
    for p in &profiles {
        let g = p.group.trim().to_string();
        match groups.last_mut() {
            Some((name, list)) if *name == g => list.push(p),
            _ => groups.push((g, vec![p])),
        }
    }

    for (gname, list) in &groups {
        if gname.is_empty() {
            for p in list {
                menu.append(&MenuItem::with_id(
                    app, format!("launch:{}", p.id), &p.name, true, None::<&str>,
                )?)?;
            }
        } else {
            let sub = Submenu::new(app, gname, true)?;
            for p in list {
                sub.append(&MenuItem::with_id(
                    app, format!("launch:{}", p.id), &p.name, true, None::<&str>,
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
fn save_profile(app: AppHandle, mut profile: Profile) -> Result<Vec<Profile>, String> {
    if profile.name.trim().is_empty() {
        return Err("Profile needs a name".into());
    }
    let password = profile.password.clone();
    let gateway_password = profile.gateway_password.clone();
    profile.password.clear();
    profile.gateway_password.clear();
    let mut profiles = read_profiles(&app)?;
    let profile_id;
    if profile.id.is_empty() {
        profile.id = Uuid::new_v4().to_string();
        profile_id = profile.id.clone();
        profiles.push(profile);
    } else if let Some(existing) = profiles.iter_mut().find(|p| p.id == profile.id) {
        profile_id = profile.id.clone();
        *existing = profile;
    } else {
        profile_id = profile.id.clone();
        profiles.push(profile);
    }
    write_profiles(&app, &profiles)?;
    write_secret(&profile_id, "password", &password)?;
    write_secret(&profile_id, "gateway-password", &gateway_password)?;
    refresh_tray_menu(&app);
    load_profiles(app)
}

#[tauri::command]
fn delete_profile(app: AppHandle, id: String) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(&app)?;
    profiles.retain(|p| p.id != id);
    write_profiles(&app, &profiles)?;
    write_secret(&id, "password", "")?;
    write_secret(&id, "gateway-password", "")?;
    refresh_tray_menu(&app);
    load_profiles(app)
}

#[tauri::command]
fn preview_command(profile: Profile) -> Result<String, String> {
    let args = profile.build_args(None, true)?;
    Ok(format!("xfreerdp {}", shell_words::join(&args)))
}

#[tauri::command]
fn launch_session(app: AppHandle, id: String, password: Option<String>) -> Result<String, String> {
    spawn_session(&app, &id, password)
}

fn spawn_session(app: &AppHandle, id: &str, password: Option<String>) -> Result<String, String> {
    let result = spawn_session_inner(app, id, password);
    if let Err(e) = &result {
        log_event(app, "ERROR", &format!("Launch failed: {e}"));
    }
    result
}

fn spawn_session_inner(app: &AppHandle, id: &str, password: Option<String>) -> Result<String, String> {
    let state: State<Sessions> = app.state();
    let profiles = read_profiles(app)?;
    let profile = profiles
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or("Profile not found")?;
    let stored_password = password.or_else(|| {
        if profile.password.is_empty() {
            read_secret(&profile.id, "password")
        } else {
            Some(profile.password.clone())
        }
    });
    let args = profile.build_args(stored_password.as_deref(), false)?;

    let session_id = Uuid::new_v4().to_string();
    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| e.to_string())?;
    fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
    let active: Vec<PathBuf> = state.running.lock().unwrap().values().map(|e| e.log_path.clone()).collect();
    prune_session_logs(&log_dir, &active);
    let log_path = log_dir.join(format!("session-{session_id}.log"));
    let log_file = fs::File::create(&log_path).map_err(|e| e.to_string())?;
    let log_file2 = log_file.try_clone().map_err(|e| e.to_string())?;

    let child = Command::new(find_freerdp()?)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_file))
        .stderr(Stdio::from(log_file2))
        .spawn()
        .map_err(|e| format!("Failed to start xfreerdp: {e}"))?;

    let masked = profile
        .build_args(stored_password.as_deref(), true)
        .unwrap_or_default();
    log_event(app, "INFO", &format!(
        "Launched \"{}\" (pid {}): xfreerdp {}",
        profile.name,
        child.id(),
        shell_words::join(&masked)
    ));

    let xwindow: Arc<Mutex<Option<u32>>> = Arc::new(Mutex::new(None));

    // a requested size only sticks on servers that let the client choose it;
    // elsewhere we size the window once it appears
    #[cfg(target_os = "linux")]
    {
        let want = (profile.smart_sizing
            && !profile.fullscreen
            && profile.width > 0
            && profile.height > 0)
            .then_some((profile.width, profile.height));
        // always runs: even with nothing to change we want the window id so the
        // session can be raised from the sessions list
        manage_session_window(
            app.clone(),
            child.id(),
            want,
            profile.hide_from_taskbar && !profile.fullscreen,
            Arc::clone(&xwindow),
            profile.name.clone(),
        );
    }

    let entry = SessionEntry {
        child,
        xwindow,
        profile_id: profile.id.clone(),
        profile_name: profile.name.clone(),
        started: Instant::now(),
        started_secs: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        log_path,
    };
    state.running.lock().unwrap().insert(session_id.clone(), entry);
    Ok(session_id)
}

/// Reaps finished children; returns what is running plus newly-finished
/// sessions (with extracted errors) since the last poll.
#[tauri::command]
fn running_sessions(app: AppHandle, state: State<Sessions>) -> SessionsPoll {
    let mut map = state.running.lock().unwrap();
    let mut newly_finished = Vec::new();
    map.retain(|_, entry| {
        if matches!(entry.child.try_wait(), Ok(None)) {
            return true;
        }
        let dur = fmt_duration(entry.started.elapsed().as_secs());
        let failed_fast = entry.started.elapsed().as_secs() < 10;
        let errs = error_lines(&entry.log_path, 8);
        let cert_change = if failed_fast { detect_cert_change(&entry.log_path) } else { None };
        if failed_fast || !errs.is_empty() {
            let mut msg = if failed_fast {
                format!("\"{}\" failed {dur} after launch", entry.profile_name)
            } else {
                format!("Session ended: {} ({dur}, with errors)", entry.profile_name)
            };
            for l in &errs {
                msg.push_str("\n    ");
                msg.push_str(l);
            }
            msg.push_str(&format!("\n    full log: {}", entry.log_path.display()));
            log_event(&app, if failed_fast { "ERROR" } else { "WARN" }, &msg);
        } else {
            log_event(&app, "INFO", &format!("Session ended: {} ({dur})", entry.profile_name));
        }
        if let Some(cc) = &cert_change {
            log_event(&app, "INFO", &format!(
                "Host key for {} changed — asking whether to accept {}", cc.host, cc.fingerprint
            ));
            show_main_window(&app); // tray launches need the window for the prompt
        }
        newly_finished.push(FinishedSession {
            profile_id: entry.profile_id.clone(),
            profile_name: entry.profile_name.clone(),
            failed_fast,
            error: extract_errors(&entry.log_path),
            log_path: entry.log_path.display().to_string(),
            cert_change,
        });
        false
    });
    let running = map
        .iter()
        .map(|(sid, e)| RunningSession {
            session_id: sid.clone(),
            profile_id: e.profile_id.clone(),
            profile_name: e.profile_name.clone(),
            started_secs: e.started_secs,
            pid: e.child.id(),
            has_window: e.xwindow.lock().unwrap().is_some(),
        })
        .collect();
    drop(map);

    let mut finished = state.finished.lock().unwrap();
    finished.extend(newly_finished);
    SessionsPoll {
        running,
        finished: finished.drain(..).collect(),
    }
}

#[tauri::command]
fn kill_session(app: AppHandle, state: State<Sessions>, session_id: String) -> Result<(), String> {
    let mut map = state.running.lock().unwrap();
    if let Some(entry) = map.get_mut(&session_id) {
        entry.child.kill().map_err(|e| e.to_string())?;
        let _ = entry.child.wait();
        let dur = fmt_duration(entry.started.elapsed().as_secs());
        log_event(&app, "INFO", &format!(
            "Disconnected \"{}\" ({dur}, closed from app)", entry.profile_name
        ));
        map.remove(&session_id);
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(Sessions::default())
        .setup(|app| {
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
                    id => {
                        let Some(pid) = id.strip_prefix("launch:") else { return };
                        let profiles = read_profiles(app).unwrap_or_default();
                        let Some(p) = profiles.iter().find(|p| p.id == pid) else { return };
                        if p.password.is_empty() {
                            // needs the GUI password prompt — hand off to the frontend
                            show_main_window(app);
                            let _ = app.emit("tray-launch", pid.to_string());
                        } else if let Err(e) = spawn_session(app, pid, None) {
                            show_main_window(app);
                            let _ = app.emit("launch-error", format!("{}: {e}", p.name));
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
        .invoke_handler(tauri::generate_handler![
            load_profiles,
            save_profile,
            delete_profile,
            preview_command,
            launch_session,
            running_sessions,
            kill_session,
            read_log,
            clear_log,
            log_path,
            log_note,
            accept_cert,
            focus_session
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
