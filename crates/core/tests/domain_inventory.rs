//! Isolated binary: no process-global overrides leak into other test suites.
use apprecch_core::{
    backup, clients,
    creds::MemoryVault,
    network, private,
    tls::{Action, Session, Settings},
};
use std::path::Path;
#[test]
fn selection_offline_mode_exports_and_locking() {
    let d = tempfile::tempdir().unwrap();
    std::env::set_var("APPRECCH_DATA_DIR", d.path());
    let first = clients::list(d.path()).unwrap().current;
    let user = Session::new(first.clone()).unwrap();
    network::save(network::Policy {
        offline: true,
        ..Default::default()
    })
    .unwrap();
    let data = user
        .apply(Action::Import {
            hosts: vec!["example.invalid".into()],
            apps: vec![],
        })
        .unwrap();
    let row = &serde_json::to_value(data).unwrap()["rows"][0];
    let id = row["id"].as_str().unwrap().to_string();
    let rev = row["rev"].as_str().unwrap().to_string();
    assert_eq!(
        user.apply(Action::Check {
            id: id.clone(),
            rev: rev.clone()
        })
        .err()
        .as_deref(),
        Some("network_offline")
    );
    let mut target: apprecch_core::tls::Target =
        serde_json::from_value(row["target"].clone()).unwrap();
    target.watch = true;
    target.registration = "2000-01-01".into();
    user.apply(Action::Save { id, rev, target }).unwrap();
    user.apply(Action::Settings {
        settings: Settings {
            notify: true,
            days: vec![1, 3, 7],
        },
    })
    .unwrap();
    let mut calls = 0;
    for _ in 0..2 {
        let v = user
            .tick(|| {
                calls += 1;
                true
            })
            .unwrap();
        assert!(serde_json::to_value(v).unwrap()["rows"][0]["checked"].is_null());
    }
    assert_eq!(calls, 1);
    let cert = rcgen::generate_simple_self_signed(vec!["sample.invalid".into()]).unwrap();
    let path = d.path().join("sample.crt");
    std::fs::write(&path, cert.cert.pem()).unwrap();
    user.file(String::new(), String::new(), &path).unwrap();
    let report = d.path().join("report.json");
    user.export(&report, false).unwrap();
    assert!(user.export(&report, false).is_err());
    let text = std::fs::read_to_string(&report).unwrap();
    assert!(
        text.contains("sample.invalid")
            && !text.contains("BEGIN CERTIFICATE")
            && !text.contains("sample.crt")
    );
    user.export(&d.path().join("calendar.ics"), true).unwrap();
    // Exercise the same workspace packer used for local and cloud backups.
    // Only the unrelated release history should enter the portable workspace.
    let dir = clients::active_dir();
    std::fs::write(dir.join("releases.json"), b"[]").unwrap();
    let (_, summary) = backup::export_all(
        &MemoryVault::default(),
        "temporary test phrase",
        Some(&dir.join("signing")),
    )
    .unwrap();
    assert_eq!(summary.workspace_files, 1);
    assert_eq!(summary.auxiliary_entries, 0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(clients::active_dir().join("domains.json"))
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
    }
    let other = clients::add(d.path(), "Second", "").unwrap();
    clients::set_current(d.path(), &other.id).unwrap();
    assert!(user.apply(Action::List).is_err());
    let other = Session::new(other.id).unwrap();
    assert_eq!(
        serde_json::to_value(other.apply(Action::List).unwrap()).unwrap()["rows"],
        serde_json::json!([])
    );
    assert!(other
        .file("".into(), "".into(), Path::new("not-a-cert.txt"))
        .is_err());
    private::write(&d.path().join("vault-key.age"), b"damaged").unwrap();
    assert!(other.apply(Action::List).is_err());
}
