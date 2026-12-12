use super::*;
use std::process::Command;

struct TestDir(std::path::PathBuf);
impl TestDir {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("rdpdesk-storage-test-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn child(dir: &Path, phase: &str, unavailable: bool) -> bool {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(["--exact", "storage::tests::storage_child", "--nocapture"])
        .env("RDPDESK_STORAGE_TEST_DIR", dir)
        .env("RDPDESK_STORAGE_TEST_PHASE", phase);
    if unavailable {
        command.env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={}/no-bus", dir.display()),
        );
    }
    command.status().unwrap().success()
}

#[cfg(target_os = "linux")]
#[test]
fn unavailable_keyring_is_reported_without_overwriting_profiles() {
    let dir = TestDir::new();
    assert!(child(&dir.0, "unavailable", true));
}

#[test]
fn atomic_write_sets_private_permissions_and_touches_last_connected() {
    let dir = TestDir::new();
    let path = dir.0.join("profiles.json");
    let p = Profile {
        id: "p1".into(),
        name: "Server".into(),
        host: "10.0.0.1".into(),
        ..Default::default()
    };
    write_profiles(&path, &[p]).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    touch_last_connected(&path, "p1", 1_700_000_000).unwrap();
    let loaded = read_profiles(&path).unwrap();
    assert_eq!(loaded[0].last_connected, Some(1_700_000_000));
    // Ensure no temp files were left behind
    let count = fs::read_dir(&dir.0).unwrap().count();
    assert_eq!(count, 1);
}

#[test]
fn settings_roundtrip() {
    let dir = TestDir::new();
    let path = dir.0.join("settings.json");
    assert!(!load_settings(&path).minimize_to_tray);
    save_settings(
        &path,
        &AppSettings {
            minimize_to_tray: true,
            freerdp_path: "/usr/local/bin/xfreerdp3".into(),
            theme: "dark".into(),
        },
    )
    .unwrap();
    let loaded = load_settings(&path);
    assert!(loaded.minimize_to_tray);
    assert_eq!(loaded.freerdp_path, "/usr/local/bin/xfreerdp3");
    assert_eq!(loaded.theme, "dark");
}

#[test]
#[ignore = "Opt-in: creates and deletes synthetic credentials in the desktop keyring"]
fn profiles_persist_across_processes() {
    let dir = TestDir::new();
    let phases = ["save", "edit", "verify", "clear", "delete"];
    let mut passed = true;
    for phase in phases {
        if !child(&dir.0, phase, false) {
            passed = false;
            break;
        }
    }
    // Only the two random test IDs are ever touched, even after a failure.
    let cleaned = child(&dir.0, "cleanup", false);
    assert!(
        passed && cleaned,
        "Synthetic save/restart/load regression failed"
    );
}

