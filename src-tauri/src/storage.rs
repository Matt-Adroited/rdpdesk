use crate::profile::{Profile, ProfileView, SecretChange};
use keyring::Entry;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::{fs, path::Path};
use uuid::Uuid;

const KEYRING_SERVICE: &str = "dev.matt.rdpdesk";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub minimize_to_tray: bool,
    pub freerdp_path: String,
    pub theme: String, // "system" | "dark" | "light"
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            minimize_to_tray: false,
            freerdp_path: String::new(),
            theme: String::from("system"),
        }
    }
}

#[cfg(unix)]
pub fn set_private_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
pub fn set_private_permissions(_path: &Path) {}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Invalid path: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = parent.join(format!(".tmp-{}-{}", Uuid::new_v4(), path.file_name().and_then(|n| n.to_str()).unwrap_or("file")));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        set_private_permissions(&tmp);
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })?;
    set_private_permissions(path);
    Ok(())
}

pub fn load_settings(path: &Path) -> AppSettings {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(path: &Path, settings: &AppSettings) -> Result<(), String> {
    let data = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    atomic_write(path, data.as_bytes())
}

fn secret_entry(profile_id: &str, kind: &str) -> Result<Entry, String> {
    Entry::new(KEYRING_SERVICE, &format!("profile:{profile_id}:{kind}"))
        .map_err(|e| format!("Could not access the desktop keyring: {e}"))
}

pub fn read_secret(profile_id: &str, kind: &str) -> Result<Option<String>, String> {
    match secret_entry(profile_id, kind)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!(
            "Could not read the {kind} from the desktop keyring. Unlock your wallet and try again: {e}"
        )),
    }
}

fn write_secret(profile_id: &str, kind: &str, value: &str) -> Result<(), String> {
    let entry = secret_entry(profile_id, kind)?;
    if value.is_empty() {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => {
                return Err(format!(
                    "Could not clear the {kind} in the desktop keyring: {e}"
                ))
            }
        }
    } else {
        entry
            .set_password(value)
            .map_err(|e| format!("Could not save the {kind} in the desktop keyring: {e}"))?;
    }
    Ok(())
}

fn apply_secret_change(profile_id: &str, kind: &str, change: &SecretChange) -> Result<(), String> {
    match change {
        SecretChange::Keep => Ok(()),
        SecretChange::Clear => write_secret(profile_id, kind, ""),
        SecretChange::Set(val) => write_secret(profile_id, kind, val),
    }
}

fn sort_key(p: &Profile) -> (String, String) {
    (p.group.trim().to_lowercase(), p.name.to_lowercase())
}

/// Move legacy plaintext secrets into the keyring and hydrate the copy sent
/// to callers that need full profiles (e.g. migration & tests). Never turn an
/// inaccessible keyring into blank passwords that a later Save could erase.
#[allow(dead_code)]
pub fn load_profiles(path: &Path) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(path)?;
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
            profile.password = read_secret(&profile.id, "password")?.unwrap_or_default();
        }
        if profile.gateway_password.is_empty() {
            profile.gateway_password =
                read_secret(&profile.id, "gateway-password")?.unwrap_or_default();
        }
    }
    if migrated {
        let mut disk_profiles = profiles.clone();
        for profile in &mut disk_profiles {
            profile.password.clear();
            profile.gateway_password.clear();
        }
        write_profiles(path, &disk_profiles)?;
    }
    profiles.sort_by_key(sort_key);
    Ok(profiles)
}

/// Frontend-safe profile loader: migrates legacy plaintext passwords into the
/// keyring, then returns `ProfileView`s with `has_password` /
/// `has_gateway_password` flags and empty plaintext password fields.
pub fn load_profile_views(path: &Path) -> Result<Vec<ProfileView>, String> {
    let mut profiles = read_profiles(path)?;
    let mut migrated = false;
    let mut views = Vec::with_capacity(profiles.len());

    for profile in &mut profiles {
        let has_pw = if !profile.password.is_empty() {
            let password = profile.password.clone();
            write_secret(&profile.id, "password", &password)?;
            profile.password.clear();
            migrated = true;
            true
        } else {
            read_secret(&profile.id, "password")?.is_some()
        };

        let has_gw_pw = if !profile.gateway_password.is_empty() {
            let password = profile.gateway_password.clone();
            write_secret(&profile.id, "gateway-password", &password)?;
            profile.gateway_password.clear();
            migrated = true;
            true
        } else {
            read_secret(&profile.id, "gateway-password")?.is_some()
        };

        views.push(ProfileView::from_profile(profile.clone(), has_pw, has_gw_pw));
    }

    if migrated {
        write_profiles(path, &profiles)?;
    }

    views.sort_by_key(|v| sort_key(&v.profile));
    Ok(views)
}

