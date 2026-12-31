//! `apprecch.json`: one file that describes your apps and store accounts,
//! so you (or an AI assistant) can set everything up in one go. TOML with
//! the same shape is accepted too.
//!
//! Secret fields can be given three ways:
//!
//! ```json
//! "client_secret": { "env": "OPPO_CLIENT_SECRET" }   // read from an environment variable
//! "client_secret": { "file": "~/keys/oppo.txt" }      // read from a file (trimmed)
//! "client_secret": "plain value"                      // works, but the file now holds a secret
//! ```
//!
//! With `env` / `file` references an AI tool can write the whole file
//! without ever seeing a secret. On import, values are resolved locally and
//! saved to the local secrets file; nothing is uploaded and the file is not kept.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::apps::{self, App};
use crate::creds::{self, FieldKind, Values, Vault};
use crate::store;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Value {
    Plain(String),
    Env { env: String },
    File { file: String },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppEntry {
    pub name: String,
    #[serde(default)]
    pub android_package: String,
    #[serde(default)]
    pub harmony_bundle: String,
    #[serde(default)]
    pub ios_bundle_id: String,
    #[serde(default)]
    pub macos_bundle_id: String,
    #[serde(default)]
    pub privacy_url: String,
    #[serde(default)]
    pub stores: Vec<String>,
    /// The app's own id at stores that need one: `tencent`, `amazon`, `microsoft`.
    #[serde(default)]
    pub store_ids: BTreeMap<String, String>,
    /// Path to an icon image (PNG/JPEG). Stored as given; optional.
    #[serde(default)]
    pub icon: Option<String>,
}

/// Where the published JSON Schema lives, referenced from templates.
pub const SCHEMA_URL: &str =
    "https://raw.githubusercontent.com/happydigua/AppRecch/main/docs/apprecch.schema.json";

/// One client (a company the developer publishes for) and what it owns.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClientEntry {
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub apps: Vec<AppEntry>,
    #[serde(default)]
    pub accounts: BTreeMap<String, BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(rename = "$schema", default)]
    pub schema: Option<String>,
    /// Several clients, each with its own apps and accounts. Top-level
    /// `apps` and `accounts` go to the client currently chosen.
    #[serde(default)]
    pub clients: Vec<ClientEntry>,
    #[serde(default)]
    pub apps: Vec<AppEntry>,
    /// Credential set id (huawei, honor, xiaomi, oppo, vivo, …) → field → value.
    #[serde(default)]
    pub accounts: BTreeMap<String, BTreeMap<String, Value>>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
}

/// One finding. Never contains a secret value.
#[derive(Debug, Clone, Serialize)]
pub struct Issue {
    pub severity: Severity,
    /// Where: `apps[0].android_package`, `accounts.oppo.client_secret`, …
    pub at: String,
    pub message: String,
    /// Stable id for translations: `store_no_package`, `account_incomplete`,
    /// `plain_secrets`, or empty.
    #[serde(default)]
    pub code: String,
    /// What it's about: a store id or an account set id.
    #[serde(default)]
    pub subject: String,
    /// Field keys involved (never values).
    #[serde(default)]
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Report {
    /// Clients in the file (new ones are created on import).
    #[serde(default)]
    pub clients: Vec<String>,
    /// Apps that would be (or were) added or updated, by name.
    pub apps: Vec<String>,
    /// Credential sets that would be (or were) saved.
    pub accounts: Vec<String>,
    /// Secret fields written as plain text in the file.
    pub plain_secrets: Vec<String>,
    pub issues: Vec<Issue>,
    /// Accounts in the file with nothing filled in at all; skipped quietly.
    #[serde(default)]
    pub untouched: Vec<String>,
    /// The file is still the unedited template.
    #[serde(default)]
    pub template: bool,
    /// True when nothing was saved (check only, or errors).
    pub dry_run: bool,
    /// `blocked` (errors, or the blank template), `attention` (some of
    /// the file will be skipped) or `ready` (everything listed imports).
    #[serde(default)]
    pub verdict: String,
}

impl Report {
    /// Sets `verdict` from the findings.
    pub fn judge(&mut self) {
        self.verdict = if !self.ok() || self.template {
            "blocked"
        } else if self.issues.iter().any(|i| i.code == "store_no_package" || i.code == "account_incomplete")
            || !self.untouched.is_empty()
            || (self.apps.is_empty() && self.accounts.is_empty())
        {
            "attention"
        } else {
            "ready"
        }
        .into();
    }

