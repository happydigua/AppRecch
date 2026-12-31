//! Import a config file and keep only the accounts the stores accept.
//!
//! The file is checked offline first. Then each account it would save is
//! checked live with that store's read-only call, while its values are
//! held only in memory: accepted accounts are saved to the local secrets file,
//! accounts the store rejects are not. Accounts whose store can't be
//! reached are kept out too, unless listed in `force`. Nothing is retried.
//! The returned [`Undo`] puts back exactly what was there before.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;

use crate::adapters::{self, ErrorKind, Verified};
use crate::config::{self, Report};
use crate::creds::{self, MemoryVault, Values, Vault};
use crate::http::Transport;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Live {
    /// The store accepted the account.
    Verified,
    /// The store turned it down; not saved.
    Rejected,
    /// The store couldn't be reached; not saved unless forced.
    Unreachable,
    /// Saved after the store couldn't be reached, as asked.
    Forced,
    /// The store has no call to check it without an app; saved.
    Unchecked,
}

/// What a store said about one account. Never holds a secret.
#[derive(Debug, Clone, Serialize)]
pub struct Checked {
    /// Client id; empty for the client currently chosen.
    pub client: String,
    /// Credential set id, with `#account` for extra accounts.
    pub account: String,
    pub live: Live,
    /// The store's own reason, scrubbed of the account's values.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// Packages from the file that this account doesn't have.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub missing_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    #[serde(flatten)]
    pub report: Report,
    pub checked: Vec<Checked>,
}

/// What an import changed, to put back. Kept only in memory: it may hold
/// the account values that were replaced.
#[derive(Default)]
pub struct Undo {
    keys: Vec<(String, Option<Values>)>,
    files: Vec<(PathBuf, Option<Vec<u8>>)>,
    new_dirs: Vec<PathBuf>,
}

impl std::fmt::Debug for Undo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Undo({} keys, {} files)", self.keys.len(), self.files.len())
    }
}

impl Undo {
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.files.is_empty() && self.new_dirs.is_empty()
    }

    /// One undo for an import followed by `later` (a retry of it).
    pub fn then(mut self, later: Undo) -> Undo {
        self.keys.extend(later.keys);
        let mut files = later.files;
        files.extend(self.files);
        self.files = files;
        self.new_dirs.extend(later.new_dirs);
        self
    }

    /// Puts back the saved secrets and files as they were.
    pub fn apply(self, raw: &dyn Vault) -> Result<(), String> {
        for (id, old) in self.keys.into_iter().rev() {
            match old {
                Some(v) => raw.save(&id, &v)?,
                None => raw.delete(&id)?,
            }
        }
        for (path, old) in self.files {
            match old {
                Some(b) => crate::private::write(&path, &b)?,
                None => {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
        for d in self.new_dirs {
            // Only folders this import created, holding only what it wrote.
            let _ = std::fs::remove_dir_all(d);
        }
        Ok(())
    }
}

/// Wraps the local secrets file: every save is checked with the store first.
struct Gate<'a> {
    raw: &'a dyn Vault,
    t: &'a dyn Transport,
    force: &'a [String],
    root: &'a Path,
    source: &'a str,
    current: String,
    checked: Mutex<Vec<Checked>>,
    undo: Mutex<Vec<(String, Option<Values>)>>,
}

/// `client.<c>.<set>.<acc>` → (client, `set` or `set#acc`).
fn split_id(id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix("client.")?;
    let mut parts = rest.rsplitn(3, '.');
    let acc = parts.next()?;
    let set = parts.next()?;
    let client = parts.next()?;
    creds::set(set)?;
    let key = if acc == crate::clients::DEFAULT { set.to_string() } else { format!("{set}#{acc}") };
    Some((client.to_string(), key))
}

impl Gate<'_> {
    fn check(&self, client: &str, account: &str, values: &Values) -> (Live, String, Vec<String>) {
        let owner = crate::clients::load(self.root)
            .and_then(|c| c.clients.into_iter().find(|c| c.id == client))
            .map(|c| c.name);
        let packages = file_packages(self.source, client == self.current, owner.as_deref());
        check_account(self.t, account, values, &packages)
    }
}

