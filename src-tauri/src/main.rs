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
use tauri::{AppHandle, Manager, State};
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

#[tauri::command]
fn load_profiles(app: AppHandle) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(&app)?;
    profiles.sort_by(|a, b| (a.group.to_lowercase(), a.name.to_lowercase())
        .cmp(&(b.group.to_lowercase(), b.name.to_lowercase())));
    Ok(profiles)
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
    load_profiles(app)
}

#[tauri::command]
fn delete_profile(app: AppHandle, id: String) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(&app)?;
    profiles.retain(|p| p.id != id);
    write_profiles(&app, &profiles)?;
    load_profiles(app)
}

#[tauri::command]
fn preview_command(profile: Profile) -> Result<String, String> {
    let args = profile.build_args(None, true)?;
    Ok(format!("xfreerdp {}", shell_words::join(&args)))
}

#[tauri::command]
fn launch_session(
    app: AppHandle,
    state: State<Sessions>,
    id: String,
    password: Option<String>,
) -> Result<String, String> {
    let profiles = read_profiles(&app)?;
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