    pub fn ok(&self) -> bool {
        !self.issues.iter().any(|i| i.severity == Severity::Error)
    }
    fn err(&mut self, at: impl Into<String>, msg: impl Into<String>) {
        self.issues.push(Issue {
            severity: Severity::Error,
            at: at.into(),
            message: msg.into(),
            code: String::new(),
            subject: String::new(),
            fields: vec![],
        });
    }
    fn warn_coded(&mut self, at: impl Into<String>, msg: impl Into<String>, code: &str, subject: &str, fields: Vec<String>) {
        self.issues.push(Issue {
            severity: Severity::Warning,
            at: at.into(),
            message: msg.into(),
            code: code.into(),
            subject: subject.into(),
            fields,
        });
    }
}

/// `~/x` and paths relative to the config file's folder.
fn expand(path: &str, base: Option<&Path>) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    let p = PathBuf::from(path);
    match base {
        Some(b) if p.is_relative() => b.join(p),
        _ => p,
    }
}

fn resolve(v: &Value, base: Option<&Path>) -> Result<String, String> {
    match v {
        Value::Plain(s) => Ok(s.clone()),
        Value::Env { env } => {
            std::env::var(env).map_err(|_| format!("environment variable {env} is not set"))
        }
        Value::File { file } => {
            let p = expand(file, base);
            std::fs::read_to_string(&p)
                .map(|s| s.trim().to_string())
                .map_err(|_| "referenced file unavailable".to_string())
        }
    }
}

/// JSON (the default) or TOML, detected from the first character.
pub fn parse(text: &str) -> Result<Config, String> {
    let t = text.trim_start_matches('\u{feff}').trim_start();
    if t.starts_with('{') {
        serde_json::from_str(t)
            .map_err(|e| format!("JSON: invalid configuration at line {}, column {}", e.line(), e.column()))
    } else {
        toml::from_str(t).map_err(|e| {
            let pos = e.span().map(|s| s.start).unwrap_or(0);
            let prefix = t.get(..pos).unwrap_or("");
            format!(
                "TOML: invalid configuration at line {}, column {}",
                prefix.matches('\n').count() + 1,
                prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1
            )
        })
    }
}

/// Check a config and, unless `dry_run`, save apps and accounts.
/// `base` is the folder relative paths are resolved against.
pub fn apply(
    text: &str,
    base: Option<&Path>,
    vault: &dyn Vault,
    apps_path: &Path,
    dry_run: bool,
) -> Report {
    let mut r = Report {
        dry_run: true,
        ..Default::default()
    };
    let cfg = match parse(text) {
        Ok(c) => c,
        Err(e) => {
            r.err("file", e);
            return r;
        }
    };
    let mut r = apply_one(&cfg.apps, &cfg.accounts, base, vault, apps_path, dry_run, r);
    r.judge();
    r
}

/// Checks (and unless `dry_run` saves) a file that may list several
/// clients. Top-level apps and accounts go to the active client; each
/// `clients[]` entry goes to the client of that name, created if needed.
pub fn apply_all(text: &str, base: Option<&Path>, root: &Path, raw: &dyn Vault, dry_run: bool) -> Report {
    let mut r = apply_all_inner(text, base, root, raw, dry_run);
    r.judge();
    r
}

fn apply_all_inner(text: &str, base: Option<&Path>, root: &Path, raw: &dyn Vault, dry_run: bool) -> Report {
    use crate::clients;
    let cfg = match parse(text) {
        Ok(c) => c,
        Err(e) => {
            let mut r = Report { dry_run: true, ..Default::default() };
            r.err("file", e);
            return r;
        }
    };
    let run = |apps: &[AppEntry], accounts: &BTreeMap<String, BTreeMap<String, Value>>, client: &str, dry: bool| {
        let v = clients::ClientVault::new(raw, client);
        let path = clients::dir_in(root, client).join("apps.json");
        apply_one(apps, accounts, base, &v, &path, dry, Report { dry_run: true, ..Default::default() })
    };
    let mut total = Report { dry_run: true, ..Default::default() };
    let merge = |total: &mut Report, r: Report, prefix: &str, label: &str| {
        let pre = |s: &str| if prefix.is_empty() { s.to_string() } else { format!("{prefix}.{s}") };
        let lab = |s: String| if label.is_empty() { s } else { format!("{label} / {s}") };
        total.apps.extend(r.apps.into_iter().map(lab));
        total.accounts.extend(r.accounts.into_iter().map(|s| if label.is_empty() { s } else { format!("{label} / {s}") }));
        total.plain_secrets.extend(r.plain_secrets.iter().map(|s| pre(s)));
        total.untouched.extend(r.untouched);
        total.template |= r.template;
        total.issues.extend(r.issues.into_iter().map(|mut i| {
            i.at = pre(&i.at);
            i
        }));
    };
    // Check everything first.
    let has_top = !cfg.apps.is_empty() || !cfg.accounts.is_empty();
    let active = if has_top { clients::active() } else { String::new() };
    if has_top {
        let r = run(&cfg.apps, &cfg.accounts, &active, true);
        merge(&mut total, r, "", "");
    }
    let existing = clients::load(root).map(|c| c.clients).unwrap_or_default();
    for (i, c) in cfg.clients.iter().enumerate() {
        if c.name.trim().is_empty() {
            total.err(format!("clients[{i}].name"), "missing");
            continue;
        }
        total.clients.push(c.name.trim().to_string());
        // A client not created yet has no data, so checking it against a
        // throwaway id is the same as checking it against the new one.
        let id = existing
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(c.name.trim()))
            .map(|x| x.id.clone())
            .unwrap_or_else(|| format!("__check_{i}"));
        let r = run(&c.apps, &c.accounts, &id, true);
        merge(&mut total, r, &format!("clients[{i}]"), c.name.trim());
    }
    let names: Vec<_> = cfg.clients.iter().map(|c| c.name.trim().to_lowercase()).collect();
    for (i, n) in names.iter().enumerate() {
        if names[..i].contains(n) {
            total.err(format!("clients[{i}].name"), "listed twice");
        }
    }
    if dry_run || !total.ok() {
        return total;
    }
    // Then save.
    let mut saved = Report { dry_run: false, clients: total.clients.clone(), ..Default::default() };
    if has_top {
        let r = run(&cfg.apps, &cfg.accounts, &active, false);
        merge(&mut saved, r, "", "");
    }
    for (i, c) in cfg.clients.iter().enumerate() {
        let id = match clients::find(root, c.name.trim()) {
            Ok(x) => x.id,
            Err(_) => match clients::add(root, c.name.trim(), &c.note) {
                Ok(x) => x.id,
                Err(e) => {
                    saved.err(format!("clients[{i}]"), e);
                    saved.dry_run = true;
                    return saved;
                }
            },
        };
        let r = run(&c.apps, &c.accounts, &id, false);
        merge(&mut saved, r, &format!("clients[{i}]"), c.name.trim());
    }
    saved.dry_run = !saved.ok();
    saved
}

