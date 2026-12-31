//! Local, per-client release receipts. Only known states are stored, never
//! CLI output, server messages, tokens, paths, or the raw review payload.
use super::*;
use crate::protection;
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub version: String,
    pub at: u64,
    pub operation: String,
    pub state: String,
    pub via: String,
}
impl Event {
    pub(super) fn new(version: &str, operation: &str, state: &str, via: &str) -> Self {
        Self {
            version: version.into(),
            at: now_secs(),
            operation: operation.into(),
            state: state.into(),
            via: via.into(),
        }
    }
    pub(super) fn public(&self) -> Value {
        json!({"version":self.version,"at":self.at,"operation":self.operation,"state":self.state,"via":self.via})
    }
}
impl Library {
    pub(super) fn migrate_history(&mut self) {
        for item in &self.items {
            if let Some(r) = &item.last_upload {
                self.history.entry(item.id.clone()).or_insert_with(|| {
                    let mut e = Event::new(
                        &r.version,
                        "upload",
                        if r.ok { "uploaded" } else { "failed" },
                        "desktop",
                    );
                    e.at = r.uploaded_at;
                    vec![e]
                });
            }
        }
    }
    pub(super) fn events(&self, id: &str) -> &[Event] {
        self.history.get(id).map(Vec::as_slice).unwrap_or_default()
    }
    pub(super) fn record(&mut self, id: &str, event: Event) {
        self.history.entry(id.into()).or_default().insert(0, event);
    }
    // Write the uncertain state *before* a side effect. A crash or lost
    // acknowledgement must not be interpreted as an invitation to retry.
    pub(super) fn begin(&mut self, path: &Path, id: &str, event: Event) -> Result<(), String> {
        self.record(id, event);
        save(path, self).map_err(|_| "mp.changed".into())
    }
    pub(super) fn finish(&mut self, path: &Path, id: &str, event: Event) -> Result<(), String> {
        self.history.get_mut(id).ok_or("mp.uncertain")?[0] = event;
        save(path, self).map_err(|_| "mp.uncertain".into())
    }
}

/// A manual note can only advance one version after a successful upload.
/// It is never treated as a receipt from the platform.
pub fn mark(
    path: &Path,
    id: &str,
    version: &str,
    at: u64,
    from: &str,
    state: &str,
) -> Result<(), String> {
    let _lock = library_lock(path)?;
    let mut lib = load(path)?;
    let previous = lib
        .events(id)
        .iter()
        .find(|e| e.version == version && (e.via == "manual" || e.state == "uploaded"))
        .ok_or("mp.changed")?;
    if previous.at != at
        || previous.state != from
        || !matches!(
            (from, state),
            ("uploaded", "in_review")
                | ("in_review", "pending" | "rejected" | "withdrawn")
                | ("pending", "live")
        )
    {
        return Err("mp.changed".into());
    }
    lib.record(id, Event::new(version, "status", state, "manual"));
    save(path, &lib)
}

