//! Clients: a developer usually publishes apps for several companies.
//! Each client has its own folder (apps, status cache, backup
//! destinations, signing vault) and its own saved secrets, named
//! `client.<client>.<set>.<account>` for store accounts and
//! `client.<client>.<id>` for other secrets. A client can hold several
//! accounts at the same store; an app picks one per store.
//!
//! Data written before clients existed is moved into the "default"
//! client the first time AppRecch runs, after copying the old files to a
//! dated backup folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::creds::{self, Values, Vault};

pub const DEFAULT: &str = "default";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Client {
    pub id: String,
    /// Empty for the default client until renamed (shown translated).
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Clients {
    pub clients: Vec<Client>,
    pub current: String,
}

/// One store account of a client. The first account of each set has id
/// `default`; more can be added with their own label.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: String,
    /// Credential set, e.g. `huawei`.
    pub set: String,
    #[serde(default)]
    pub label: String,
}

pub fn root() -> PathBuf {
    if let Some(d) = std::env::var_os("APPRECCH_DATA_DIR") {
        return PathBuf::from(d);
    }
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("AppRecch")
}

fn index_path(root: &Path) -> PathBuf {
    root.join("clients.json")
}

pub fn dir_in(root: &Path, id: &str) -> PathBuf {
    root.join("clients").join(id)
}

static OVERRIDE: RwLock<Option<String>> = RwLock::new(None);

/// Use this client for the rest of the process (CLI `--client`), without
/// changing the saved current client.
pub fn set_override(id: Option<String>) {
    *OVERRIDE.write().unwrap() = id;
}

/// The client every path and secret lookup uses right now.
pub fn active() -> String {
    if let Some(id) = OVERRIDE.read().unwrap().clone() {
        return id;
    }
    load_or_migrate(&root(), &crate::creds::RawKeychain)
        .map(|c| c.current)
        .unwrap_or_else(|_| DEFAULT.into())
}

pub fn active_dir() -> PathBuf {
    dir_in(&root(), &active())
}

pub fn load(root: &Path) -> Option<Clients> {
    std::fs::read_to_string(index_path(root))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
}

fn save(root: &Path, c: &Clients) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let tmp = root.join("clients.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(c).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, index_path(root)).map_err(|e| e.to_string())
}

/// Files that belong to a client, relative to the data folder.
const CLIENT_FILES: [&str; 4] = ["apps.json", "status-cache.json", "backup-destinations.json", "signing"];

/// Loads clients.json, creating it (and moving older data into the
/// default client) the first time. Safe to call any number of times.
pub fn load_or_migrate(root: &Path, raw: &dyn Vault) -> Result<Clients, String> {
    if let Some(c) = load(root) {
        return Ok(c);
    }
    let dest = dir_in(root, DEFAULT);
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    let old: Vec<&str> = CLIENT_FILES.iter().copied().filter(|f| root.join(f).exists()).collect();
    if !old.is_empty() {
        let backup = root.join(format!("pre-clients-backup-{}", crate::cache::now()));
        for f in &old {
            copy_all(&root.join(f), &backup.join(f))?;
        }
        for f in &old {
            let to = dest.join(f);
            if !to.exists() {
                std::fs::rename(root.join(f), &to).map_err(|e| e.to_string())?;
            }
        }
    }
    // Keychain: copy each saved set and secret to its namespaced entry.
    // The old entries are left in place (read-only from now on).
    let vault = ClientVault::new(raw, DEFAULT);
    for s in creds::sets() {
        if let Ok(Some(v)) = raw.load(s.id) {
            if vault.load(s.id).ok().flatten().is_none() {
                vault.save(s.id, &v)?;
            }
        }
    }
    let mut other: Vec<String> = vec![];
    if let Ok(dests) = crate::cloud::list(&dest.join("backup-destinations.json")) {
        other.extend(dests.iter().map(|d| format!("backup.{}", d.id)));
    }
    other.extend(crate::signing::list(&dest.join("signing")).iter().map(|i| format!("signing.{}", i.id)));
    for id in other {
        if let Ok(Some(v)) = raw.load(&id) {
            vault.save(&id, &v)?;
        }
    }
    let c = Clients {
        clients: vec![Client {
            id: DEFAULT.into(),
            name: String::new(),
            note: String::new(),
            color: None,
        }],
        current: DEFAULT.into(),
    };
    save(root, &c)?;
    Ok(c)
}