#[allow(clippy::too_many_arguments)]
fn apply_one(
    cfg_apps: &[AppEntry],
    cfg_accounts: &BTreeMap<String, BTreeMap<String, Value>>,
    base: Option<&Path>,
    vault: &dyn Vault,
    apps_path: &Path,
    dry_run: bool,
    mut r: Report,
) -> Report {
    r.template = r.template
        || cfg_apps.iter().any(|a| a.name.trim() == "My App" || a.android_package.trim() == "com.example.app");
    if r.template {
        r.issues.push(Issue {
            severity: Severity::Error,
            at: "file".into(),
            message: "this is the blank template; fill it in (or have AI do it) before importing".into(),
            code: "template".into(),
            subject: String::new(),
            fields: vec![],
        });
    }
    // An ambiguous match must fail before any account or app is changed.
    let prior: crate::apps::Library = match std::fs::read(apps_path) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(v) => v,
            Err(_) => {
                r.err("apps", "Invalid application library");
                return r;
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
        Err(_) => {
            r.err("apps", "Application library unavailable");
            return r;
        }
    };
    let mut matched = std::collections::BTreeSet::new();
    let mut new_apps: Vec<App> = vec![];
    for (i, a) in cfg_apps.iter().enumerate() {
        let at = format!("apps[{i}]");
        for s in &a.stores {
            if store::find(s).is_none() {
                r.err(format!("{at}.stores"), format!("unknown store id \"{s}\""));
            }
        }
        let app = App {
            id: String::new(),
            name: a.name.clone(),
            icon: None,
            android_package: a.android_package.clone(),
            harmony_bundle: a.harmony_bundle.clone(),
            ios_bundle_id: a.ios_bundle_id.clone(),
            macos_bundle_id: a.macos_bundle_id.clone(),
            stores: a.stores.clone(),
            hidden_sections: Vec::new(),
            store_ids: a
                .store_ids
                .iter()
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .filter(|(_, v)| !v.is_empty())
                .collect(),
            signing: Default::default(),
            accounts: Default::default(),
            privacy_url: a.privacy_url.trim().to_string(),
            package_dir: String::new(),
            ..Default::default()
        };
        for field in apps::validate(&app) {
            if field != "stores" {
                r.err(format!("{at}.{field}"), "missing or invalid");
            }
        }
        for s in &a.stores {
            if store::find(s).is_some() && app.package_for(s).is_none() {
                r.warn_coded(
                    format!("{at}.stores"),
                    format!(
                        "\"{s}\" is selected but this app has no package name for its platform"
                    ),
                    "store_no_package",
                    s,
                    vec![a.name.trim().to_string()],
                );
            }
        }
        let matches = |o: &&App| {
            o.name == app.name.trim() || (!app.android_package.is_empty() && o.android_package == app.android_package.trim())
        };
        let candidates: Vec<_> = prior.apps.iter().filter(matches).collect();
        if candidates.len() > 1 || new_apps.iter().any(|a| matches(&a)) {
            r.err(&at, "Conflicting name or package in app library");
        } else if let Some(old) = candidates.first() {
            if !matched.insert(old.id.clone())
                || [
                    (&old.android_package, &app.android_package),
                    (&old.harmony_bundle, &app.harmony_bundle),
                    (&old.ios_bundle_id, &app.ios_bundle_id),
                    (&old.macos_bundle_id, &app.macos_bundle_id),
                ]
                .iter()
                .any(|(a, b)| !a.is_empty() && !b.is_empty() && a.trim() != b.trim())
            {
                r.err(&at, "App identity differs. Verify the existing app before importing");
            } else if old.stores != app.stores && !app.stores.is_empty() {
                r.warn_coded(
                    &at,
                    "Import changes the store list for an existing app",
                    "stores_changed",
                    &app.name,
                    vec![],
                );
            }
        }
        r.apps.push(a.name.trim().to_string());
        new_apps.push(app);
    }

    // Accounts
    let mut new_accounts: Vec<(String, Values)> = vec![];
    let mut new_drafts: Vec<(String, Values)> = vec![];
    for (set_id, fields) in cfg_accounts {
        let at = format!("accounts.{set_id}");
        let Some(set) = creds::set(set_id) else {
            let known: Vec<_> = creds::sets().iter().map(|s| s.id).collect();
            r.err(
                &at,
                format!("unknown account \"{set_id}\"; known: {}", known.join(", ")),
            );
            continue;
        };
        for key in fields.keys() {
            if !set.fields.iter().any(|f| f.key == key) {
                r.err(format!("{at}.{key}"), "unknown field");
            }
        }
        let mut values = Values::new();
        // Required fields left empty or unresolved: the account is skipped
        // (not an error) so the rest can be imported and the developer can
        // type the secret in AppRecch afterwards.
        let mut unfilled: Vec<String> = vec![];
        let mut unfilled_keys: Vec<String> = vec![];
        for f in &set.fields {
            let fat = format!("{at}.{}", f.key);
            let Some(v) = fields.get(f.key) else {
                if f.required {
                    unfilled.push(format!("{} (missing)", f.key));
                    unfilled_keys.push(f.key.to_string());
                }
                continue;
            };
            let blank = matches!(v, Value::Plain(x) if x.trim().is_empty());
            if matches!(f.kind, FieldKind::Secret) && matches!(v, Value::Plain(_)) && !blank {
                r.plain_secrets.push(fat.clone());
            }
            if blank {
                if f.required {
                    unfilled.push(format!("{} (empty)", f.key));
                    unfilled_keys.push(f.key.to_string());
                }
                continue;
            }
            match resolve(v, base) {
                Ok(val) => {
                    let val = if matches!(f.kind, FieldKind::File) {
                        if creds::is_inline_file_content(&val) {
                            val
                        } else {
                            let p = expand(&val, base);
                            if !p.is_file() {
                                unfilled.push(format!("{} (file not found)", f.key));
                                unfilled_keys.push(f.key.to_string());
                                continue;
                            }
                            p.display().to_string()
                        }
                    } else {
                        val
                    };
                    if val.trim().is_empty() {
                        if f.required {
                            unfilled.push(format!("{} (empty)", f.key));
                    unfilled_keys.push(f.key.to_string());
                        }
                        continue;
                    }
                    values.insert(f.key.to_string(), val.trim().to_string());
                }
                Err(e) => {
                    unfilled.push(format!("{} ({e})", f.key));
                    unfilled_keys.push(f.key.to_string());
                }
            }
        }
        if !unfilled.is_empty() && values.is_empty() {
            // Nothing filled in: an account the developer doesn't use.
            r.untouched.push(set_id.clone());
            continue;
        }
        if !unfilled.is_empty() {
            r.warn_coded(
                &at,
                format!(
                    "not imported: {}. Fill it in on AppRecch's Store accounts page, or fix the file",
                    unfilled.join(", ")
                ),
                "account_incomplete",
                set_id,
                unfilled_keys,
            );
            // Keep the parts that aren't secret, so only the secret is
            // left to type on the Store accounts page.
            let public: Values = values
                .iter()
                .filter(|(k, v)| set.fields.iter().any(|f| f.key == k.as_str() && !matches!(f.kind, FieldKind::Secret) && !(matches!(f.kind, FieldKind::File) && creds::is_inline_file_content(v))))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if !public.is_empty() {
                new_drafts.push((set_id.clone(), public));
            }
            continue;
        }
        r.accounts.push(set_id.clone());
        new_accounts.push((set_id.clone(), values));
    }

    if !r.plain_secrets.is_empty() {
        r.warn_coded(
            "accounts",
            "secrets are written as plain text in this file; use {\"env\": \"…\"} or {\"file\": \"…\"}, and delete the file after importing",
            "plain_secrets",
            "",
            vec![],
        );
    }
    if dry_run || !r.ok() {
        return r;
    }

    let existing = match apps::load(apps_path) {
        Ok(lib) => lib,
        Err(e) => {
            r.err("apps", e);
            return r;
        }
    };
    // Save: drafts and accounts first, then apps.
    if let Some(dir) = apps_path.parent() {
        for (set_id, values) in &new_drafts {
            if let Err(e) = crate::drafts::put(dir, set_id, values) {
                r.err(format!("accounts.{set_id}"), e);
                return r;
            }
        }
    }
    for (set_id, values) in &new_accounts {
        if let Err(e) = vault.save(set_id, values) {
            r.err(format!("accounts.{set_id}"), format!("secrets file: {e}"));
            return r;
        }
    }
    for mut app in new_apps {
        // Same name or same Android package → update that app.
        if let Some(old) = existing.apps.iter().find(|o| {
            o.name == app.name.trim()
                || (!app.android_package.is_empty()
                    && o.android_package == app.android_package.trim())
        }) {
            app.id = old.id.clone();
            app.package_dir = old.package_dir.clone();
            app.icp_number = old.icp_number.clone();
            app.icp_entity = old.icp_entity.clone();
            app.copyright_number = old.copyright_number.clone();
            app.last_release_notes = old.last_release_notes.clone();
            if app.privacy_url.is_empty() {
                app.privacy_url = old.privacy_url.clone();
            }
            if app.android_package.is_empty() {
                app.android_package = old.android_package.clone();
            }
            if app.harmony_bundle.is_empty() {
                app.harmony_bundle = old.harmony_bundle.clone();
            }
            if app.macos_bundle_id.is_empty() {app.macos_bundle_id=old.macos_bundle_id.clone();}
            if app.ios_bundle_id.is_empty() {
                app.ios_bundle_id = old.ios_bundle_id.clone();
            }
            if app.stores.is_empty() {
                app.stores = old.stores.clone();
            }
            app.hidden_sections = old.hidden_sections.clone();
            app.icon = old.icon.clone();
            app.signing = old.signing.clone();
            app.accounts = old.accounts.clone();
            // Keep store ids entered in the app unless the file sets them.
            for (k, v) in &old.store_ids {
                app.store_ids.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        if let Err(e) = apps::upsert(apps_path, app) {
            r.err("apps", e);
            return r;
        }
    }
    r.dry_run = false;
    r
}

fn secret_ref(set_id: &str, key: &str) -> serde_json::Value {
    json!({"env": format!("APPRECCH_{}_{}", set_id.to_uppercase(), key.to_uppercase())})
}

/// A template listing every store id and account field, as JSON with a
/// `$schema` reference (field help lives in the schema).
pub fn template() -> String {
    let stores: Vec<&str> = store::all()
        .into_iter()
        .filter(|s| s.available)
        .map(|s| s.id)
        .collect();
    let mut accounts = serde_json::Map::new();
    for set in creds::sets() {
        let mut fields = serde_json::Map::new();
        for f in &set.fields {
            let v = match f.kind {
                FieldKind::Secret => secret_ref(set.id, f.key),
                FieldKind::File => json!("~/path/to/file"),
                FieldKind::Text => json!(""),
            };
            fields.insert(f.key.to_string(), v);
        }
        accounts.insert(set.id.to_string(), serde_json::Value::Object(fields));
    }
    let v = json!({
        "$schema": SCHEMA_URL,
        "apps": [{
            "name": "My App",
            "android_package": "com.example.app",
            "harmony_bundle": "",
            "ios_bundle_id": "",
            "macos_bundle_id": "",
            "stores": stores,
            "store_ids": {"tencent": "", "amazon": "", "microsoft": ""},
        }],
        "accounts": accounts,
    });
    let mut out = serde_json::to_string_pretty(&v).expect("serializable");
    out.push('\n');
    out
}

/// JSON Schema for `apprecch.json`, generated from the store and account
/// lists so editors and AI tools can validate and autocomplete the file.
pub fn schema() -> String {
    let value_schema = |desc: String| {
        json!({
            "description": desc,
            "oneOf": [
                {"type": "string", "description": "The value itself. For secrets this puts the secret in the file: delete the file after importing."},
                {"type": "object", "properties": {"env": {"type": "string", "description": "Read from this environment variable when importing."}}, "required": ["env"], "additionalProperties": false},
                {"type": "object", "properties": {"file": {"type": "string", "description": "Read from this file when importing (trimmed). ~/ and paths relative to the config file work."}}, "required": ["file"], "additionalProperties": false}
            ]
        })
    };
    let mut accounts = serde_json::Map::new();
    for set in creds::sets() {
        let mut props = serde_json::Map::new();
        let mut required = vec![];
        for f in &set.fields {
            let kind = match f.kind {
                FieldKind::Secret => " Secret: prefer {\"env\": …} or {\"file\": …}.",
                FieldKind::File => " Path to a local file.",
                FieldKind::Text => "",
            };
            props.insert(
                f.key.to_string(),
                value_schema(format!("{} / {}.{kind}", f.label_en, f.label_zh)),
            );
            if f.required {
                required.push(f.key);
            }
        }
        accounts.insert(
            set.id.to_string(),
            json!({
                "type": "object",
                "title": set.name_en,
                "description": format!("{} — {} / {}", set.name_zh, set.help_en, set.help_zh),
                "properties": props,
                "required": required,
                "additionalProperties": false
            }),
        );
    }
    let all: Vec<&str> = store::all().into_iter().map(|s| s.id).collect();
    let store_desc: Vec<String> = store::all()
        .into_iter()
        .map(|s| {
            format!(
                "{} = {}{}",
                s.id,
                s.name_en,
                if s.available { "" } else { " (no public API)" }
            )
        })
        .collect();
    let apps_schema = json!({
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "minLength": 1, "description": "App name"},
                        "android_package": {"type": "string", "description": "Android package name: Huawei Android, Honor, Xiaomi, OPPO, vivo, Google Play and other Android stores"},
                        "harmony_bundle": {"type": "string", "description": "HarmonyOS bundle name: Huawei HarmonyOS"},
                        "ios_bundle_id": {"type": "string", "description": "iOS bundle ID"},
                        "macos_bundle_id": {"type": "string", "description": "Mac App Store bundle ID. Defaults to ios_bundle_id when omitted."},
                        "stores": {"type": "array", "items": {"enum": all}, "uniqueItems": true, "description": format!("Stores this app ships to. {}", store_desc.join("; "))},
                        "store_ids": {
                            "type": "object",
                            "description": "The app's own id at stores that can't find it by package name alone. Leave empty for stores you don't use.",
                            "properties": {
                                "tencent": {"type": "string", "description": "Tencent MyApp (应用宝) app ID, from the app's home page in the MyApp console"},
                                "amazon": {"type": "string", "description": "Amazon App ID (amzn1.devportal.mobileapp…), from My Apps → Additional information"},
                                "microsoft": {"type": "string", "description": "Microsoft Store ID, e.g. 9NBLGGH4R315, from Partner Center → App identity. Microsoft Store finds the app by this id"}
                            },
                            "additionalProperties": false
                        },
                        "icon": {"type": "string", "description": "Optional path to an icon image"}
                    },
                    "required": ["name"],
                    "additionalProperties": false
                }
            });
    let accounts_schema = json!({
                "type": "object",
                "description": "Store accounts, one object per account. Only include the ones you use.",
                "properties": accounts,
                "additionalProperties": false
            });
    let v = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": SCHEMA_URL,
        "title": "AppRecch config",
        "description": "Your apps and store accounts. Import with `apprecch config import apprecch.json` or Stores & credentials → Import config file. Everything is saved only on this computer; accounts go to the local secrets file.",
        "type": "object",
        "properties": {
            "$schema": {"type": "string"},
            "clients": {
                "type": "array",
                "description": "For developers who publish for several companies: one entry per client, each with its own apps and store accounts. Top-level apps and accounts go to the client chosen in AppRecch.",
                "items": {
                    "type": "object",
                    "properties": {
                        "name": {"type": "string", "minLength": 1, "description": "Client (company) name; created on import if new"},
                        "note": {"type": "string"},
                        "apps": apps_schema,
                        "accounts": accounts_schema
                    },
                    "required": ["name"],
                    "additionalProperties": false
                }
            },
            "apps": apps_schema,
            "accounts": accounts_schema
        },
        "additionalProperties": false
    });
    let mut out = serde_json::to_string_pretty(&v).expect("serializable");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;

    fn dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "apprecch-cfg-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn template_parses_and_lists_every_account() {
        let t = template();
        let cfg = parse(&t).unwrap();
        for s in creds::sets() {
            assert!(cfg.accounts.contains_key(s.id), "{}", s.id);
        }
        assert_eq!(cfg.apps.len(), 1);
    }

    #[test]
    fn store_ids_import_and_survive_reimport() {
        let d = dir();
        let vault = MemoryVault::default();
        let apps_path = d.join("apps.json");
        let first = r#"{"apps": [{"name": "Ledger", "android_package": "com.example.ledger",
            "stores": ["tencent", "microsoft"],
            "store_ids": {"tencent": " 1101234567 ", "microsoft": "9NBLGGH4R315", "amazon": ""}}]}"#;
        let r = apply(first, Some(&d), &vault, &apps_path, false);
        assert!(r.ok(), "{:?}", r.issues);
        let app = apps::load(&apps_path).unwrap().apps.remove(0);
        assert_eq!(app.store_app_id("tencent"), Some("1101234567"));
        assert_eq!(app.store_app_id("amazon"), None);
        assert_eq!(app.package_for("microsoft"), Some("9NBLGGH4R315"));

        let changed = crate::apps::App {
            privacy_url: "https://example.invalid/privacy".into(),
            icp_number: "demo-icp".into(),
            package_dir: "dist".into(),
            last_release_notes: "demo notes".into(),
            ..app
        };
        apps::upsert(&apps_path, changed).unwrap();
        // A later file without store_ids keeps the ones already saved.
        let second = r#"{"apps": [{"name": "Ledger", "android_package": "com.example.ledger", "stores": ["tencent"]}]}"#;
        let r = apply(second, Some(&d), &vault, &apps_path, false);
        assert!(r.ok(), "{:?}", r.issues);
        let lib = apps::load(&apps_path).unwrap();
        assert_eq!(lib.apps.len(), 1);
        assert_eq!(lib.apps[0].store_app_id("tencent"), Some("1101234567"));
        assert_eq!(lib.apps[0].privacy_url, "https://example.invalid/privacy");
        assert_eq!(lib.apps[0].icp_number, "demo-icp");
        assert_eq!(lib.apps[0].package_dir, "dist");
        assert_eq!(lib.apps[0].last_release_notes, "demo notes");

        let bad = r#"{"apps": [{"name": "X", "store_ids": {"nope": "1"}}]}"#;
        let r = apply(bad, Some(&d), &vault, &apps_path, true);
        assert!(!r.ok());
    }

    #[test]
    fn import_with_env_and_file_refs() {
        let d = dir();
        std::fs::write(d.join("secret.txt"), "  oppo-secret-value \n").unwrap();
        std::fs::write(d.join("mi.cer"), "CERT").unwrap();
        std::env::set_var("APPRECCH_TEST_VIVO_SECRET", "vivo-secret-value");
        let text = r#"
[[apps]]
name = "轻记账"
android_package = "com.example.penny"
stores = ["oppo", "vivo", "huawei_harmony"]

[accounts.oppo]
client_id = "cid"
client_secret = { file = "secret.txt" }

[accounts.vivo]
access_key = "ak"
access_secret = { env = "APPRECCH_TEST_VIVO_SECRET" }

[accounts.xiaomi]
email = "dev@example.com"
private_key = "plain-private"
cert_file = "mi.cer"
"#;
        let vault = MemoryVault::default();
        let apps_path = d.join("apps.json");

        let check = apply(text, Some(&d), &vault, &apps_path, true);
        assert!(check.ok(), "{:?}", check.issues);
        assert!(check.dry_run);
        assert!(vault.load("oppo").unwrap().is_none());
        assert_eq!(check.plain_secrets, vec!["accounts.xiaomi.private_key"]);
        // HarmonyOS selected without a bundle name → warning, not error
        assert!(check
            .issues
            .iter()
            .any(|i| i.severity == Severity::Warning && i.message.contains("huawei_harmony")));
        let json = serde_json::to_string(&check).unwrap();
        assert!(
            !json.contains("oppo-secret-value")
                && !json.contains("vivo-secret-value")
                && !json.contains("plain-private")
        );

        let done = apply(text, Some(&d), &vault, &apps_path, false);
        assert!(!done.dry_run);
        assert_eq!(
            vault.load("oppo").unwrap().unwrap()["client_secret"],
            "oppo-secret-value"
        );
        assert_eq!(
            vault.load("vivo").unwrap().unwrap()["access_secret"],
            "vivo-secret-value"
        );
        let mi = vault.load("xiaomi").unwrap().unwrap();
        assert!(mi["cert_file"].ends_with("mi.cer"));
        assert_eq!(apps::load(&apps_path).unwrap().apps.len(), 1);

        // Importing again updates the same app instead of adding another.
        apply(text, Some(&d), &vault, &apps_path, false);
        assert_eq!(apps::load(&apps_path).unwrap().apps.len(), 1);
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn errors_are_reported_and_nothing_saved() {
        let d = dir().join("errs");
        let text = r#"
[[apps]]
name = ""
stores = ["nope"]

[accounts.oppo]
client_id = "cid"
client_secret = { env = "APPRECCH_TEST_DEFINITELY_UNSET" }
color = "blue"

[accounts.unknown_store]
x = "y"
"#;
        let vault = MemoryVault::default();
        let r = apply(text, None, &vault, &d.join("apps.json"), false);
        assert!(!r.ok());
        assert!(r.dry_run);
        let ats: Vec<&str> = r.issues.iter().map(|i| i.at.as_str()).collect();
        for want in [
            "apps[0].stores",
            "apps[0].name",
            "accounts.oppo.color",
            "accounts.oppo",
            "accounts.unknown_store",
        ] {
            assert!(ats.contains(&want), "{want} not in {ats:?}");
        }
        // An unset secret skips that account with a warning, not an error.
        let skip = r.issues.iter().find(|i| i.at == "accounts.oppo").unwrap();
        assert!(skip.message.contains("client_secret"));
        assert!(!r.accounts.contains(&"oppo".to_string()));
        assert!(vault.load("oppo").unwrap().is_none());
    }

    #[test]
    fn committed_schema_is_current() {
        let committed = include_str!("../../../docs/apprecch.schema.json");
        assert_eq!(
            committed,
            schema(),
            "docs/apprecch.schema.json is stale: run `apprecch config schema -o docs/apprecch.schema.json`"
        );
    }

    #[test]
    fn json_with_refs() {
        let text = r#"{
  "$schema": "x",
  "apps": [{"name": "A", "android_package": "com.a.b", "stores": ["oppo"]}],
  "accounts": {"oppo": {"client_id": "cid", "client_secret": {"env": "APPRECCH_TEST_JSON_SECRET"}}}
}"#;
        std::env::set_var("APPRECCH_TEST_JSON_SECRET", "json-secret");
        let vault = MemoryVault::default();
        let d = dir().join("json");
        let r = apply(text, None, &vault, &d.join("apps.json"), false);
        assert!(r.ok(), "{:?}", r.issues);
        assert_eq!(
            vault.load("oppo").unwrap().unwrap()["client_secret"],
            "json-secret"
        );
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn bad_toml() {
        let r = apply(
            "[[apps]\nname=",
            None,
            &MemoryVault::default(),
            Path::new("/nonexistent/apps.json"),
            true,
        );
        assert!(!r.ok());
    }

    #[test]
    fn clients_in_one_file() {
        let root = dir().join("multi");
        let _ = std::fs::remove_dir_all(&root);
        let raw = MemoryVault::default();
        crate::clients::load_or_migrate(&root, &raw).unwrap();
        let text = r#"{
          "clients": [
            {"name": "Acme", "apps": [{"name": "A", "android_package": "com.acme.a", "stores": ["oppo"]}],
             "accounts": {"oppo": {"client_id": "id-a", "client_secret": "s-a"}}},
            {"name": "Beta", "apps": [{"name": "B", "android_package": "com.beta.b", "stores": ["oppo"]}],
             "accounts": {"oppo": {"client_id": "id-b", "client_secret": ""}}}
          ]
        }"#;
        let check = apply_all(text, None, &root, &raw, true);
        assert!(check.ok(), "{:?}", check.issues);
        assert_eq!(check.clients, vec!["Acme", "Beta"]);
        assert!(check.issues.iter().any(|i| i.at == "clients[1].accounts.oppo"));
        assert!(crate::clients::find(&root, "Acme").is_err(), "dry run creates nothing");
        let r = apply_all(text, None, &root, &raw, false);
        assert!(!r.dry_run, "{:?}", r.issues);
        let acme = crate::clients::find(&root, "Acme").unwrap();
        let beta = crate::clients::find(&root, "Beta").unwrap();
        let apps_a = apps::load(&crate::clients::dir_in(&root, &acme.id).join("apps.json")).unwrap();
        assert_eq!(apps_a.apps[0].name, "A");
        let apps_b = apps::load(&crate::clients::dir_in(&root, &beta.id).join("apps.json")).unwrap();
        assert_eq!(apps_b.apps[0].name, "B");
        let va = crate::clients::ClientVault::new(&raw, &acme.id);
        assert_eq!(va.load("oppo").unwrap().unwrap()["client_id"], "id-a");
        let vb = crate::clients::ClientVault::new(&raw, &beta.id);
        assert!(vb.load("oppo").unwrap().is_none(), "empty secret: skipped");
        // Importing again reuses the clients.
        apply_all(text, None, &root, &raw, false);
        assert_eq!(crate::clients::list(&root).unwrap().clients.len(), 3);
    }

    #[test]
    fn blank_template_is_recognised_and_untouched_accounts_are_quiet() {
        let r = apply(&template(), None, &MemoryVault::default(), &dir().join("tpl-apps.json"), true);
        assert!(r.template);
        assert!(r.untouched.contains(&"oppo".to_string()));
        assert!(!r.issues.iter().any(|i| i.code == "account_incomplete"));
        let partial = r#"{"accounts":{"oppo":{"client_id":"1","client_secret":""}}}"#;
        let r = apply(partial, None, &MemoryVault::default(), &dir().join("p-apps.json"), true);
        let i = r.issues.iter().find(|i| i.code == "account_incomplete").unwrap();
        assert_eq!((i.subject.as_str(), i.fields.clone()), ("oppo", vec!["client_secret".to_string()]));
        assert!(!r.template);
    }

    #[test]
    fn conflicting_app_names_block_changes_before_writing() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("apps.json");
        let v = MemoryVault::default();
        let original = r#"{"apps":[{"name":"A","android_package":"org.example.a","stores":["oppo"]}]}"#;
        assert!(apply(original, None, &v, &path, false).ok());
        let before = std::fs::read(&path).unwrap();
        for dry in [true, false] {
            let conflict = original.replace("org.example.a", "org.example.b");
            assert!(!apply(&conflict, None, &v, &path, dry).ok());
        }
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
}
