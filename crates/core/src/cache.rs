//! Last known store status per app, so the app shows each store's state
//! at once (with when it was checked) before a refresh finishes.
//! Holds the unified status, the store's status text, version and reason:
//! no credentials, no raw responses.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::adapters::QueryRow;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cached {
    /// Unix seconds.
    pub checked_at: u64,
    #[serde(default)]
    pub checked_by_store: BTreeMap<String, u64>,
    pub rows: Vec<QueryRow>,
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
    if let (Some(stores), Some(previous)) = (all_stores, all.remove(app_id)) {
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
                rows.push(r);
            }
        }
        rows.sort_by_key(|r| stores.iter().position(|s| s == &r.store));
    }
    let c = Cached {
        checked_at: times.values().copied().min().unwrap_or(now),
        checked_by_store: times,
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

/// What changed from `old` to `new`. Stores that failed to answer this
/// time, or weren't checked before, are not changes.
pub fn changes(old: &[QueryRow], new: &[QueryRow]) -> Vec<Changed> {
    let mut out = vec![];
    for n in new {
        let Some(ns) = &n.state else { continue };
        let Some(os) = old.iter().find(|o| o.store == n.store).and_then(|o| o.state.as_ref()) else { continue };
        if ns.status != os.status || (ns.status == Some(crate::Status::Live) && ns.version_name != os.version_name) {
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