fn copy_all(from: &Path, to: &Path) -> Result<(), String> {
    if from.is_dir() {
        std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(from).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            copy_all(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::copy(from, to).map(|_| ()).map_err(|e| e.to_string())
    }
}

pub fn list(root: &Path) -> Result<Clients, String> {
    load_or_migrate(root, &crate::creds::RawKeychain)
}

/// Finds a client by id or name (case-insensitive).
pub fn find(root: &Path, key: &str) -> Result<Client, String> {
    let c = list(root)?;
    let k = key.trim();
    c.clients
        .into_iter()
        .find(|x| x.id == k || (!x.name.is_empty() && x.name.eq_ignore_ascii_case(k)))
        .ok_or_else(|| format!("no client named {k}"))
}

fn new_id(name: &str, taken: &[Client]) -> String {
    let base: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(16)
        .collect::<String>()
        .to_lowercase();
    let mut h: u64 = 1469598103934665603;
    for b in format!("{name}{}", crate::cache::now()).bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    let mut id = if base.is_empty() {
        format!("c-{:08x}", h as u32)
    } else {
        base
    };
    while taken.iter().any(|c| c.id == id) || id == DEFAULT {
        id = format!("{id}-{:04x}", h as u16);
        h = h.rotate_left(7);
    }
    id
}

pub fn add(root: &Path, name: &str, note: &str) -> Result<Client, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("name is empty".into());
    }
    let mut c = list(root)?;
    if c.clients.iter().any(|x| x.name.eq_ignore_ascii_case(name)) {
        return Err(format!("a client named {name} already exists"));
    }
    let client = Client {
        id: new_id(name, &c.clients),
        name: name.into(),
        note: note.trim().into(),
        color: None,
    };
    std::fs::create_dir_all(dir_in(root, &client.id)).map_err(|e| e.to_string())?;
    c.clients.push(client.clone());
    save(root, &c)?;
    Ok(client)
}

pub fn update(root: &Path, id: &str, name: &str, note: &str) -> Result<Clients, String> {
    let mut c = list(root)?;
    if c.clients.iter().any(|x| x.id != id && !name.trim().is_empty() && x.name.eq_ignore_ascii_case(name.trim())) {
        return Err(format!("a client named {} already exists", name.trim()));
    }
    let x = c.clients.iter_mut().find(|x| x.id == id).ok_or("no such client")?;
    x.name = name.trim().into();
    x.note = note.trim().into();
    save(root, &c)?;
    Ok(c)
}

pub fn set_current(root: &Path, id: &str) -> Result<Clients, String> {
    let mut c = list(root)?;
    if !c.clients.iter().any(|x| x.id == id) {
        return Err("no such client".into());
    }
    c.current = id.into();
    save(root, &c)?;
    Ok(c)
}

/// Removes a client from the list. Its folder is moved to
/// `deleted-clients/` (not erased) and its saved secrets are deleted.
pub fn remove(root: &Path, raw: &dyn Vault, id: &str) -> Result<Clients, String> {
    let mut c = list(root)?;
    if c.clients.len() == 1 {
        return Err("the last client can't be deleted".into());
    }
    let Some(i) = c.clients.iter().position(|x| x.id == id) else {
        return Err("no such client".into());
    };
    let v = ClientVault::new(raw, id);
    for a in accounts(&dir_in(root, id)) {
        let _ = v.delete(&a.key());
    }
    for s in creds::sets() {
        let _ = v.delete(s.id);
    }
    let from = dir_in(root, id);
    if from.exists() {
        let to = root.join("deleted-clients").join(format!("{id}-{}", crate::cache::now()));
        std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
    }
    c.clients.remove(i);
    if c.current == id {
        c.current = c.clients[0].id.clone();
    }
    save(root, &c)?;
    Ok(c)
}

// ---- accounts ----

impl Account {
    /// The id the vault is asked for: `huawei`, or `huawei#<account>`.
    pub fn key(&self) -> String {
        if self.id == DEFAULT {
            self.set.clone()
        } else {
            format!("{}#{}", self.set, self.id)
        }
    }
}

