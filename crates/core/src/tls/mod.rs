//! Per-client public certificate inventory. No key material, provider accounts,
//! file paths or URL paths belong in the inventory or its exports.
mod probe;
mod reminders;
use crate::{clients, network, private, protection};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    net::IpAddr,
    path::{Path, PathBuf},
};
use time::OffsetDateTime;

const CAP: usize = 500;
const IO: &str = "tls.storage";
const BAD: &str = "tls.invalid";
const STALE: &str = "tls.stale";
const DAY: i64 = 86400;
fn now() -> i64 {
    OffsetDateTime::now_utc().unix_timestamp()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Certificate {
    pub names: Vec<String>,
    pub issuer: String,
    pub start: i64,
    pub end: i64,
    pub fingerprint: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    pub cert: Certificate,
    pub at: i64,
    pub name_ok: bool,
    pub chain_ok: bool,
    pub verified: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub role: String,
    pub origin: String,
    pub purpose: String,
    pub provider: String,
    pub apps: Vec<String>,
    pub registration: String,
    pub managed: bool,
    pub watch: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct Entry {
    id: String,
    rev: String,
    target: Target,
    local: Option<Certificate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_file: Option<Certificate>,
    latest: Option<Observation>,
    previous: Option<Observation>,
    checked: Option<i64>,
    last_good: Option<i64>,
    error: Option<String>,
    notified: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub notify: bool,
    pub days: Vec<u16>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            notify: false,
            days: vec![30, 14, 7, 3, 1],
        }
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Book {
    entries: Vec<Entry>,
    settings: Settings,
}

#[derive(Serialize)]
pub struct View {
    pub settings: Settings,
    rows: Vec<Row>,
}
#[derive(Serialize)]
struct Row {
    #[serde(flatten)]
    entry: Entry,
    issues: Vec<String>,
    severity: u8,
    remaining: Option<i64>,
    domain_days: Option<i64>,
    next_check: Option<i64>,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    List,
    Save {
        id: String,
        rev: String,
        target: Target,
    },
    Remove {
        id: String,
        rev: String,
    },
    Detach {
        id: String,
        rev: String,
    },
    Settings {
        settings: Settings,
    },
    Import {
        hosts: Vec<String>,
        apps: Vec<String>,
    },
    Check {
        id: String,
        rev: String,
    },
}

#[derive(Serialize)]
pub struct Candidate {
    pub host: String,
    pub port: u16,
    pub exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invalid_line: Option<usize>,
}

fn normalize_host(value: &str) -> Result<String, String> {
    let input = value.trim();
    if input.is_empty()
        || input.len() > 1024
        || input.contains(['@', '/', '\\', '?', '#', '%'])
        || input.chars().any(char::is_whitespace)
    {
        return Err(BAD.into());
    }
    let bare = input
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(input);
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return Ok(ip.to_string());
    }
    let ascii = idna::domain_to_ascii_strict(input.strip_suffix('.').unwrap_or(input))
        .map_err(|_| BAD)?
        .to_lowercase();
    if ascii.is_empty()
        || ascii.split('.').any(|s| {
            s.is_empty()
                || s.starts_with('-')
                || s.ends_with('-')
                || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        || ascii.bytes().all(|b| b == b'.' || b.is_ascii_digit())
        || ascii.len() > 253
    {
        return Err(BAD.into());
    }
    Ok(ascii)
}

fn endpoint(input: &str) -> Result<(String, u16), String> {
    let value = input.trim();
    if value.len() > 4096 || value.contains('\\') || value.chars().any(char::is_control) {
        return Err(BAD.into());
    }
    if let Ok(ip) = value.parse::<IpAddr>() {
        return Ok((ip.to_string(), 443));
    }
    // A URL parser can reinterpret a pasted path as a remote hostname.
    // Only accept an explicit HTTP(S) authority or a bare endpoint.
    if value.starts_with(['/', '?', '#'])
        || value
            .split_once("://")
            .is_some_and(|(_, authority)| authority.starts_with('/'))
        || value
            .split(['/', '?', '#'])
            .next()
            .is_some_and(|s| s.contains(','))
    {
        return Err(BAD.into());
    }
    let url = if value.contains("://") {
        value.to_string()
    } else {
        format!("https://{value}")
    };
    let url = url::Url::parse(&url).map_err(|_| BAD)?;
    if !matches!(url.scheme(), "https" | "http")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port() == Some(0)
    {
        return Err(BAD.into());
    }
    Ok((
        normalize_host(url.host_str().ok_or(BAD)?)?,
        url.port().unwrap_or(443),
    ))
}

impl Target {
    fn validate(&mut self, known: &BTreeSet<String>) -> Result<(), String> {
        if !matches!(
            self.provider.as_str(),
            "" | "cloudflare"
                | "aws"
                | "azure"
                | "gcp"
                | "alibaba"
                | "tencent"
                | "vercel"
                | "netlify"
                | "caddy"
                | "certbot"
        ) {
            return Err(BAD.into());
        }
        if !matches!(self.role.as_str(), "service" | "cdn" | "origin" | "file")
            || !matches!(
                self.purpose.as_str(),
                "web"
                    | "api"
                    | "privacy"
                    | "login"
                    | "pay"
                    | "support"
                    | "cdn"
                    | "webhook"
                    | "download"
                    | "other"
            )
        {
            return Err(BAD.into());
        }
        if self.role != "file" {
            self.host = normalize_host(&self.host)?;
            if self.port == 0 {
                return Err(BAD.into());
            }
        } else if self.watch || self.managed || !self.registration.is_empty() {
            return Err(BAD.into());
        }
        if self.role == "origin" {
            self.origin = normalize_host(&self.origin)?;
            if self.origin == self.host {
                return Err(BAD.into());
            }
        } else if !self.origin.is_empty() {
            return Err(BAD.into());
        }
        if !self.registration.is_empty() {
            let date = reminders::date(&self.registration)?;
            if !(1970..=9998).contains(&date.year()) {
                return Err(BAD.into());
            }
        }
        self.apps.sort();
        self.apps.dedup();
        if self.apps.iter().any(|x| !known.contains(x)) {
            return Err(STALE.into());
        }
        Ok(())
    }
    fn same_endpoint(&self, b: &Self) -> bool {
        self.host == b.host && self.port == b.port && self.origin == b.origin && self.role == b.role
    }
}

impl Entry {
    fn new(target: Target) -> Self {
        Self {
            id: private::id(),
            rev: private::id(),
            target,
            ..Self::default()
        }
    }
    fn due(&self, at: i64) -> bool {
        self.target.watch && self.target.role != "file" && self.next().is_none_or(|t| t <= at)
    }
    fn next(&self) -> Option<i64> {
        if !self.target.watch {
            return None;
        }
        self.checked.map(|t| t.saturating_add(6 * 3600))
    }
    fn record(&mut self, result: Result<Observation, String>, at: i64) {
        self.checked = Some(at);
        self.error = None;
        match result {
            Err(reason) => self.error = Some(reason),
            Ok(obs) => {
                if obs.verified {
                    self.last_good = Some(at)
                }
                if self
                    .latest
                    .as_ref()
                    .is_some_and(|last| last.cert.fingerprint != obs.cert.fingerprint)
                {
                    self.previous = self.latest.take();
                }
                self.latest = Some(obs);
            }
        }
    }
}

impl Book {
    fn load(dir: &Path) -> Result<Self, String> {
        let file = dir.join("domains.json");
        if file.is_symlink() || dir.is_symlink() {
            return Err(IO.into());
        }
        match std::fs::read(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(_) => Err(IO.into()),
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| IO.into()),
        }
    }
    fn write(&self, dir: &Path) -> Result<(), String> {
        if dir.is_symlink() || dir.join("domains.json").is_symlink() {
            return Err(IO.into());
        }
        private::protect(dir).map_err(|_| IO)?;
        private::write(
            &dir.join("domains.json"),
            &serde_json::to_vec(self).map_err(|_| IO)?,
        )
        .map_err(|_| IO.into())
    }
    fn preview(&self, hosts: &[String]) -> Result<Vec<Candidate>, String> {
        if hosts.is_empty() || hosts.len() > CAP {
            return Err(BAD.into());
        }
        let mut seen = BTreeSet::new();
        let mut result = Vec::new();
        for (line, value) in hosts.iter().enumerate() {
            if value.trim().is_empty() {
                continue;
            }
            let Ok((host, port)) = endpoint(value) else {
                // Point to the line without echoing paths or confidential input.
                result.push(Candidate {
                    host: String::new(),
                    port: 0,
                    exists: false,
                    invalid_line: Some(line + 1),
                });
                continue;
            };
            if seen.insert((host.clone(), port)) {
                let exists = self.entries.iter().any(|e| {
                    e.target.host == host
                        && e.target.port == port
                        && e.target.role != "origin"
                        && e.target.role != "file"
                });
                result.push(Candidate {
                    host,
                    port,
                    exists,
                    invalid_line: None,
                });
            }
        }
        if result.is_empty() {
            return Err(BAD.into());
        }
        Ok(result)
    }
    fn get(&mut self, id: &str, rev: &str) -> Result<&mut Entry, String> {
        self.entries
            .iter_mut()
            .find(|e| e.id == id && e.rev == rev)
            .ok_or_else(|| STALE.into())
    }
    fn update(&mut self, act: Action, known: &BTreeSet<String>) -> Result<(), String> {
        match act {
            Action::Save {
                id,
                rev,
                mut target,
            } => {
                target.validate(known)?;
                if target.role != "file"
                    && self
                        .entries
                        .iter()
                        .any(|e| e.id != id && target.same_endpoint(&e.target))
                {
                    return Err("tls.duplicate".into());
                }
                if id.is_empty() {
                    if target.role == "file" || self.entries.len() >= CAP {
                        return Err(BAD.into());
                    }
                    self.entries.push(Entry::new(target));
                } else {
                    let row = self.get(&id, &rev)?;
                    if (row.target.role == "file" || target.role == "file")
                        && !row.target.same_endpoint(&target)
                    {
                        return Err(BAD.into());
                    }
                    if !row.target.same_endpoint(&target) {
                        // A different endpoint never inherits the former certificate or comparison.
                        *row = Entry {
                            id,
                            ..Entry::new(target.clone())
                        };
                    }
                    row.target = target;
                    row.rev = private::id();
                }
            }
            Action::Import { hosts, apps } => {
                let preview = self.preview(&hosts)?;
                if preview.iter().any(|c| c.invalid_line.is_some()) {
                    return Err(BAD.into());
                }
                let new: Vec<_> = preview.into_iter().filter(|h| !h.exists).collect();
                if new.is_empty() {
                    return Err("tls.duplicate".into());
                }
                if new.len() + self.entries.len() > CAP {
                    return Err(BAD.into());
                }
                for c in new {
                    let mut target = Target {
                        host: c.host,
                        port: c.port,
                        role: "service".into(),
                        purpose: "web".into(),
                        apps: apps.clone(),
                        ..Target::default()
                    };
                    target.validate(known)?;
                    self.entries.push(Entry::new(target));
                }
            }
            Action::Remove { id, rev } => {
                self.get(&id, &rev)?;
                self.entries.retain(|e| e.id != id);
            }
            Action::Detach { id, rev } => {
                let row = self.get(&id, &rev)?;
                if row.target.role == "file" {
                    return Err(BAD.into());
                }
                row.local = None;
                row.rev = private::id();
            }
            Action::Settings { mut settings } => {
                settings.days.sort_unstable_by(|a, b| b.cmp(a));
                settings.days.dedup();
                if settings.days.is_empty()
                    || settings.days.len() > 8
                    || settings.days.iter().any(|d| !(1..=365).contains(d))
                {
                    return Err(BAD.into());
                }
                self.settings = settings;
            }
            _ => return Err(BAD.into()),
        }
        Ok(())
    }
    fn attach(&mut self, id: &str, rev: &str, cert: Certificate) -> Result<(), String> {
        let standalone = id.is_empty() || self.get(id, rev)?.target.role == "file";
        if standalone
            && self.entries.iter().any(|e| {
                e.target.role == "file"
                    && e.local
                        .as_ref()
                        .is_some_and(|c| c.fingerprint == cert.fingerprint)
            })
        {
            return Err("tls.duplicate".into());
        }
        let host = || {
            cert.names
                .first()
                .cloned()
                .unwrap_or_else(|| cert.fingerprint.chars().take(16).collect())
        };
        if id.is_empty() {
            if self.entries.len() >= CAP {
                return Err(BAD.into());
            }
            let mut entry = Entry::new(Target {
                host: host(),
                role: "file".into(),
                purpose: "other".into(),
                ..Target::default()
            });
            entry.local = Some(cert);
            self.entries.push(entry);
        } else {
            let row = self.get(id, rev)?;
            if standalone {
                row.target.host = host();
                row.previous_file = row.local.take();
                row.notified.clear();
            }
            row.local = Some(cert);
            row.rev = private::id();
        }
        Ok(())
    }
    fn view(self, at: i64) -> View {
        let mut rows: Vec<_> = self
            .entries
            .into_iter()
            .map(|e| e.evaluate(&self.settings, at))
            .collect();
        rows.sort_by_key(|r| {
            (
                std::cmp::Reverse(r.severity),
                r.remaining
                    .into_iter()
                    .chain(r.domain_days)
                    .min()
                    .unwrap_or(i64::MAX),
            )
        });
        View {
            rows,
            settings: self.settings,
        }
    }
}

/// Pin all work to the selected customer and vault session, including work
/// performed while a native dialog is open or a handshake is in flight.
pub struct Session {
    client: String,
    epoch: u64,
    dir: PathBuf,
}
impl Session {
    pub fn new(client: String) -> Result<Self, String> {
        let session = Self {
            dir: clients::dir_in(&clients::root(), &client),
            client,
            epoch: protection::epoch()?,
        };
        session.active()?;
        Ok(session)
    }
    fn active(&self) -> Result<(), String> {
        if self.client.is_empty()
            || !self
                .client
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            || !clients::load(&clients::root()).is_some_and(|l| {
                l.current == self.client && l.clients.iter().any(|c| c.id == self.client)
            })
            || protection::epoch()? != self.epoch
            || self.dir.is_symlink()
            || clients::root().join("clients").is_symlink()
        {
            return Err(STALE.into());
        }
        if protection::locked() {
            return Err("priv.locked".into());
        }
        Ok(())
    }
    fn edit<T>(&self, mutate: impl FnOnce(&mut Book) -> Result<T, String>) -> Result<T, String> {
        self.active()?;
        if self.dir.join(".domains.lock").is_symlink() {
            return Err(IO.into());
        }
        let _lock = private::lock(&self.dir.join(".domains.lock"), true).map_err(|_| IO)?;
        self.active()?;
        let mut book = Book::load(&self.dir)?;
        let out = mutate(&mut book)?;
        self.active()?;
        book.write(&self.dir)?;
        Ok(out)
    }
    fn load(&self) -> Result<Book, String> {
        self.active()?;
        Book::load(&self.dir)
    }
    pub fn preview(&self, hosts: Vec<String>) -> Result<Vec<Candidate>, String> {
        self.load()?.preview(&hosts)
    }
    pub fn file(&self, id: String, rev: String, path: &Path) -> Result<View, String> {
        self.active()?;
        let cert = probe::read_public(path)?;
        self.edit(|b| b.attach(&id, &rev, cert))?;
        self.apply(Action::List)
    }
    pub fn apply(&self, act: Action) -> Result<View, String> {
        match act {
            Action::List => {}
            Action::Check { id, rev } => self.check(&id, &rev, false)?,
            other => {
                let mut known = BTreeSet::new();
                if matches!(other, Action::Save { .. } | Action::Import { .. }) {
                    let apps = crate::apps::load(&self.dir.join("apps.json")).map_err(|_| IO)?;
                    known.extend(apps.apps.into_iter().map(|a| a.id));
                }
                self.edit(|b| b.update(other, &known))?;
            }
        }
        Ok(self.load()?.view(now()))
    }
    fn check(&self, id: &str, rev: &str, automatic: bool) -> Result<(), String> {
        self.active()?;
        if self.dir.join(".tls-check.lock").is_symlink() {
            return Err(IO.into());
        }
        let _lock =
            private::lock(&self.dir.join(".tls-check.lock"), false).map_err(|_| "tls.busy")?;
        let permitted = || {
            self.active()?;
            let policy = network::current();
            policy.allow(!automatic || policy.refresh)?;
            let mut book = self.load()?;
            let e = book.get(id, rev)?;
            if e.target.role == "file" || (automatic && !e.due(now())) {
                return Err(STALE.into());
            }
            Ok(())
        };
        permitted()?;
        let target = self.load()?.get(id, rev)?.target.clone();
        // A malformed stored origin must never silently fall back to the edge.
        let mut validated = target.clone();
        let result = if validated
            .validate(&target.apps.iter().cloned().collect())
            .is_err()
            || validated != target
        {
            Err(BAD.into())
        } else {
            probe::run(&target, permitted)
        };
        permitted()?;
        self.edit(|b| {
            let row = b.get(id, rev)?;
            row.record(result, now());
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests;
