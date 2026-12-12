#[test]
fn saved_credentials_use_a_persistent_backend() {
    // A memory-only backend can appear to save successfully, then lose the
    // password at logout/reboot. Keep that regression out of release builds.
    assert!(
        matches!(
            keyring::default::default_credential_builder().persistence(),
            keyring::credential::CredentialPersistence::UntilDelete
        ),
        "Saved RDP passwords must persist until explicitly deleted"
    );
}