fn accounts_path(dir: &Path) -> PathBuf {
    dir.join("accounts.json")
}

/// Extra accounts (beyond each set's default one) of the client in `dir`.
pub fn accounts(dir: &Path) -> Vec<Account> {
    std::fs::read_to_string(accounts_path(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Adds another account for a store's credential set; returns it.
pub fn add_account(dir: &Path, set: &str, label: &str) -> Result<Account, String> {
    if creds::set(set).is_none() {
        return Err(format!("unknown account type {set}"));
    }
    let mut list = accounts(dir);
    let n = (2..).find(|n| !list.iter().any(|a| a.set == set && a.id == format!("a{n}"))).unwrap();
    let a = Account {
        id: format!("a{n}"),
        set: set.into(),
        label: label.trim().into(),
    };
    list.push(a.clone());
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(accounts_path(dir), serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(a)
}

pub fn rename_account(dir: &Path, set: &str, id: &str, label: &str) -> Result<(), String> {
    let mut list = accounts(dir);
    let a = list.iter_mut().find(|a| a.set == set && a.id == id).ok_or("no such account")?;
    a.label = label.trim().into();
    std::fs::write(accounts_path(dir), serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

pub fn remove_account(dir: &Path, vault: &dyn Vault, set: &str, id: &str) -> Result<(), String> {
    let mut list = accounts(dir);
    let before = list.len();
    list.retain(|a| !(a.set == set && a.id == id));
    if list.len() == before {
        return Err("no such account".into());
    }
    vault.delete(&format!("{set}#{id}"))?;
    std::fs::write(accounts_path(dir), serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

// ---- secret id namespacing ----

/// Maps vault ids into one client's namespace:
/// `huawei` → `client.<c>.huawei.default`,
/// `huawei#a2` → `client.<c>.huawei.a2`,
/// anything else (`backup.<id>`, `signing.<id>`) → `client.<c>.<id>`.
/// Environment variables `APPRECCH_<CLIENT>_<SET>_<FIELD>` override the
/// default account of a set.
pub struct ClientVault<'a> {
    inner: &'a dyn Vault,
    client: String,
}

impl<'a> ClientVault<'a> {
    pub fn new(inner: &'a dyn Vault, client: &str) -> Self {
        ClientVault {
            inner,
            client: client.to_string(),
        }
    }
}

pub fn namespaced(client: &str, id: &str) -> String {
    let (set, acc) = id.split_once('#').unwrap_or((id, DEFAULT));
    if creds::set(set).is_some() {
        format!("client.{client}.{set}.{acc}")
    } else {
        format!("client.{client}.{id}")
    }
}

/// `APPRECCH_<CLIENT>_<SET>_<FIELD>` values for a client's default account.
pub fn client_env(client: &str, set_id: &str) -> Option<Values> {
    let prefix = format!("{}_{}", client.to_uppercase().replace('-', "_"), set_id.to_uppercase());
    creds::env_values_with(&prefix, set_id)
}

impl Vault for ClientVault<'_> {
    fn load(&self, id: &str) -> Result<Option<Values>, String> {
        if !id.contains('#') {
            if let Some(v) = client_env(&self.client, id) {
                return Ok(Some(v));
            }
        }
        self.inner.load(&namespaced(&self.client, id))
    }
    fn save(&self, id: &str, values: &Values) -> Result<(), String> {
        self.inner.save(&namespaced(&self.client, id), values)
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.inner.delete(&namespaced(&self.client, id))
    }
}

/// Reads a set through one specific account: `load("huawei")` gives the
/// `huawei#<account>` entry. Used when an app binds a store to an account.
pub struct AccountVault<'a> {
    pub inner: &'a dyn Vault,
    pub set: String,
    pub account: String,
}

impl Vault for AccountVault<'_> {
    fn load(&self, id: &str) -> Result<Option<Values>, String> {
        if id == self.set && self.account != DEFAULT {
            self.inner.load(&format!("{}#{}", self.set, self.account))
        } else {
            self.inner.load(id)
        }
    }
    fn save(&self, id: &str, values: &Values) -> Result<(), String> {
        self.inner.save(id, values)
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.inner.delete(id)
    }
}

/// Each store's account binding of an app, as set → account.
pub fn bindings(app: &crate::apps::App) -> BTreeMap<String, String> {
    app.accounts.clone()
}

/// Passes a vault through unchanged, boxed alongside [`AccountVault`].
pub struct ClientVaultRef<'a>(pub &'a dyn Vault);

impl Vault for ClientVaultRef<'_> {
    fn load(&self, id: &str) -> Result<Option<Values>, String> {
        self.0.load(id)
    }
    fn save(&self, id: &str, values: &Values) -> Result<(), String> {
        self.0.save(id, values)
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        self.0.delete(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("apprecch-clients-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn vals(k: &str, v: &str) -> Values {
        let mut m = Values::new();
        m.insert(k.into(), v.into());
        m
    }

    #[test]
    fn migrates_once_with_backup() {
        let root = tmp("mig");
        std::fs::write(root.join("apps.json"), r#"{"apps":[],"current":null}"#).unwrap();
        std::fs::write(root.join("status-cache.json"), "{}").unwrap();
        let raw = MemoryVault::default();
        raw.save("oppo", &vals("client_id", "c")).unwrap();
        let c = load_or_migrate(&root, &raw).unwrap();
        assert_eq!(c.current, DEFAULT);
        assert!(dir_in(&root, DEFAULT).join("apps.json").is_file());
        assert!(!root.join("apps.json").exists());
        let backups: Vec<_> = std::fs::read_dir(&root)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("pre-clients-backup-"))
            .collect();
        assert_eq!(backups.len(), 1);
        assert!(backups[0].path().join("apps.json").is_file());
        assert!(raw.load("client.default.oppo.default").unwrap().is_some());
        assert!(raw.load("oppo").unwrap().is_some(), "old entry kept");
        // Idempotent: a second run changes nothing.
        std::fs::write(root.join("apps.json"), "new").unwrap();
        load_or_migrate(&root, &raw).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("apps.json")).unwrap(), "new");
    }

    #[test]
    fn namespacing_and_accounts() {
        assert_eq!(namespaced("acme", "huawei"), "client.acme.huawei.default");
        assert_eq!(namespaced("acme", "huawei#a2"), "client.acme.huawei.a2");
        assert_eq!(namespaced("acme", "backup.d1"), "client.acme.backup.d1");
        let raw = MemoryVault::default();
        let a = ClientVault::new(&raw, "acme");
        let b = ClientVault::new(&raw, "beta");
        a.save("oppo", &vals("client_id", "A")).unwrap();
        assert!(b.load("oppo").unwrap().is_none(), "clients don't see each other's accounts");
        a.save("oppo#a2", &vals("client_id", "A2")).unwrap();
        let via = AccountVault { inner: &a, set: "oppo".into(), account: "a2".into() };
        assert_eq!(via.load("oppo").unwrap().unwrap()["client_id"], "A2");
        let def = AccountVault { inner: &a, set: "oppo".into(), account: DEFAULT.into() };
        assert_eq!(def.load("oppo").unwrap().unwrap()["client_id"], "A");
    }

    #[test]
    fn add_rename_switch_remove() {
        let root = tmp("crud");
        let raw = MemoryVault::default();
        load_or_migrate(&root, &raw).unwrap();
        let acme = add(&root, "Acme 科技", "").unwrap();
        assert!(add(&root, "acme 科技", "").is_err());
        assert_eq!(find(&root, "ACME 科技").unwrap().id, acme.id);
        set_current(&root, &acme.id).unwrap();
        let acc = add_account(&dir_in(&root, &acme.id), "huawei", "海外主体").unwrap();
        assert_eq!(acc.key(), "huawei#a2");
        assert_eq!(add_account(&dir_in(&root, &acme.id), "huawei", "x").unwrap().id, "a3");
        ClientVault::new(&raw, &acme.id).save("huawei", &vals("client_id", "x")).unwrap();
        let c = remove(&root, &raw, &acme.id).unwrap();
        assert_eq!(c.current, DEFAULT);
        assert!(raw.load(&format!("client.{}.huawei.default", acme.id)).unwrap().is_none());
        assert!(root.join("deleted-clients").is_dir());
        assert!(remove(&root, &raw, DEFAULT).is_err());
    }
}

