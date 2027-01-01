//! Dated store rule changes (`rules/store_policies.json`) and local reminders.
//! Reminders never block a release: only the developer can tell whether a
//! console declaration was made, so they mark each one done themselves.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use time::{macros::format_description, Date, OffsetDateTime};

use crate::apps::App;

const RULES: &str = include_str!("../../../rules/store_policies.json");
const FILE: &str = "store-policies.json";
const TIERS: [i64; 6] = [0, 1, 3, 7, 14, 30];
/// A rule long in force is enforced by the store itself; stop listing it.
const KEEP_AFTER: i64 = 90;

static WRITE: Mutex<()> = Mutex::new(());

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Handled separately for every app.
    App,
    /// Handled once per developer account.
    Account,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Must be done by the date.
    By,
    /// Enforced from the date.
    From,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub id: String,
    pub stores: Vec<String>,
    pub scope: Scope,
    pub date: String,
    /// The store announced a month, not a day. `date` is its first day.
    #[serde(default)]
    pub month_only: bool,
    pub kind: Kind,
    pub title_zh: String,
    pub title_en: String,
    pub applies_zh: String,
    pub applies_en: String,
    pub action_zh: String,
    pub action_en: String,
    pub source: String,
}

#[derive(Deserialize)]
struct RuleFile {
    version: String,
    policies: Vec<Policy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Done,
    NotApplicable,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    notify: bool,
    marks: BTreeMap<String, Mark>,
    notified: BTreeMap<String, i64>,
}