pub fn read_profiles(path: &Path) -> Result<Vec<Profile>, String> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&data).map_err(|e| format!("profiles.json is corrupt: {e}"))
}

fn write_profiles(path: &Path, profiles: &[Profile]) -> Result<(), String> {
    let data = serde_json::to_string_pretty(profiles).map_err(|e| e.to_string())?;
    atomic_write(path, data.as_bytes())
}

#[allow(dead_code)]
pub fn save_profile(path: &Path, mut profile: Profile) -> Result<Vec<Profile>, String> {
    if profile.name.trim().is_empty() {
        return Err("Profile needs a name".into());
    }
    let password = profile.password.clone();
    let gateway_password = profile.gateway_password.clone();
    profile.password.clear();
    profile.gateway_password.clear();
    let mut profiles = read_profiles(path)?;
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
    write_secret(&profile_id, "password", &password)?;
    write_secret(&profile_id, "gateway-password", &gateway_password)?;
    write_profiles(path, &profiles)?;
    load_profiles(path)
}

/// Save a profile from the frontend using explicit `SecretChange` directives so
/// existing keyring passwords are preserved without ever round-tripping through JS.
pub fn save_profile_view(
    path: &Path,
    mut profile: Profile,
    password_change: SecretChange,
    gateway_password_change: SecretChange,
) -> Result<(String, Vec<ProfileView>), String> {
    if profile.name.trim().is_empty() {
        return Err("Profile needs a name".into());
    }
    profile.name = profile.name.trim().to_string();
    profile.group = profile.group.trim().to_string();
    profile.sound = profile.effective_audio_mode() == "redirect";
    profile.password.clear();
    profile.gateway_password.clear();

    let mut profiles = read_profiles(path)?;
    let profile_id = if profile.id.is_empty() {
        profile.id = Uuid::new_v4().to_string();
        let id = profile.id.clone();
        profiles.push(profile);
        id
    } else if let Some(existing) = profiles.iter_mut().find(|p| p.id == profile.id) {
        let id = profile.id.clone();
        // Preserve last_connected if the frontend didn't send an updated value
        if profile.last_connected.is_none() {
            profile.last_connected = existing.last_connected;
        }
        *existing = profile;
        id
    } else {
        let id = profile.id.clone();
        profiles.push(profile);
        id
    };

    apply_secret_change(&profile_id, "password", &password_change)?;
    apply_secret_change(&profile_id, "gateway-password", &gateway_password_change)?;
    write_profiles(path, &profiles)?;
    let views = load_profile_views(path)?;
    Ok((profile_id, views))
}

#[allow(dead_code)]
pub fn delete_profile(path: &Path, id: String) -> Result<Vec<Profile>, String> {
    let mut profiles = read_profiles(path)?;
    profiles.retain(|p| p.id != id);
    write_secret(&id, "password", "")?;
    write_secret(&id, "gateway-password", "")?;
    write_profiles(path, &profiles)?;
    load_profiles(path)
}

pub fn delete_profile_view(path: &Path, id: String) -> Result<Vec<ProfileView>, String> {
    let mut profiles = read_profiles(path)?;
    profiles.retain(|p| p.id != id);
    write_secret(&id, "password", "")?;
    write_secret(&id, "gateway-password", "")?;
    write_profiles(path, &profiles)?;
    load_profile_views(path)
}

pub fn touch_last_connected(path: &Path, id: &str, ts: u64) -> Result<(), String> {
    let mut profiles = read_profiles(path)?;
    if let Some(p) = profiles.iter_mut().find(|p| p.id == id) {
        p.last_connected = Some(ts);
        write_profiles(path, &profiles)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "storage_tests.rs"]
mod tests;