/// Checks one account's values with its store (read-only), and looks up
/// `packages` (store id → package names) under it. Returns what the store
/// said, its reason scrubbed of the values, and packages it doesn't have.
pub fn check_account(t: &dyn Transport, account: &str, values: &Values, packages: &BTreeMap<String, Vec<String>>) -> (Live, String, Vec<String>) {
    {
        let set = account.split('#').next().unwrap_or(account);
        let mem = MemoryVault::default();
        if mem.save(set, values).is_err() {
            return (Live::Unchecked, String::new(), vec![]);
        }
        let classify = |e: adapters::StoreError| match e.kind {
            ErrorKind::Network => (Live::Unreachable, e.detail),
            ErrorKind::Unsupported => (Live::Unchecked, String::new()),
            _ => (Live::Rejected, e.detail),
        };
        let stores: Vec<&String> = packages.keys().filter(|s| creds::set_for_store(s) == Some(set)).collect();
        match adapters::verify(&mem, t, set) {
            Err(e) => {
                let (l, why) = classify(e);
                (l, creds::redact(&why, values), vec![])
            }
            Ok(v) => {
                // Look up each app of the file under this account (read-only).
                let mut missing = vec![];
                let mut confirmed = v == Verified::Online;
                for s in stores {
                    for pkg in &packages[s] {
                        match adapters::query(&mem, t, s, pkg) {
                            Ok(_) => confirmed = true,
                            Err(e) if e.kind == ErrorKind::AppNotFound => {
                                confirmed |= v == Verified::LocalOnly;
                                missing.push(pkg.clone());
                            }
                            Err(e) if v == Verified::LocalOnly => {
                                let (l, why) = classify(e);
                                return (l, creds::redact(&why, values), vec![]);
                            }
                            Err(_) => {}
                        }
                    }
                }
                missing.dedup();
                (if confirmed { Live::Verified } else { Live::Unchecked }, String::new(), missing)
            }
        }
    }
}

impl Vault for Gate<'_> {
    fn entries(&self, prefix: &str) -> Result<Vec<String>, String> {
        self.raw.entries(prefix)
    }
    fn stored(&self, id: &str) -> Result<Option<Values>, String> {
        self.raw.stored(id)
    }
    fn load(&self, id: &str) -> Result<Option<Values>, String> {
        self.raw.load(id)
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.raw.delete(id)
    }
    fn save(&self, id: &str, values: &Values) -> Result<(), String> {
        let Some((client, account)) = split_id(id) else {
            return self.raw.save(id, values);
        };
        let (mut live, reason, missing_apps) = self.check(&client, &account, values);
        let confirmed = self
            .force
            .iter()
            .any(|id| id == &format!("{client}:{account}") || (client == self.current && id == &account));
        if live == Live::Unreachable && confirmed {
            live = Live::Forced;
        }
        let keep = matches!(live, Live::Verified | Live::Unchecked | Live::Forced);
        if keep {
            let old = self.raw.load(id)?;
            self.raw.save(id, values)?;
            self.undo.lock().unwrap().push((id.to_string(), old));
        }
        self.checked.lock().unwrap().push(Checked { client, account, live, reason, missing_apps });
        Ok(())
    }
}