#[test]
fn storage_child() {
    let Ok(dir) = std::env::var("RDPDESK_STORAGE_TEST_DIR") else {
        return;
    };
    let dir = Path::new(&dir);
    assert!(dir
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .starts_with("rdpdesk-storage-test-"));
    let path = dir.join("profiles.json");
    let token = dir.file_name().unwrap().to_str().unwrap();
    let id_a = format!("{token}-a");
    let id_b = format!("{token}-b");
    let a = || Profile {
        id: id_a.clone(),
        name: "Synthetic A".into(),
        host: "example.invalid".into(),
        username: "test-user".into(),
        domain: "TEST".into(),
        password: "synthetic-a-v1".into(),
        gateway_password: "synthetic-gateway-a".into(),
        ..Default::default()
    };
    let b = || Profile {
        id: id_b.clone(),
        name: "Synthetic B".into(),
        password: "synthetic-b".into(),
        gateway_password: "synthetic-gateway-b".into(),
        ..a()
    };
    let phase = std::env::var("RDPDESK_STORAGE_TEST_PHASE").unwrap();
    match phase.as_str() {
        "unavailable" => {
            let original = vec![Profile {
                password: String::new(),
                gateway_password: String::new(),
                ..a()
            }];
            write_profiles(&path, &original).unwrap();
            let before = fs::read(&path).unwrap();
            assert!(
                load_profiles(&path).is_err(),
                "Unavailable storage must not become an empty password"
            );
            assert!(load_profile_views(&path).is_err());
            assert!(save_profile(&path, a()).is_err());
            assert!(save_profile_view(
                &path,
                a(),
                SecretChange::Set("pw".into()),
                SecretChange::Keep,
            )
            .is_err());
            assert_eq!(before, fs::read(&path).unwrap());
            assert!(delete_profile(&path, id_a.clone()).is_err());
            assert!(delete_profile_view(&path, id_a).is_err());
            assert_eq!(before, fs::read(&path).unwrap());
        }
        "save" => {
            save_profile(&path, a()).unwrap();
            save_profile(&path, b()).unwrap();
            assert_disk_has_no_passwords(&path);
        }
        "edit" => {
            let mut profiles = load_profiles(&path).unwrap();
            assert_eq!(profiles.len(), 2);
            let a = profiles.iter_mut().find(|p| p.id == id_a).unwrap();
            assert_eq!(a.password, "synthetic-a-v1");
            assert_eq!(a.gateway_password, "synthetic-gateway-a");
            a.name = "Renamed A".into();
            a.username = "edited-user".into();
            a.domain = "EDITED".into();
            a.password = "synthetic-a-v2".into();
            save_profile(&path, a.clone()).unwrap();
        }
        "verify" => {
            let profiles = load_profiles(&path).unwrap();
            let a = profiles.iter().find(|p| p.id == id_a).unwrap();
            let b = profiles.iter().find(|p| p.id == id_b).unwrap();
            assert_eq!(a.name, "Renamed A");
            assert_eq!(a.username, "edited-user");
            assert_eq!(a.domain, "EDITED");
            assert_eq!(a.password, "synthetic-a-v2");
            assert_eq!(a.gateway_password, "synthetic-gateway-a");
            assert_eq!(b.password, "synthetic-b");
            assert_eq!(b.gateway_password, "synthetic-gateway-b");
            assert_disk_has_no_passwords(&path);
        }
        "clear" => {
            let mut profiles = load_profiles(&path).unwrap();
            let a = profiles.iter_mut().find(|p| p.id == id_a).unwrap();
            a.password.clear();
            a.gateway_password.clear();
            save_profile(&path, a.clone()).unwrap();
        }
        "delete" => {
            let profiles = load_profiles(&path).unwrap();
            let a = profiles.iter().find(|p| p.id == id_a).unwrap();
            assert!(a.password.is_empty() && a.gateway_password.is_empty());
            let remaining = delete_profile(&path, id_a.clone()).unwrap();
            assert_eq!(remaining.len(), 1);
            assert_eq!(remaining[0].password, "synthetic-b");
            assert_eq!(remaining[0].gateway_password, "synthetic-gateway-b");
            assert!(delete_profile(&path, id_b.clone()).unwrap().is_empty());
            for id in [&id_a, &id_b] {
                for kind in ["password", "gateway-password"] {
                    assert!(read_secret(id, kind).unwrap().is_none());
                }
            }
        }
        "cleanup" => {
            for id in [&id_a, &id_b] {
                for kind in ["password", "gateway-password"] {
                    write_secret(id, kind, "").unwrap();
                }
            }
        }
        _ => panic!("Unknown synthetic test phase"),
    }
}

fn assert_disk_has_no_passwords(path: &Path) {
    let json = fs::read_to_string(path).unwrap();
    for secret in [
        "synthetic-a-v1",
        "synthetic-a-v2",
        "synthetic-b",
        "synthetic-gateway-a",
        "synthetic-gateway-b",
    ] {
        assert!(!json.contains(secret));
    }
    let profiles = read_profiles(path).unwrap();
    assert!(profiles
        .iter()
        .all(|p| p.password.is_empty() && p.gateway_password.is_empty()));
}
