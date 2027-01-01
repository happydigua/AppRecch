//! Regression tests use synthetic values in isolated client libraries only.
use apprecch_core::{
    adapters::QueryRow,
    apple_signing,
    apps::{self, App, ReviewInfo},
    backup, cache,
    clients::{self, ClientVault},
    creds::{self, MemoryVault, Values, Vault},
    http::MockTransport,
};
use std::fs;
fn values() -> Values {
    [("field".into(), "fixture-only".into())].into()
}

#[test]
fn review_migration_is_private_per_client_and_explicitly_clearable() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("clients/a/apps.json");
    let app = App {
        name: "A".into(),
        android_package: "com.example.demo".into(),
        review_info: ReviewInfo {
            account: "fixture-only-user".into(),
            password: "fixture-only-pass".into(),
            access_code: "fixture-only-code".into(),
            notes: "fixture-only-notes".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let mut saved = apps::upsert(&path, app).unwrap().apps.remove(0);
    assert!(saved.review_configured && saved.review_info.is_empty());
    assert!(!fs::read_to_string(&path).unwrap().contains("fixture-only"));
    assert!(!apps::public_summary(&saved)
        .to_string()
        .contains("fixture-only"));
    assert!(apps::review(&d.path().join("clients/b/apps.json"), &saved).is_err());
    saved.last_release_notes = "update".into();
    let mut updated = apps::upsert(&path, saved).unwrap().apps.remove(0);
    assert_eq!(
        apps::review(&path, &updated).unwrap().password,
        "fixture-only-pass"
    );
    updated.clear_review = true;
    assert!(!apps::upsert(&path, updated).unwrap().apps[0].review_configured);
    assert!(!fs::read_to_string(d.path().join("secrets.json"))
        .unwrap()
        .contains("fixture-only"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for f in [path, d.path().join("secrets.json")] {
            assert_eq!(fs::metadata(f).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}

#[test]
fn migration_failure_keeps_source_untouched() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("clients/a/apps.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let original =
        r#"{"apps":[{"id":"old","name":"Demo","review_info":{"password":"fixture-only"}}]}"#;
    fs::write(&path, original).unwrap();
    fs::write(d.path().join("secrets.json"), "broken").unwrap();
    assert!(apps::load(&path).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}

#[test]
fn account_bindings_cannot_fall_back_or_be_reused() {
    let d = tempfile::tempdir().unwrap();
    let v = MemoryVault::default();
    v.save("oppo", &values()).unwrap();
    let first = clients::add_account(d.path(), "oppo", "A").unwrap();
    let app = App {
        name: "Demo".into(),
        stores: vec!["oppo".into()],
        accounts: [("oppo".into(), first.id.clone())].into(),
        ..Default::default()
    };
    assert!(clients::app_vault(&app, "oppo", &v)
        .load("oppo")
        .unwrap()
        .is_none());
    let path = d.path().join("apps.json");
    let lib = apps::upsert(&path, app).unwrap();
    assert!(clients::remove_account(d.path(), &v, "oppo", &first.id).is_err());
    apps::delete(&path, &lib.apps[0].id).unwrap();
    clients::remove_account(d.path(), &v, "oppo", &first.id).unwrap();
    let second = clients::add_account(d.path(), "oppo", "A").unwrap();
    assert_ne!(first.id, second.id);
}

#[test]
fn partial_cache_preserves_unchecked_rows_and_times() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("status.json");
    let row = |store: &str| QueryRow {
        store: store.into(),
        store_zh: String::new(),
        store_en: String::new(),
        state: None,
        error: None,
    };
    let data = serde_json::json!({"a":{"checked_at":12,"rows":[row("oppo"),row("vivo")]}});
    fs::write(&path, data.to_string()).unwrap();
    let saved = cache::update(
        &path,
        "a",
        vec![row("oppo")],
        Some(&["oppo".into(), "vivo".into()]),
    )
    .unwrap();
    assert_eq!(saved.checked_at, 12);
    assert_eq!(saved.checked_by_store["vivo"], 12);
    assert!(saved.checked_by_store["oppo"] > 12);
    assert!(saved.clone().select(&["honor".into()]).is_none());
    assert_eq!(saved.select(&["oppo".into()]).unwrap().rows.len(), 1);
}

#[test]
fn backup_includes_workspace_and_isolates_restored_files() {
    let d = tempfile::tempdir().unwrap();
    let raw = creds::FileVault(d.path().join("secrets.json"));
    let original = clients::dir_in(d.path(), "original");
    let v = ClientVault::new(&raw, "original");
    let app = App {
        name: "Demo".into(),
        review_info: ReviewInfo {
            password: "fixture-only".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    apps::upsert(&original.join("apps.json"), app).unwrap();
    fs::create_dir_all(original.join("metadata/demo")).unwrap();
    fs::write(original.join("metadata/demo/icon.png"), b"mock-image").unwrap();
    fs::write(original.join("releases.json"), "[]").unwrap();
    fs::write(original.join("miniprograms.json"), "[]").unwrap();
    for key in ["push.demo.oppo", "mp:demo", "backup.demo"] {
        v.save(key, &values()).unwrap();
    }
    let keyfile = d.path().join("fixture.json");
    fs::write(&keyfile, "fixture-only").unwrap();
    v.save(
        "google_play",
        &[("key_file".into(), keyfile.display().to_string())].into(),
    )
    .unwrap();
    let pass = "test fixture passphrase";
    let (data, _) = backup::export_all(&v, pass, Some(&original.join("signing"))).unwrap();
    fs::remove_file(keyfile).unwrap();
    let mut paths = vec![];
    for client in ["a", "b"] {
        let target = clients::dir_in(d.path(), client);
        let v = ClientVault::new(&raw, client);
        backup::import_all(
            &v,
            &data,
            pass,
            &target.join("credential-files"),
            Some(&target.join("signing")),
        )
        .unwrap();
        assert!(v.stored("backup.demo").unwrap().is_none());
        for key in ["push.demo.oppo", "mp:demo"] {
            assert!(v.stored(key).unwrap().is_some());
        }
        let key = std::path::PathBuf::from(&v.stored("google_play").unwrap().unwrap()["key_file"]);
        assert!(key.starts_with(&target));
        assert_eq!(fs::read_to_string(&key).unwrap(), "fixture-only");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&key).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        paths.push(key);
        let path = target.join("apps.json");
        assert_eq!(
            apps::review(&path, &apps::load(&path).unwrap().apps[0])
                .unwrap()
                .password,
            "fixture-only"
        );
        assert_eq!(
            fs::read(target.join("metadata/demo/icon.png")).unwrap(),
            b"mock-image"
        );
        assert!(target.join("releases.json").exists());
    }
    assert_ne!(paths[0], paths[1]);
    assert_eq!(fs::read_to_string(&paths[0]).unwrap(), "fixture-only");
    let v = ClientVault::new(&raw, "a");
    let target = clients::dir_in(d.path(), "a");
    let preview = backup::preview(&v, &data, pass, &target).unwrap();
    assert!(preview.conflicts > 0 && preview.blocked);
    assert!(backup::import_all(
        &v,
        &data,
        pass,
        &target.join("credential-files"),
        Some(&target.join("signing"))
    )
    .is_err());
    assert_eq!(fs::read_to_string(&paths[0]).unwrap(), "fixture-only");
}

#[test]
fn export_does_not_consult_environment_overrides() {
    struct Override;
    impl Vault for Override {
        fn stored(&self, _: &str) -> Result<Option<Values>, String> {
            Ok(None)
        }
        fn load(&self, _: &str) -> Result<Option<Values>, String> {
            panic!("effective values must not enter backup")
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn save(&self, _: &str, _: &Values) -> Result<(), String> {
            unreachable!()
        }
    }
    assert!(backup::export(&Override, "test fixture passphrase").is_err());
}

#[test]
fn weak_certificate_password_is_rejected_before_creation() {
    let d = tempfile::tempdir().unwrap();
    let mock = MockTransport::new(|_| panic!("no requests"));
    let result = apple_signing::create_certificate(
        &MemoryVault::default(),
        &mock,
        d.path(),
        "IOS_DEVELOPMENT",
        "Demo",
        "tiny",
    );
    assert!(matches!(result,Err(e) if e.contains("12")));
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}

#[test]
fn failed_restore_rolls_back_new_files_signing_and_account_indexes() {
    struct ReadOnly;
    impl Vault for ReadOnly {
        fn load(&self, _: &str) -> Result<Option<Values>, String> {
            Ok(None)
        }
        fn save(&self, _: &str, _: &Values) -> Result<(), String> {
            Err("simulated vault failure".into())
        }
        fn delete(&self, _: &str) -> Result<(), String> {
            panic!("refusing to delete old credentials")
        }
    }
    let d = tempfile::tempdir().unwrap();
    let from = d.path().join("source");
    let to = d.path().join("target");
    let v = MemoryVault::default();
    clients::add_account(&from, "oppo", "Imported").unwrap();
    clients::add_account(&to, "oppo", "Existing").unwrap();
    let previous = fs::read(to.join("accounts.json")).unwrap();
    let file = from.join("sample.json");
    fs::write(&file, "fixture-only").unwrap();
    v.save("google_play", &[("key_file".into(), file.display().to_string())].into())
        .unwrap();
    let item = apprecch_core::signing::add_bytes(
        &from.join("signing"),
        &v,
        "sample.jks",
        include_bytes!("../src/testdata/signing-test.jks"),
        Some("testpass"),
        None,
    )
    .unwrap();
    fs::write(from.join("releases.json"), "[]").unwrap();
    let pass = "test fixture passphrase";
    let (data, _) = backup::export_all(&v, pass, Some(&from.join("signing"))).unwrap();
    let keys = to.join("credential-files");
    let saved = keys.join("google_play/existing.json");
    fs::create_dir_all(saved.parent().unwrap()).unwrap();
    fs::write(&saved, "original").unwrap();
    let signing = to.join("signing");
    let result = backup::import_all(&ReadOnly, &data, pass, &keys, Some(&signing));
    assert_eq!(result.unwrap_err(), "simulated vault failure");
    assert!(!to.join("releases.json").exists());
    assert_eq!(fs::read(to.join("accounts.json")).unwrap(), previous);
    assert_eq!(fs::read_to_string(&saved).unwrap(), "original");
    assert_eq!(fs::read_dir(saved.parent().unwrap()).unwrap().count(), 1);
    assert!(!signing.join("signing.json").exists());
    assert!(!apprecch_core::signing::stored_file(&signing, &item).exists());
    let retry = MemoryVault::default();
    backup::import_all(&retry, &data, pass, &keys, Some(&signing)).unwrap();
    assert!(apprecch_core::signing::stored_file(&signing, &item).exists());
    assert_eq!(clients::accounts(&to).len(), 2);
}
