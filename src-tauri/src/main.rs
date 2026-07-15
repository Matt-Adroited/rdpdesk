#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod profile;

use profile::Profile;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};
use uuid::Uuid;

struct SessionEntry {
    child: Child,
    profile_id: String,
    profile_name: String,
    started: Instant,
    started_secs: u64,
    log_path: PathBuf,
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
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct FinishedSession {
    profile_name: String,
    /// exited within seconds of launch — almost certainly a failure
    failed_fast: bool,
    error: String,
    log_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionsPoll {
    running: Vec<RunningSession>,
    finished: Vec<FinishedSession>,
}

/// Last [ERROR] lines from an xfreerdp log, stripped of the log prefix.
fn extract_errors(log_path: &PathBuf) -> String {
    let Ok(text) = fs::read_to_string(log_path) else { return String::new() };
    let errors: Vec<&str> = text
        .lines()
        .filter(|l| l.contains("[ERROR]"))
        .map(|l| l.rsplit("] - ").next().unwrap_or(l).trim())
        .collect();
    errors
        .iter()
        .rev()
        .take(2)
        .rev()
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ")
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
    read_profiles_sorted(&app)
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
    let mut profiles = read_profiles(&app)?;
    if profile.id.is_empty() {
        profile.id = Uuid::new_v4().to_string();
        profiles.push(profile);
    } else if let Some(existing) = profiles.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile;
    } else {
        profiles.push(profile);
    }
    write_profiles(&app, &profiles)?;
    refresh_tray_menu(&app);
    load_profiles(app)
}

#[tauri::command]
fn delete_profile(app: AppHandle, id: String) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(&app)?;
    profiles.retain(|p| p.id != id);
    write_profiles(&app, &profiles)?;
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
    let state: State<Sessions> = app.state();
    let profiles = read_profiles(app)?;
    let profile = profiles
        .iter()
        .find(|p| p.id == id)
        .ok_or("Profile not found")?;
    let args = profile.build_args(password.as_deref(), false)?;

    let session_id = Uuid::new_v4().to_string();
    let log_dir = app
        .path()
        .app_log_dir()
        .map_err(|e| e.to_string())?;
    fs::create_dir_all(&log_dir).map_err(|e| e.to_string())?;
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

    let entry = SessionEntry {
        child,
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
fn running_sessions(state: State<Sessions>) -> SessionsPoll {
    let mut map = state.running.lock().unwrap();
    let mut newly_finished = Vec::new();
    map.retain(|_, entry| {
        if matches!(entry.child.try_wait(), Ok(None)) {
            return true;
        }
        let failed_fast = entry.started.elapsed().as_secs() < 10;
        let error = extract_errors(&entry.log_path);
        if !failed_fast && error.is_empty() {
            let _ = fs::remove_file(&entry.log_path); // clean end, drop the log
        }
        newly_finished.push(FinishedSession {
            profile_name: entry.profile_name.clone(),
            failed_fast,
            error,
            log_path: entry.log_path.display().to_string(),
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
fn kill_session(state: State<Sessions>, session_id: String) -> Result<(), String> {
    let mut map = state.running.lock().unwrap();
    if let Some(entry) = map.get_mut(&session_id) {
        entry.child.kill().map_err(|e| e.to_string())?;
        let _ = entry.child.wait();
        let _ = fs::remove_file(&entry.log_path);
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
            Ok(())
        })
        .on_window_event(|window, event| {
            // closing the window keeps RDPDesk in the tray; Quit lives there
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            load_profiles,
            save_profile,
            delete_profile,
            preview_command,
            launch_session,
            running_sessions,
            kill_session
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
