//! One integration-test process with its own data directory. All values are fixtures.
use apprecch_core::{
    backup, clients,
    creds::{self, Keychain, Values, Vault},
    http::{Request, Transport, UreqTransport},
    network, protection,
};

#[test]
fn session_never_enters_backup_or_disk_and_restore_replaces_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("合成 测试");
    std::env::set_var("APPRECCH_DATA_DIR", &root);
    clients::list(&root).unwrap();
    let id = "honor";
    let temporary: Values = [("id".into(), "ephemeral-test-only".into())].into();
    let saved: Values = creds::set(id)
        .unwrap()
        .fields
        .iter()
        .map(|field| (field.key.to_owned(), "persistent-test-only".to_owned()))
        .collect();
    assert!(creds::validate(id, &saved).is_ok());
    let pass = "synthetic testing only";
    let vault = Keychain;
    let epoch = protection::epoch().unwrap();
    protection::remember(epoch, id, &temporary).unwrap();
    assert!(vault.load(id).unwrap().as_ref() == Some(&temporary));
    assert!(vault.stored(id).unwrap().is_none());
    assert!(backup::export(&vault, pass).is_err());
    vault.save(id, &saved).unwrap();
    assert!(protection::session_keys().is_empty());
    protection::unlock(pass.into(), true).unwrap();
    protection::remember(protection::epoch().unwrap(), id, &temporary).unwrap();
    assert!(vault.load(id).unwrap().as_ref() == Some(&temporary));
    assert!(vault.stored(id).unwrap().as_ref() == Some(&saved));
    let data = std::fs::read(creds::secrets_path()).unwrap();
    assert!(data.starts_with(b"age-encryption.org/"));
    assert!(!String::from_utf8_lossy(&data).contains("test-only"));
    let (archive, _) = backup::export(&vault, pass).unwrap();
    protection::lock();
    assert!(protection::session_keys().is_empty());
    assert!(protection::remember(epoch, id, &temporary).is_err());
    assert!(vault.stored(id).is_err());
    assert!(backup::export(&vault, pass).is_err());
    protection::unlock(pass.into(), false).unwrap();
    vault.delete(id).unwrap();
    assert!(vault.stored(id).unwrap().is_none());
    let epoch = protection::epoch().unwrap();
    protection::remember(epoch, id, &temporary).unwrap();
    protection::remember(epoch, "vivo", &temporary).unwrap();
    backup::import(
        &vault,
        &archive,
        pass,
        &clients::active_dir().join("credential-files"),
    )
    .unwrap();
    assert!(vault.stored(id).unwrap().as_ref() == Some(&saved));
    assert!(vault.load(id).unwrap().as_ref() == Some(&saved));
    assert!(vault.load("vivo").unwrap().as_ref() == Some(&temporary));

    network::save(network::Policy {
        offline: true,
        ..Default::default()
    })
    .unwrap();
    // Must be rejected before URL parsing or any request.
    let request = Request::post("invalid://offline.example.invalid");
    assert!(
        matches!(UreqTransport::default().send(&request), Err(ref e) if e == "network_offline")
    );
    network::save(network::Policy::default()).unwrap();
    let http = Request::get("http://local-test.invalid");
    assert!(matches!(UreqTransport::quick().send(&http), Err(ref e) if e == "HTTPS required"));
}