fn file_packages(text: &str, include_top: bool, client_name: Option<&str>) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let Ok(cfg) = config::parse(text) else { return out };
    let apps = cfg.apps.iter().filter(|_| include_top).chain(
        cfg.clients
            .iter()
            .filter(|c| client_name.is_some_and(|n| c.name.trim().eq_ignore_ascii_case(n)))
            .flat_map(|c| c.apps.iter()),
    );
    for a in apps {
        let app = crate::apps::App {
            android_package: a.android_package.trim().to_string(),
            harmony_bundle: a.harmony_bundle.trim().to_string(),
            ios_bundle_id: a.ios_bundle_id.trim().to_string(),
            macos_bundle_id: a.macos_bundle_id.trim().to_string(),
            store_ids: a.store_ids.clone(),
            ..Default::default()
        };
        for s in &a.stores {
            if let Some(p) = app.package_for(s) {
                let v = out.entry(s.clone()).or_default();
                if !v.contains(&p.to_string()) {
                    v.push(p.to_string());
                }
            }
        }
    }
    out
}

/// Checks the file, then saves what the stores accept (see the module docs).
/// A blocked file (errors, blank template) saves nothing.
pub fn import(
    text: &str,
    base: Option<&Path>,
    root: &Path,
    raw: &dyn Vault,
    t: &dyn Transport,
    force: &[String],
) -> (Outcome, Undo) {
    let _scope = crate::clients::enter(crate::clients::active());
    let mut first = config::apply_all(text, base, root, raw, true);
    first.judge();
    if first.verdict == "blocked" {
        return (Outcome { report: first, checked: vec![] }, Undo::default());
    }
    // Remember the files the save may touch.
    let clients_file = root.join("clients.json");
    let dirs: Vec<PathBuf> = std::fs::read_dir(root.join("clients"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    let mut files = vec![(clients_file.clone(), std::fs::read(&clients_file).ok())];
    for d in &dirs {
        for name in ["apps.json", "account-drafts.json"] {
            let p = d.join(name);
            files.push((p.clone(), std::fs::read(&p).ok()));
        }
    }

    let gate = Gate {
        raw,
        t,
        force,
        root,
        source: text,
        current: crate::clients::active(),
        checked: Mutex::new(vec![]),
        undo: Mutex::new(vec![]),
    };
    let mut report = config::apply_all(text, base, root, &gate, false);
    let checked = gate.checked.into_inner().unwrap();
    // Accounts the store turned down weren't saved: say so in the report.
    let dropped: Vec<&Checked> = checked.iter().filter(|c| matches!(c.live, Live::Rejected | Live::Unreachable)).collect();
    report.accounts.retain(|a| {
        let id = a.rsplit(" / ").next().unwrap_or(a);
        let owner = a
            .rsplit_once(" / ")
            .and_then(|(name, _)| crate::clients::find(root, name).ok())
            .map(|c| c.id)
            .unwrap_or_else(crate::clients::active);
        !dropped.iter().any(|c| c.account == id && c.client == owner)
    });
    report.judge();
    if !dropped.is_empty() && report.verdict == "ready" {
        report.verdict = "attention".into();
    }
    let new_dirs = std::fs::read_dir(root.join("clients"))
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| !dirs.contains(p)).collect())
        .unwrap_or_default();
    let undo = Undo { keys: gate.undo.into_inner().unwrap(), files, new_dirs };
    (Outcome { report, checked }, undo)
}