impl Default for Saved {
    fn default() -> Self {
        Self { notify: true, marks: Default::default(), notified: Default::default() }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub policy: Policy,
    pub key: String,
    /// `None` for account-wide rules.
    pub app: Option<String>,
    /// Whole days until the date, negative once it has passed.
    pub days: i64,
    pub mark: Option<Mark>,
}

#[derive(Debug, Clone, Serialize)]
pub struct View {
    pub version: String,
    pub notify: bool,
    pub rows: Vec<Row>,
}

fn rules() -> RuleFile {
    serde_json::from_str(RULES).expect("rules/store_policies.json is valid")
}

fn date(s: &str) -> Option<Date> {
    Date::parse(s, format_description!("[year]-[month]-[day]")).ok()
}

/// UTC. The stores don't name a time zone for these dates.
pub fn today() -> Date {
    OffsetDateTime::now_utc().date()
}

fn load(dir: &Path) -> Result<Saved, String> {
    match std::fs::read(dir.join(FILE)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
        Err(e) => Err(e.to_string()),
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{FILE}: {e}")),
    }
}

fn edit(dir: &Path, change: impl FnOnce(&mut Saved)) -> Result<(), String> {
    let _guard = WRITE.lock().unwrap_or_else(|e| e.into_inner());
    let mut saved = load(dir)?;
    change(&mut saved);
    crate::private::write(&dir.join(FILE), &serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?)
}

fn rows(saved: &Saved, apps: &[App], today: Date) -> Vec<Row> {
    let mut out = vec![];
    for policy in rules().policies {
        let Some(day) = date(&policy.date) else { continue };
        let days = (day - today).whole_days();
        if days < -KEEP_AFTER {
            continue;
        }
        let mut affected = apps.iter().filter(|a| a.stores.iter().any(|s| policy.stores.contains(s)));
        let targets: Vec<Option<String>> = match policy.scope {
            Scope::App => affected.map(|a| Some(a.id.clone())).collect(),
            Scope::Account => affected.next().map(|_| None).into_iter().collect(),
        };
        for app in targets {
            let key = app.as_ref().map_or(policy.id.clone(), |a| format!("{}@{a}", policy.id));
            out.push(Row { mark: saved.marks.get(&key).copied(), policy: policy.clone(), key, app, days });
        }
    }
    out.sort_by_key(|r| r.days);
    out
}

/// The rule changes that affect these apps, soonest first.
pub fn view(dir: &Path, apps: &[App], today: Date) -> Result<View, String> {
    let saved = load(dir)?;
    Ok(View { version: rules().version, notify: saved.notify, rows: rows(&saved, apps, today) })
}

/// Marks one reminder as handled, or clears the mark.
pub fn mark(dir: &Path, apps: &[App], key: &str, mark: Option<Mark>) -> Result<(), String> {
    if !rows(&load(dir)?, apps, today()).iter().any(|r| r.key == key) {
        return Err("no such store rule".into());
    }
    edit(dir, |s| {
        match mark {
            Some(m) => s.marks.insert(key.to_string(), m),
            None => s.marks.remove(key),
        };
    })
}

pub fn set_notify(dir: &Path, on: bool) -> Result<(), String> {
    edit(dir, |s| s.notify = on)
}

fn tier(days: i64) -> Option<i64> {
    TIERS.into_iter().find(|t| days >= 0 && days <= *t)
}

/// Sends at most one notification when any open reminder reaches a new tier
/// (30, 14, 7, 3, 1 or 0 days). A failed notification is tried again next time.
pub fn tick(dir: &Path, apps: &[App], today: Date, send: impl FnOnce() -> bool) -> Result<(), String> {
    let saved = load(dir)?;
    if !saved.notify {
        return Ok(());
    }
    let due: Vec<(String, i64)> = rows(&saved, apps, today)
        .into_iter()
        .filter(|r| r.mark.is_none())
        .filter_map(|r| tier(r.days).map(|t| (r.key, t)))
        .filter(|(k, t)| saved.notified.get(k) != Some(t))
        .collect();
    if due.is_empty() || !send() {
        return Ok(());
    }
    edit(dir, |s| s.notified.extend(due))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::date as d;

    fn app(id: &str, stores: &[&str]) -> App {
        App { id: id.into(), stores: stores.iter().map(|s| s.to_string()).collect(), ..Default::default() }
    }

    #[test]
    fn rule_file_is_sound() {
        let mut ids = std::collections::BTreeSet::new();
        for p in rules().policies {
            assert!(date(&p.date).is_some(), "{}", p.id);
            assert!(p.source.starts_with("https://"), "{}", p.id);
            assert!(!p.stores.is_empty());
            for s in &p.stores {
                assert!(crate::store::find(s).is_some(), "{s}");
            }
            assert!(ids.insert(p.id));
        }
    }

    #[test]
    fn only_affected_apps_and_one_row_per_account() {
        let dir = tempfile::tempdir().unwrap();
        let apps = [app("a", &["google_play"]), app("b", &["google_play", "app_store"]), app("c", &["oppo"])];
        let v = view(dir.path(), &apps, d!(2027 - 01 - 01)).unwrap();
        let count = |id: &str| v.rows.iter().filter(|r| r.policy.id == id).count();
        assert_eq!(count("google-trader-2027-02"), 1);
        assert_eq!(count("google-memory-dex-2027-02"), 2);
        assert_eq!(count("apple-age-rating-2027-01"), 1);
        assert!(!v.rows.iter().any(|r| r.app.as_deref() == Some("c")));
        assert_eq!((v.rows[0].policy.id.as_str(), v.rows[0].days), ("apple-age-rating-2027-01", 11));
        assert!(view(dir.path(), &apps[2..], d!(2027 - 01 - 01)).unwrap().rows.is_empty());
        assert!(view(dir.path(), &apps, d!(2028 - 01 - 01)).unwrap().rows.is_empty());
        // Reading never creates a file.
        assert!(!dir.path().join(FILE).exists());
    }

    #[test]
    fn notifies_once_per_tier_until_handled() {
        let dir = tempfile::tempdir().unwrap();
        let apps = [app("a", &["app_store"])];
        let fires = |day, ok| {
            let mut sent = false;
            tick(dir.path(), &apps, day, || {
                sent = true;
                ok
            })
            .unwrap();
            sent
        };
        assert!(!fires(d!(2026 - 12 - 01), true));
        assert!(fires(d!(2027 - 01 - 06), false));
        assert!(fires(d!(2027 - 01 - 06), true), "a failed notification is retried");
        assert!(!fires(d!(2027 - 01 - 06), true));
        assert!(fires(d!(2027 - 01 - 09), true));
        edit(dir.path(), |s| {
            s.marks.insert("apple-age-rating-2027-01@a".into(), Mark::Done);
            s.marks.insert("apple-china-compliance-2027-01@a".into(), Mark::NotApplicable);
        })
        .unwrap();
        assert!(!fires(d!(2027 - 01 - 12), true));
        // Other rules still remind.
        assert!(fires(d!(2027 - 03 - 20), true));
        set_notify(dir.path(), false).unwrap();
        assert!(!fires(d!(2027 - 04 - 01), true));
    }

    #[test]
    fn unknown_reminders_cannot_be_marked_and_damage_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        assert!(mark(dir.path(), &[], "nope", Some(Mark::Done)).is_err());
        std::fs::write(dir.path().join(FILE), "{").unwrap();
        assert!(set_notify(dir.path(), false).is_err());
        assert_eq!(std::fs::read_to_string(dir.path().join(FILE)).unwrap(), "{");
    }
}
