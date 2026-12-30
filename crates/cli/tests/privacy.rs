use serde_json::{json, Value};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

const MARKER: &str = "opaque-fixture-marker";

fn cli(root: &Path, args: &[&str], stdin: &str) -> (bool, String) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_apprecch"));
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("APPRECCH_") {
            cmd.env_remove(key);
        }
    }
    let mut child = cmd
        .env("APPRECCH_DATA_DIR", root)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    for bytes in [&output.stdout, &output.stderr] {
        assert!(
            !String::from_utf8_lossy(bytes).contains(MARKER),
            "private marker reached an output stream"
        );
    }
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
    )
}
fn rpc(root: &Path, tool: &str, args: Value) -> Value {
    let packet = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":args}});
    let (ok, out) = cli(root, &["mcp"], &(packet.to_string() + "\n"));
    assert!(ok);
    let response: Value = serde_json::from_str(&out).unwrap();
    response["result"].clone()
}
fn setup() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().join("clients/default");
    std::fs::create_dir_all(&dir).unwrap();
    let data = json!({"current":"a","apps":[{"id":"a","name":"Demo","stores":["oppo","honor"],
        "android_package":"com.example.demo","review_info":{"account":MARKER,"password":MARKER,"access_code":MARKER,"notes":MARKER}}]});
    std::fs::write(dir.join("apps.json"), data.to_string()).unwrap();
    root
}

#[test]
fn list_and_config_errors_are_safe_in_both_shells() {
    let dir = setup();
    let root = dir.path();
    let (ok, out) = cli(root, &["apps", "--json"], "");
    assert!(ok && out.contains("review_configured"));
    let apps = std::fs::read_to_string(root.join("clients/default/apps.json")).unwrap();
    assert!(!apps.contains(MARKER) && !apps.contains("review_info"));
    assert!(std::fs::read_to_string(root.join("secrets.json"))
        .unwrap()
        .contains(MARKER));
    for text in [
        format!("[accounts.oppo]\nclient_secret = \"测试-{MARKER}\" !"),
        format!(r#"{{"apps":"{MARKER}"}}"#),
    ] {
        let path = root.join("bad.toml");
        std::fs::write(&path, text).unwrap();
        let (_, out) = cli(
            root,
            &["config", "check", path.to_str().unwrap(), "--json"],
            "",
        );
        assert!(out.contains("line"));
        let report = rpc(root, "check_config", json!({"path":path}));
        assert!(report.to_string().contains("line"));
    }
}

#[test]
fn cached_queries_filter_without_a_transport() {
    let dir = setup();
    let root = dir.path();
    let rows = ["oppo", "honor"].map(
        |store| json!({"store":store,"store_zh":store,"store_en":store,"state":null,"error":null}),
    );
    let data =
        json!({"a":{"checked_at":100,"checked_by_store":{"oppo":120,"honor":100},"rows":rows}});
    std::fs::write(
        root.join("clients/default/status-cache.json"),
        data.to_string(),
    )
    .unwrap();
    let (ok, out) = cli(
        root,
        &["status", "--cached", "--stores", "oppo", "--json"],
        "",
    );
    assert!(ok);
    let current: Value = serde_json::from_str(&out).unwrap();
    let mcp = rpc(
        root,
        "get_release_status",
        json!({"cached":true,"stores":["oppo"]}),
    );
    for res in [&current, &mcp["structuredContent"]] {
        assert_eq!(res["stores"].as_array().unwrap().len(), 1);
        assert_eq!(res["stores"][0]["store"], "oppo");
        assert_eq!(res["checked_at"], 120);
        assert!(res["checked_by_store"].get("honor").is_none());
    }
    assert!(
        !cli(
            root,
            &["status", "--cached", "--package", "org.example.demo"],
            ""
        )
        .0
    );
    let bad = rpc(
        root,
        "get_release_status",
        json!({"cached":true,"package":"org.example.demo"}),
    );
    assert_eq!(bad["isError"], true);
}

#[test]
fn explicit_push_export_goes_only_to_private_file() {
    let dir = setup();
    let root = dir.path();
    cli(root, &["apps", "--json"], "");
    let v = apprecch_core::creds::FileVault(root.join("secrets.json"));
    use apprecch_core::creds::Vault;
    v.save(
        "client.default.push.a.xiaomi",
        &[
            ("app_id".into(), "demo".into()),
            ("app_secret".into(), MARKER.into()),
        ]
        .into(),
    )
    .unwrap();
    assert!(!cli(root, &["push", "export", "--json"], "").0);
    let file = root.join("push.env");
    let args = [
        "push",
        "export",
        "--output",
        file.to_str().unwrap(),
        "--json",
    ];
    assert!(cli(root, &args, "").0);
    assert!(std::fs::read_to_string(&file).unwrap().contains(MARKER));
    assert!(!cli(root, &args, "").0);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
}
