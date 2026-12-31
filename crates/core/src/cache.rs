//! Last known store status per app, so the app shows each store's state
//! at once (with when it was checked) before a refresh finishes.
//! Holds the unified status, the store's status text, version and reason:
//! no credentials, no raw responses.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::adapters::{ErrorKind, QueryRow};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cached {
    /// Unix seconds.
    pub checked_at: u64,
    #[serde(default)]
    pub checked_by_store: BTreeMap<String, u64>,
    pub rows: Vec<QueryRow>,
    /// Historical display and recovery only. Never supply outdated state to a release.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub previous_success: BTreeMap<String, PreviousSuccess>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviousSuccess {
    pub at: u64,
    pub status: Option<crate::Status>,
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    pub package: String,
}

/// The active client's status cache.
pub fn default_path() -> PathBuf {
    crate::clients::active_dir().join("status-cache.json")
}

pub fn load(path: &Path) -> BTreeMap<String, Cached> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn get(path: &Path, app_id: &str) -> Option<Cached> {
    load(path).remove(app_id)
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Saves an app's rows, checked now, and returns what was saved.
pub fn put(path: &Path, app_id: &str, rows: Vec<QueryRow>) -> Result<Cached, String> {
    update(path, app_id, rows, None)
}

impl Cached {
    pub fn select(mut self, stores: &[String]) -> Option<Self> {
        let fallback = self.checked_at;
        self.rows.retain(|r| stores.contains(&r.store));
        self.previous_success.retain(|store, _| stores.contains(store));
        self.checked_by_store = self
            .rows
            .iter()
            .map(|r| {
                (
                    r.store.clone(),
                    self.checked_by_store.get(&r.store).copied().unwrap_or(fallback),
                )
            })
            .collect();
        self.checked_at = *self.checked_by_store.values().min()?;
        Some(self)
    }
}

/// For partial updates only rows actually checked receive a new timestamp.
pub fn update(path: &Path, app_id: &str, mut rows: Vec<QueryRow>, all_stores: Option<&[String]>) -> Result<Cached, String> {
    let _lock = crate::private::lock(&path.with_extension("lock"), true)?;
    let mut all = load(path);
    let now = now();
    let mut times: BTreeMap<_, _> = rows.iter().map(|r| (r.store.clone(), now)).collect();
    let previous = all.remove(app_id);
    let mut previous_success = BTreeMap::new();
    if let Some(ref prior) = previous {
        for row in &rows {
            if !matches!(row.error.as_ref().map(|e| e.kind), Some(ErrorKind::Network | ErrorKind::Api)) {
                continue;
            }
            let last = prior.rows.iter().find(|r| r.store == row.store)
                .and_then(|r| r.state.as_ref())
                .map(|s| PreviousSuccess {
                    at: prior.checked_by_store.get(&row.store).copied().unwrap_or(prior.checked_at),
                    status: s.status,
                    version_name: s.version_name.clone(),
                    version_code: s.version_code,
                    package: s.package.clone(),
                })
                .or_else(|| prior.previous_success.get(&row.store).cloned());
            if let Some(last) = last {
                previous_success.insert(row.store.clone(), last);
            }
        }
    }
    if let (Some(stores), Some(mut previous)) = (all_stores, previous) {
        for r in previous.rows {
            if stores.contains(&r.store) && !times.contains_key(&r.store) {
                times.insert(
                    r.store.clone(),
                    previous
                        .checked_by_store
                        .get(&r.store)
                        .copied()
                        .unwrap_or(previous.checked_at),
                );
                if let Some(last) = previous.previous_success.remove(&r.store) {
                    previous_success.insert(r.store.clone(), last);
                }
                rows.push(r);
            }
        }
        rows.sort_by_key(|r| stores.iter().position(|s| s == &r.store));
    }
    let c = Cached {
        checked_at: times.values().copied().min().unwrap_or(now),
        checked_by_store: times,
        previous_success,
        rows,
    };
    all.insert(app_id.to_owned(), c.clone());
    crate::private::write(path, &serde_json::to_vec(&all).map_err(|e| e.to_string())?)?;
    Ok(c)
}

/// Drops apps that no longer exist.
pub fn retain(path: &Path, app_ids: &[String]) {
    let Ok(_lock) = crate::private::lock(&path.with_extension("lock"), true) else {
        return;
    };
    let mut all = load(path);
    let before = all.len();
    all.retain(|k, _| app_ids.contains(k));
    if all.len() != before {
        if let Ok(t) = serde_json::to_string(&all) {
            let _ = crate::private::write(path, t.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::{ErrorKind, RemoteState, StoreError};
    use crate::status::Status;

    #[test]
    fn round_trip() {
        let p = std::env::temp_dir()
            .join(format!("apprecch-cache-{}", std::process::id()))
            .join("status-cache.json");
        let rows = vec![
            QueryRow {
                store: "oppo".into(),
                store_zh: "OPPO".into(),
                store_en: "OPPO".into(),
                state: Some(RemoteState {
                    status: Some(Status::Live),
                    version_code: Some(12),
                    ..Default::default()
                }),
                error: None,
            },
            QueryRow {
                store: "vivo".into(),
                store_zh: "vivo".into(),
                store_en: "vivo".into(),
                state: None,
                error: Some(StoreError::new(ErrorKind::NotConfigured, "vivo")),
            },
        ];
        let c = put(&p, "app-1", rows).unwrap();
        assert!(c.checked_at > 0);
        let back = get(&p, "app-1").unwrap();
        assert_eq!(back.rows[0].state.as_ref().unwrap().version_code, Some(12));
        assert_eq!(
            back.rows[1].error.as_ref().unwrap().kind,
            ErrorKind::NotConfigured
        );
        retain(&p, &[]);
        assert!(get(&p, "app-1").is_none());
    }
}

/// A store whose review status (or live version) changed between two checks.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Changed {
    pub store: String,
    pub store_zh: String,
    pub store_en: String,
    pub from: Option<crate::Status>,
    pub to: Option<crate::Status>,
    pub version: Option<String>,
    pub reason: Option<String>,
}

impl Cached {
    /// Compare a recovered query against the last known state, even after
    /// repeated transient failures. Never carry metadata or review text forward.
    pub fn changes_since(&self, new: &[QueryRow]) -> Vec<Changed> {
        let mut old = self.rows.clone();
        for row in &mut old {
            if let (None, Some(last)) = (&row.state, self.previous_success.get(&row.store)) {
                row.state = Some(crate::adapters::RemoteState {
                    package: last.package.clone(),
                    status: last.status,
                    version_name: last.version_name.clone(),
                    version_code: last.version_code,
                    ..Default::default()
                });
            }
        }
        changes(&old, new)
    }
}

/// What changed from `old` to `new`. Stores that failed to answer this
/// time, or weren't checked before, are not changes.
pub fn changes(old: &[QueryRow], new: &[QueryRow]) -> Vec<Changed> {
    let mut out = vec![];
    for n in new {
        let Some(ns) = &n.state else { continue };
        let Some(os) = old.iter().find(|o| o.store == n.store).and_then(|o| o.state.as_ref()) else { continue };
        if ns.package != os.package || matches!(ns.status, None | Some(crate::Status::Unknown)) {
            continue;
        }
        if ns.status != os.status || (ns.status == Some(crate::Status::Live)
            && (ns.version_name != os.version_name || ns.version_code.zip(os.version_code).is_some_and(|(n, o)| n != o)))
        {
            out.push(Changed {
                store: n.store.clone(),
                store_zh: n.store_zh.clone(),
                store_en: n.store_en.clone(),
                from: os.status,
                to: ns.status,
                version: ns.version_name.clone(),
                reason: ns.reason.clone(),
            });
        }
    }
    out
}

#[cfg(test)]
mod change_tests {
    use super::*;
    use crate::adapters::RemoteState;

    fn row(store: &str, status: Option<crate::Status>, ver: &str) -> QueryRow {
        QueryRow {
            store: store.into(),
            store_zh: store.into(),
            store_en: store.into(),
            state: Some(RemoteState { status, version_name: Some(ver.into()), ..Default::default() }),
            error: None,
        }
    }

    #[test]
    fn transient_failures_keep_history_separate_and_recovery_notifies_once() {
        use crate::adapters::StoreError;
        use crate::Status::*;
        let path = std::env::temp_dir().join(format!("apprecch-cache-recovery-{}", std::process::id())).join("cache.json");
        let original = put(&path, "a", vec![row("honor", Some(InReview), "2")]).unwrap();
        let mut failure = row("honor", None, "");
        failure.state = None;
        failure.error = Some(StoreError::new(ErrorKind::Network, "offline"));
        for _ in 0..2 {
            let c = put(&path, "a", vec![failure.clone()]).unwrap();
            assert!(c.rows[0].state.is_none() && c.rows[0].error.is_some());
            assert_eq!(c.previous_success["honor"].at, original.checked_at);
            assert_eq!(c.previous_success["honor"].status, Some(InReview));
        }
        let stores = ["honor".to_owned(), "oppo".to_owned()];
        let c = update(&path, "a", vec![row("oppo", Some(Live), "1")], Some(&stores)).unwrap();
        assert!(c.clone().select(&stores[1..]).unwrap().previous_success.is_empty());
        let fresh = vec![row("honor", Some(Live), "2")];
        assert_eq!(c.changes_since(&fresh).len(), 1);
        assert!(c.changes_since(&[row("honor", Some(Unknown), "2")]).is_empty());
        let ok = put(&path, "a", fresh.clone()).unwrap();
        assert!(ok.previous_success.is_empty());
        assert!(ok.changes_since(&fresh).is_empty());
        failure.error = Some(StoreError::new(ErrorKind::AuthFailed, "denied"));
        assert!(put(&path, "a", vec![failure]).unwrap().previous_success.is_empty());
    }

    #[test]
    fn only_real_changes() {
        use crate::Status::*;
        let old = vec![row("honor", Some(InReview), "1.0"), row("oppo", Some(Live), "1.0"), row("vivo", Some(Live), "1.0")];
        let mut failed = row("vivo", None, "");
        failed.state = None;
        let new = vec![row("honor", Some(Live), "1.1"), row("oppo", Some(Live), "1.0"), failed, row("xiaomi", Some(Live), "1.0")];
        let c = changes(&old, &new);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].store.as_str(), c[0].from, c[0].to), ("honor", Some(InReview), Some(Live)));
    }
}