/// Checks the file and each account with its store, saving nothing:
/// the save runs against a throwaway folder and an in-memory vault.
pub fn check(text: &str, base: Option<&Path>, t: &dyn Transport) -> Outcome {
    let Ok(tmp) = tempfile::Builder::new().prefix("apprecch-check-").tempdir() else {
        let mut report = Report::default();
        report.dry_run = true;
        report.verdict = "blocked".into();
        return Outcome { report, checked: vec![] };
    };
    let mem = MemoryVault::default();
    let (mut out, _) = import(text, base, tmp.path(), &mem, t, &[]);
    out.report.dry_run = true;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn root(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("apprecch-import-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const FILE: &str = r#"{
      "apps": [{"name": "Ledger", "android_package": "com.acme.ledger", "stores": ["oppo", "honor"]}],
      "accounts": {
        "oppo": {"client_id": "good-id", "client_secret": "good-secret"},
        "honor": {"client_id": "bad-id", "client_secret": "bad-secret"},
        "vivo": {"access_key": "k", "access_secret": "s"}
      }
    }"#;

    fn transport() -> MockTransport {
        MockTransport::new(|req| {
            if req.url.contains("heytapmobi") && req.url.ends_with("/developer/v1/token") {
                MockTransport::ok(r#"{"errno":0,"data":{"access_token":"t"}}"#)
            } else if req.url.contains("heytapmobi") {
                MockTransport::ok(r#"{"errno":0,"data":{"app_name":"Ledger","audit_status_name":"已上架"}}"#)
            } else if req.url.contains("honor") {
                crate::http::Response { status: 401, text: r#"{"error":"invalid_client bad-secret"}"#.into(), headers: vec![] }
            } else {
                // vivo: unreachable
                crate::http::Response { status: 0, text: "connection refused".into(), headers: vec![] }
            }
        })
    }

    #[test]
    fn keeps_what_the_stores_accept() {
        let root = root("keep");
        let raw = MemoryVault::default();
        let t = transport();
        let (out, undo) = import(FILE, None, &root, &raw, &t, &[]);
        let live = |a: &str| out.checked.iter().find(|c| c.account == a).map(|c| c.live.clone());
        assert_eq!(live("oppo"), Some(Live::Verified));
        assert_eq!(live("honor"), Some(Live::Rejected));
        let honor = out.checked.iter().find(|c| c.account == "honor").unwrap();
        assert!(!honor.reason.contains("bad-secret"));
        let saved: Vec<String> = raw.0.lock().unwrap().keys().cloned().collect();
        assert!(saved.iter().any(|k| k.ends_with(".oppo.default")));
        assert!(!saved.iter().any(|k| k.contains(".honor.")));
        assert!(out.report.accounts.iter().all(|a| !a.ends_with("honor")));
        assert_eq!(out.report.verdict, "attention");
        assert_eq!(out.report.apps, ["Ledger"]);

        undo.apply(&raw).unwrap();
        assert!(raw.0.lock().unwrap().keys().all(|k| !k.contains(".oppo.")));
    }

    #[test]
    fn blank_template_saves_nothing() {
        let root = root("tpl");
        let raw = MemoryVault::default();
        let (out, undo) = import(&config::template(), None, &root, &raw, &transport(), &[]);
        assert_eq!(out.report.verdict, "blocked");
        assert!(undo.is_empty() && raw.0.lock().unwrap().is_empty());
    }

    #[test]
    fn check_saves_nothing() {
        let raw_before = MemoryVault::default();
        let out = check(FILE, None, &transport());
        assert!(out.report.dry_run);
        assert_eq!(out.checked.iter().find(|c| c.account == "honor").unwrap().live, Live::Rejected);
        assert!(raw_before.0.lock().unwrap().is_empty());
    }

    #[test]
    fn ids_split_back() {
        assert_eq!(split_id("client.acme.huawei.a2"), Some(("acme".into(), "huawei#a2".into())));
        assert_eq!(split_id("client.acme.oppo.default"), Some(("acme".into(), "oppo".into())));
        assert_eq!(split_id("backup.x"), None);
    }

    #[test]
    fn online_checks_isolate_packages_for_each_client() {
        let text = r#"{"apps":[{"name":"Local","android_package":"org.example.local","stores":["oppo"]}],
        "clients":[{"name":"Alpha","apps":[{"name":"A","android_package":"org.example.alpha","stores":["oppo"]}]},
        {"name":"Beta","apps":[{"name":"B","android_package":"org.example.beta","stores":["oppo"]}]}]}"#;
        assert_eq!(file_packages(text, false, Some("Alpha"))["oppo"], ["org.example.alpha"]);
        assert_eq!(file_packages(text, false, Some("beta"))["oppo"], ["org.example.beta"]);
        assert_eq!(file_packages(text, true, None)["oppo"], ["org.example.local"]);
        assert!(file_packages(text, false, None).is_empty());
    }
}
