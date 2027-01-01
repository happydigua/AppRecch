//! Clients: a developer usually publishes apps for several companies.
//! Each client has its own folder (apps, status cache, backup
//! destinations, signing vault) and its own saved secrets, named
//! `client.<client>.<set>.<account>` for store accounts and
//! `client.<client>.<id>` for other secrets. A client can hold several
//! accounts at the same store; an app picks one per store.
//!
//! Data written before clients existed is moved into the "default"
//! client on first use without creating a second plaintext copy.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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

thread_local! {
    static OVERRIDE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Pin a single operation, including its worker threads, to one client.
pub fn set_override(id: Option<String>) {
    OVERRIDE.set(id);
}

pub struct Scope(Option<String>, std::marker::PhantomData<std::rc::Rc<()>>);
impl Drop for Scope {
    fn drop(&mut self) {
        set_override(self.0.take());
    }
}
pub fn enter(id: String) -> Scope {
    Scope(OVERRIDE.replace(Some(id)), std::marker::PhantomData)
}
pub fn active() -> String {
    OVERRIDE
        .with_borrow(|x| x.clone())
        .unwrap_or_else(|| list(&root()).map(|c| c.current).unwrap_or_else(|_| "_unavailable".into()))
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
    crate::private::directory(root)?;
    crate::private::write(&index_path(root), &serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?)
}

const CLIENT_FILES: &[&str] = &[
    "apps.json",
    "status-cache.json",
    "backup-destinations.json",
    "signing",
    "releases.json",
    "metadata",
    // Left by the removed mini program feature; still moved with the client.
    "miniprograms.json",
];
const LEGACY_KEYS: &[&str] = &["signing.", "backup.", "review.", "push.", "mp:"];

/// Move legacy files without duplicating plaintext. A failed move is resumable.
pub fn load_or_migrate(root: &Path, raw: &dyn Vault) -> Result<Clients, String> {
    if let Some(c) = load(root) {
        if c.clients
            .iter()
            .any(|x| x.id.is_empty() || !x.id.bytes().all(|ch| ch.is_ascii_alphanumeric() || ch == b'-' || ch == b'_'))
            || !c.clients.iter().any(|x| x.id == c.current)
        {
            return Err("Invalid client index".into());
        }
        return Ok(c);
    }
    let _lock = crate::private::lock(&root.join(".clients-migration.lock"), true)?;
    if let Some(c) = load(root) {
        return Ok(c);
    }
    if index_path(root).exists() {
        return Err("Invalid client list. Repair the file before continuing".into());
    }
    let dest = dir_in(root, DEFAULT);
    crate::private::protect(&dest)?;
    for name in CLIENT_FILES {
        let src = root.join(name);
        if !src.exists() {
            continue;
        }
        let dst = dest.join(name);
        if src.is_symlink() || dst.exists() {
            return Err(format!("Cannot safely migrate {name}. Check both copies"));
        }
        std::fs::rename(src, dst).map_err(|e| e.to_string())?;
    }
    let vault = ClientVault::new(raw, DEFAULT);
    let mut keys: Vec<String> = creds::sets().iter().map(|s| s.id.to_string()).collect();
    for prefix in LEGACY_KEYS {
        keys.extend(raw.entries(prefix)?);
    }
    for key in keys {
        if let Some(values) = raw.stored(&key)? {
            if let Some(saved) = vault.stored(&key)? {
                if saved != values {
                    return Err("Conflicting legacy credentials. Select a backup before migration".into());
                }
            } else {
                vault.save(&key, &values)?;
            }
            if vault.stored(&key)?.as_ref() != Some(&values) {
                return Err("Cannot verify credential migration".into());
            }
            raw.delete(&key)?;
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

pub fn list(root: &Path) -> Result<Clients, String> {
    load_or_migrate(root, &crate::creds::FileVault(root.join("secrets.json")))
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
    let mut id = format!("{}-{}", if base.is_empty() { "c" } else { &base }, crate::private::id());
    while taken.iter().any(|c| c.id == id) {
        id = crate::private::id();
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
    crate::private::protect(&dir_in(root, &client.id))?;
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

/// Permanently remove the selected client and all its private files.
pub fn remove(root: &Path, raw: &dyn Vault, id: &str) -> Result<Clients, String> {
    let mut c = list(root)?;
    if c.clients.len() == 1 {
        return Err("the last client can't be deleted".into());
    }
    let Some(i) = c.clients.iter().position(|x| x.id == id) else {
        return Err("no such client".into());
    };
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
        return Err("invalid client id".into());
    }
    raw.purge(&format!("client.{id}."))?;
    if id == DEFAULT {
        for s in creds::sets() {
            raw.delete(s.id)?;
        }
        for prefix in LEGACY_KEYS {
            raw.purge(prefix)?;
        }
    }
    let from = dir_in(root, id);
    if from.exists() {
        std::fs::remove_dir_all(from).map_err(|e| e.to_string())?;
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
    let _lock = crate::private::lock(&dir.join(".account-create.lock"), true)?;
    add_account_locked(dir, set, label)
}

/// The caller holds the account lock across any related changes.
pub(crate) fn add_account_locked(dir: &Path, set: &str, label: &str) -> Result<Account, String> {
    if creds::set(set).is_none() {
        return Err(format!("unknown account type {set}"));
    }
    let counter = dir.join(format!(".next-{set}"));
    let mut list = accounts(dir);
    let n = std::fs::read_to_string(&counter)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(2)
        .max(
            list.iter()
                .filter(|a| a.set == set)
                .filter_map(|a| a.id.strip_prefix('a')?.parse::<u64>().ok())
                .max()
                .unwrap_or(1)
                + 1,
        );
    crate::private::write(&counter, (n + 1).to_string().as_bytes())?;
    let a = Account {
        id: format!("a{n}"),
        set: set.into(),
        label: label.trim().into(),
    };
    list.push(a.clone());
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    crate::private::write(
        &accounts_path(dir),
        &serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(a)
}

pub fn rename_account(dir: &Path, set: &str, id: &str, label: &str) -> Result<(), String> {
    let _lock = crate::private::lock(&dir.join(".account-create.lock"), true)?;
    let mut list = accounts(dir);
    let a = list.iter_mut().find(|a| a.set == set && a.id == id).ok_or("no such account")?;
    a.label = label.trim().into();
    crate::private::write(
        &accounts_path(dir),
        &serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn remove_account(dir: &Path, vault: &dyn Vault, set: &str, id: &str) -> Result<(), String> {
    let _lock = crate::private::lock(&dir.join(".account-create.lock"), true)?;
    let mut list = accounts(dir);
    let before = list.len();
    list.retain(|a| !(a.set == set && a.id == id));
    if list.len() == before {
        return Err("no such account".into());
    }
    let path = dir.join("apps.json");
    let apps = crate::apps::load(&path)?;
    if apps.apps.iter().any(|a| a.accounts.get(set).is_some_and(|k| k == id)) {
        return Err("Reassign the apps bound to this account before deleting it.".into());
    }
    vault.delete(&format!("{set}#{id}"))?;
    crate::private::write(
        &accounts_path(dir),
        &serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?,
    )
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
    fn save_many(&self, pending: &BTreeMap<String, Values>) -> Result<(), String> {
        self.inner.save_many(
            &pending
                .iter()
                .map(|(k, v)| (namespaced(&self.client, k), v.clone()))
                .collect(),
        )
    }
    fn entries(&self, prefix: &str) -> Result<Vec<String>, String> {
        let namespace = format!("client.{}.", self.client);
        Ok(self
            .inner
            .entries(&format!("{namespace}{prefix}"))?
            .into_iter()
            .filter_map(|k| k.strip_prefix(&namespace).map(str::to_owned))
            .collect())
    }
    fn stored(&self, id: &str) -> Result<Option<Values>, String> {
        self.inner.stored(&namespaced(&self.client, id))
    }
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

pub fn app_vault<'a>(app: &crate::apps::App, store: &str, inner: &'a dyn Vault) -> Box<dyn Vault + 'a> {
    match creds::set_for_store(store).and_then(|set| Some((set, app.accounts.get(set)?))) {
        Some((set, account)) => Box::new(AccountVault {
            inner,
            set: set.into(),
            account: account.clone(),
        }),
        None => Box::new(ClientVaultRef(inner)),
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
        assert!(backups.is_empty());
        assert!(raw.load("client.default.oppo.default").unwrap().is_some());
        assert!(raw.load("oppo").unwrap().is_none());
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
        ClientVault::new(&raw, &acme.id)
            .save("huawei", &vals("client_id", "x"))
            .unwrap();
        for key in ["backup.b", "signing.s", "push.a.oppo", "review.a", "mp:demo", "huawei#a2"] {
            ClientVault::new(&raw, &acme.id).save(key, &vals("field", "fixture")).unwrap();
        }
        let c = remove(&root, &raw, &acme.id).unwrap();
        assert!(raw.entries(&format!("client.{}.", acme.id)).unwrap().is_empty());
        assert_eq!(c.current, DEFAULT);
        assert!(raw.load(&format!("client.{}.huawei.default", acme.id)).unwrap().is_none());
        assert!(!dir_in(&root, &acme.id).exists());
        assert!(remove(&root, &raw, DEFAULT).is_err());
        let again = add(&root, "Acme 科技", "").unwrap();
        assert_ne!(acme.id, again.id);
    }
}