/// Only the desktop can bind an upload key or opt this project into MCP uploads.
pub fn save_project(
    path: &Path,
    vault: &dyn Vault,
    item: MiniProgram,
    key: Option<String>,
    allow_upload: bool,
) -> Result<(), String> {
    let _lock = library_lock(path)?;
    if protection::locked() {
        return Err("vault_locked".into());
    }
    let mut values = if item.id.is_empty() {
        Values::new()
    } else {
        vault.load(&secret_key(&item.id))?.unwrap_or_default()
    };
    let before = values.clone();
    if let Some(key) = key.filter(|s| !s.trim().is_empty()) {
        values.insert("private_key".into(), key.trim().into());
    }
    if item.platform == Platform::Wechat && allow_upload {
        if !values.contains_key("private_key") {
            return Err("mp.keyMissing".into());
        }
        // Changing a key or renewing access invalidates any pending previews.
        values.insert("mcp_upload".into(), crate::private::id());
    } else {
        values.remove("mcp_upload");
    }
    let original = load(path)?;
    let mut lib = original.clone();
    let item = lib.stage_project(item)?;
    let id = secret_key(&item.id);
    // Never let a previous grant authorize a different folder, even if the
    // process exits between the two file replacements.
    if before.contains_key("mcp_upload")
        && original.items.iter().any(|old| {
            old.id == item.id
                && (old.project_dir != item.project_dir || old.upload_dir != item.upload_dir)
        })
    {
        let mut revoked = before.clone();
        revoked.remove("mcp_upload");
        vault.save(&id, &revoked)?;
    }
    save(path, &lib)?;
    if before != values {
        if let Err(error) = vault.save(&id, &values) {
            save(path, &original)?;
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;

    #[test]
    fn failed_vault_write_does_not_leave_a_project_or_retarget_a_key() {
        struct ReadOnly;
        impl Vault for ReadOnly {
            fn load(&self, _: &str) -> Result<Option<Values>, String> {
                Ok(None)
            }
            fn save(&self, _: &str, _: &Values) -> Result<(), String> {
                Err("read only".into())
            }
            fn delete(&self, _: &str) -> Result<(), String> {
                unreachable!()
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("miniprograms.json");
        let item: MiniProgram = serde_json::from_value(
            json!({"name":"Demo","project_dir":"original","platform":"wechat"}),
        )
        .unwrap();
        assert!(
            save_project(&path, &ReadOnly, item.clone(), Some("fixture".into()), true).is_err()
        );
        assert!(load(&path).unwrap().items.is_empty());
        let (_, mut existing) = upsert(&path, item).unwrap();
        existing.project_dir = "moved".into();
        assert!(save_project(&path, &ReadOnly, existing, Some("fixture".into()), false).is_err());
        assert_eq!(load(&path).unwrap().items[0].project_dir, "original");
    }

    #[test]
    fn desktop_rejects_keys_inside_the_upload_and_manifest_mismatches() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let item: MiniProgram = serde_json::from_value(json!({"name":"Demo","project_dir":dir,
            "app_id":"example","platform":"wechat"}))
        .unwrap();
        let key = dir.join("private.mock");
        std::fs::write(&key, "fixture").unwrap();
        assert_eq!(
            check_project(&item, dir, Some(&key.display().to_string())).unwrap_err(),
            "mp.moveKey"
        );
        std::fs::write(dir.join("project.config.json"), r#"{"appid":"different"}"#).unwrap();
        assert_eq!(
            check_project(&item, dir, None).unwrap_err(),
            "mp.invalidProject"
        );
    }

    #[test]
    fn migrate_old_upload_and_record_manual_steps_without_mutating_the_receipt() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("miniprograms.json");
        let original = json!({"items":[{"id":"demo","name":"Test","project_dir":"test","platform":"wechat",
            "last_upload":{"uploaded_at":1,"version":"1.2.3","ok":true,"desc":"mock"}}]});
        std::fs::write(&path, original.to_string()).unwrap();
        let first = load(&path).unwrap();
        assert_eq!(first.events("demo")[0].state, "uploaded");
        assert!(mark(&path, "demo", "1.2.3", 1, "uploaded", "live").is_err());
        assert!(mark(&path, "demo", "1.2.2", 1, "uploaded", "in_review").is_err());
        mark(&path, "demo", "1.2.3", 1, "uploaded", "in_review").unwrap();
        assert!(mark(&path, "demo", "1.2.3", 1, "uploaded", "in_review").is_err());
        for (from, to) in [("in_review", "pending"), ("pending", "live")] {
            let latest = load(&path).unwrap().events("demo")[0].clone();
            mark(&path, "demo", "1.2.3", latest.at, from, to).unwrap();
        }
        let lib = load(&path).unwrap();
        assert_eq!(lib.items, first.items);
        assert_eq!(lib.events("demo").len(), 4);
        assert_eq!(lib.events("demo")[0].via, "manual");
        assert_eq!(lib.events("demo")[0].state, "live");
        assert!(delete(&path, &MemoryVault::default(), "demo")
            .unwrap()
            .events("demo")
            .is_empty());
    }

    #[test]
    fn opt_in_is_desktop_only_and_can_be_revoked_without_deleting_key() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("miniprograms.json");
        let vault = MemoryVault::default();
        let item: MiniProgram = serde_json::from_value(
            json!({"name":"Demo","project_dir":"example","app_id":"test","platform":"wechat"}),
        )
        .unwrap();
        assert!(save_project(&path, &vault, item.clone(), None, true).is_err());
        save_project(&path, &vault, item, Some("mock-value-only".into()), true).unwrap();
        let mut saved = load(&path).unwrap().items[0].clone();
        let key = secret_key(&saved.id);
        assert!(vault
            .load(&key)
            .unwrap()
            .unwrap()
            .contains_key("mcp_upload"));
        save_project(&path, &vault, saved.clone(), None, false).unwrap();
        assert!(has_key(&vault, &saved.id));
        assert!(!vault
            .load(&key)
            .unwrap()
            .unwrap()
            .contains_key("mcp_upload"));
        saved.app_id = "different".into();
        assert!(save_project(&path, &vault, saved, None, true).is_err());
        let data = std::fs::read_to_string(&path).unwrap();
        assert!(!data.contains("mock-value-only") && !data.contains("mcp_upload"));
    }
}
