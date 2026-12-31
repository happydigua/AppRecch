//! Release an already reviewed iOS or macOS version. This deliberately has
//! no upload, resubmission, scheduling, automatic retry or batch path.
//! https://developer.apple.com/documentation/appstoreconnectapi/post-v1-appstoreversionreleaserequests
use super::{json, read_key_file, Apple, Request, Transport, Value, Values, API};
use crate::{apps, clients, creds::Vault, private, protection};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{path::Path, time::Duration};

const STALE: &str = "approved.changed";
const CHECK: &str = "approved.verify";
const DENIED: &str = "approved.denied";
const UNCERTAIN: &str = "approved.uncertain";
const RECENT: &str = "approved.recent";
const PENDING: &str = "PENDING_DEVELOPER_RELEASE";
type Outcome<T> = Result<T, String>;

/// Values on screen constrain a fresh lookup. The version resource ID used
/// for the POST always comes from Apple, never from the webview.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub client: String,
    pub app: String,
    pub store: String,
    pub account: String,
    pub bundle: String,
    pub apple_id: String,
    pub version: String,
    pub build: Option<String>,
}

#[derive(PartialEq)]
pub struct Approval {
    pub name: String,
    pub build: String,
    version_id: String,
    build_id: String,
}

fn field(value: &Value) -> Outcome<&str> {
    value
        .as_str()
        .filter(|x| !x.is_empty() && x.len() <= 256 && !x.chars().any(char::is_control))
        .ok_or_else(|| STALE.into())
}
fn single(data: &Value) -> Outcome<&Value> {
    match data.as_array().map(Vec::as_slice) {
        Some([one]) => Ok(one),
        _ => Err(STALE.into()),
    }
}

impl Selection {
    fn platform(&self) -> Outcome<&'static str> {
        match self.store.as_str() {
            "app_store" => Ok("IOS"),
            "mac_app_store" => Ok("MAC_OS"),
            _ => Err(STALE.into()),
        }
    }

    fn check_app(&self, app: &apps::App) -> Outcome<()> {
        if app.id != self.app
            || !app.stores.contains(&self.store)
            || app.package_for(&self.store) != Some(self.bundle.as_str())
            || app
                .accounts
                .get("apple")
                .map(String::as_str)
                .unwrap_or("default")
                != self.account
            || app
                .store_app_id(&self.store)
                .is_some_and(|id| id != self.apple_id)
        {
            return Err(STALE.into());
        }
        Ok(())
    }

    fn credentials(&self, vault: &dyn Vault, epoch: u64) -> Outcome<Values> {
        crate::network::current().allow(true)?;
        let index = clients::load(&clients::root()).ok_or(STALE)?;
        if index.current != self.client
            || !index.clients.iter().any(|c| c.id == self.client)
            || protection::locked()
            || protection::epoch()? != epoch
        {
            return Err(STALE.into());
        }
        let lib = apps::load(&apps::default_path()).map_err(|_| STALE)?;
        if lib.current.as_ref() != Some(&self.app) {
            return Err(STALE.into());
        }
        let app = lib.apps.iter().find(|a| a.id == self.app).ok_or(STALE)?;
        self.check_app(app)?;
        let bound = clients::app_vault(app, &self.store, vault);
        let mut values = super::super::load(bound.as_ref(), "apple").map_err(|_| DENIED)?;
        // Pin the content, including a key replaced at the same path. No
        // credential is persisted, passed to the UI or returned in an error.
        let key = read_key_file(&values["key_file"], "Apple").map_err(|_| DENIED)?;
        values.insert("key_file".into(), key);
        Ok(values)
    }

    pub fn release(
        &self,
        vault: &dyn Vault,
        transport: &dyn Transport,
        confirm: impl FnOnce(&Approval) -> bool,
    ) -> Outcome<bool> {
        if self.client.is_empty()
            || !self
                .client
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(STALE.into());
        }
        let _client = clients::enter(self.client.clone());
        let epoch = protection::epoch()?;
        let bound = || self.credentials(vault, epoch);
        let values = bound()?;
        let dir = clients::active_dir();
        if dir.is_symlink() || clients::root().join("clients").is_symlink() {
            return Err(STALE.into());
        }
        self.run(transport, &dir, values, bound, confirm)
    }

    fn inspect(
        &self,
        apple: &Apple,
        t: &dyn Transport,
        guard: &impl Fn() -> Outcome<()>,
    ) -> Outcome<Approval> {
        let get = |req: Request| -> Outcome<Value> {
            guard()?;
            let tok = apple.token().map_err(|_| DENIED)?;
            let reply = t
                .send(&req.header("Authorization", &format!("Bearer {tok}")))
                .map_err(|_| CHECK)?;
            match reply.status {
                200 => reply.json().ok_or_else(|| CHECK.into()),
                401 | 403 => Err(DENIED.into()),
                _ => Err(CHECK.into()),
            }
        };
        let doc = get(Request::get(format!("{API}/apps"))
            .query("filter[bundleId]", &self.bundle)
            .query("fields[apps]", "bundleId,name"))?;
        let app = single(&doc["data"])?;
        if app["type"] != "apps"
            || app["id"] != self.apple_id
            || app["attributes"]["bundleId"] != self.bundle
        {
            return Err(STALE.into());
        }
        let doc_versions = get(Request::get(format!(
            "{API}/apps/{}/appStoreVersions",
            self.apple_id
        ))
        .query("filter[platform]", apple.platform)
        .query("filter[versionString]", &self.version)
        .query("include", "build")
        .query("fields[builds]", "version"))?;
        let version = single(&doc_versions["data"])?;
        let attrs = &version["attributes"];
        let state = attrs
            .get("appVersionState")
            .filter(|v| !v.is_null())
            .unwrap_or(&attrs["appStoreState"]);
        let link = &version["relationships"]["build"]["data"];
        if version["type"] != "appStoreVersions"
            || attrs["platform"] != apple.platform
            || attrs["versionString"] != self.version
            || state != PENDING
            || link["type"] != "builds"
            || attrs
                .get("appStoreState")
                .and_then(Value::as_str)
                .is_some_and(|s| s != PENDING)
            || !doc_versions["links"]["next"].is_null()
        {
            return Err(STALE.into());
        }
        let build_id = field(&link["id"])?;
        let related = doc_versions["included"]
            .as_array()
            .ok_or(STALE)?
            .iter()
            .find(|b| b["type"] == "builds" && b["id"] == build_id)
            .ok_or(STALE)?;
        let build = field(&related["attributes"]["version"])?;
        if self.build.as_deref().is_some_and(|b| b != build)
            || !build.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return Err(STALE.into());
        }
        Ok(Approval {
            name: field(&app["attributes"]["name"])?.into(),
            build: build.into(),
            version_id: field(&version["id"])?.into(),
            build_id: build_id.into(),
        })
    }

    fn run(
        &self,
        t: &dyn Transport,
        dir: &Path,
        values: Values,
        bound: impl Fn() -> Outcome<Values>,
        confirm: impl FnOnce(&Approval) -> bool,
    ) -> Outcome<bool> {
        let platform = self.platform()?;
        if self.apple_id.is_empty()
            || !self.apple_id.bytes().all(|b| b.is_ascii_digit())
            || self.bundle.is_empty()
            || self.version.is_empty()
        {
            return Err(STALE.into());
        }
        let apple = Apple::new(values, platform);
        let guard = || {
            if bound()? == apple.v {
                Ok(())
            } else {
                Err(STALE.into())
            }
        };
        let before = self.inspect(&apple, t, &guard)?;
        let key = hex::encode(Sha256::digest(
            format!("{platform}/{}", before.version_id).as_bytes(),
        ));
        let marker = dir.join(".apple-releases").join(key);
        let recent = || -> Outcome<()> {
            if marker.is_symlink() || marker.parent().is_some_and(Path::is_symlink) {
                return Err(CHECK.into());
            }
            match marker.metadata() {
                Ok(m)
                    if m.modified()
                        .and_then(|d| d.elapsed().map_err(std::io::Error::other))
                        .is_ok_and(|age| age >= Duration::from_secs(900)) =>
                {
                    Ok(())
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(RECENT.into()),
            }
        };
        recent()?;
        guard()?;
        let start = std::time::Instant::now();
        if !confirm(&before) {
            return Ok(false);
        }
        if start.elapsed() > Duration::from_secs(300) {
            return Err(STALE.into());
        }
        guard()?;
        // Serialize with a normal submission for the same store. Across
        // windows, two approvals cannot race a single release request.
        let lock = dir.join(format!("releases.{}.lock", self.store));
        if lock.is_symlink() {
            return Err(CHECK.into());
        }
        let _lease = private::lock(&lock, false).map_err(|_| RECENT)?;
        recent()?;
        if self.inspect(&apple, t, &guard)? != before {
            return Err(STALE.into());
        }
        let token = apple.token().map_err(|_| DENIED)?;
        let req = Request::post(format!("{API}/appStoreVersionReleaseRequests"))
            .header("Authorization", &format!("Bearer {token}"))
            .json(
                json!({"data":{"type":"appStoreVersionReleaseRequests","relationships":{
                    "appStoreVersion":{"data":{"type":"appStoreVersions","id":before.version_id}}
                }}}),
            );
        guard()?;
        // A process exit or lost response must not cause a retry on restart.
        private::write(&marker, b"pending").map_err(|_| CHECK)?;
        let reply = t.send(&req).map_err(|_| UNCERTAIN)?;
        match reply.status {
            201 if reply.json().is_some_and(|v| {
                v["data"]["type"] == "appStoreVersionReleaseRequests"
                    && field(&v["data"]["id"]).is_ok()
            }) =>
            {
                Ok(true)
            }
            400 | 401 | 403 | 409 | 422 | 429 => {
                let _ = std::fs::remove_file(&marker);
                Err(match reply.status {
                    401 | 403 => DENIED,
                    409 => STALE,
                    _ => "approved.refused",
                }
                .into())
            }
            _ => Err(UNCERTAIN.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Body, Method, MockTransport};
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn selection() -> Selection {
        Selection {
            client: "default".into(),
            app: "a".into(),
            store: "app_store".into(),
            account: "default".into(),
            bundle: "org.example.sample".into(),
            apple_id: "1234".into(),
            version: "1.2".into(),
            build: Some("01.2".into()),
        }
    }
    fn values() -> Values {
        Values::from([
            ("issuer_id".into(), "issuer".into()),
            ("key_id".into(), "id".into()),
            ("key_file".into(), crate::adapters::jwt::tests::test_p8()),
        ])
    }
    fn mock(platform: &'static str, change: &'static str, status: u16) -> MockTransport {
        let reads = AtomicUsize::new(0);
        MockTransport::new(move |req| {
            let ok = |obj: Value| MockTransport::ok(&obj.to_string());
            if req.url.ends_with("/apps") {
                assert_eq!(req.method, Method::Get);
                assert_eq!(req.param("filter[bundleId]"), Some("org.example.sample"));
                return ok(
                    json!({"data":[{"type":"apps","id":"1234","attributes":{"name":"Sample","bundleId":"org.example.sample"}}]}),
                );
            }
            if req.url.ends_with("/apps/1234/appStoreVersions") {
                assert_eq!(req.method, Method::Get);
                assert_eq!(req.param("filter[platform]"), Some(platform));
                assert_eq!(req.param("filter[versionString]"), Some("1.2"));
                let mut v = json!({"type":"appStoreVersions","id":"v","attributes":{"versionString":"1.2","platform":platform,"appVersionState":PENDING},
                    "relationships":{"build":{"data":{"type":"builds","id":"b"}}}});
                let mut inc = json!({"type":"builds","id":"b","attributes":{"version":"01.2"}});
                if reads.fetch_add(1, Ordering::SeqCst) > 0 {
                    match change {
                        "version_id" => v["id"] = json!("new"),
                        "build_id" => {
                            v["relationships"]["build"]["data"]["id"] = json!("other");
                            inc["id"] = json!("other")
                        }
                        "number" => inc["attributes"]["version"] = json!("1.2"),
                        "platform" => v["attributes"]["platform"] = json!("MAC_OS"),
                        "missing" => inc = Value::Null,
                        "ambiguous" => return ok(json!({"data":[v,v]})),
                        "" => (),
                        other => v["attributes"]["appVersionState"] = json!(other),
                    }
                }
                return ok(json!({"data":[v],"included":[inc]}));
            }
            assert_eq!(req.method, Method::Post);
            assert_eq!(req.url, format!("{API}/appStoreVersionReleaseRequests"));
            assert_eq!(
                req.body,
                Body::Json(
                    json!({"data":{"type":"appStoreVersionReleaseRequests","relationships":{"appStoreVersion":{"data":{"type":"appStoreVersions","id":"v"}}}}})
                )
            );
            let mut response =
                ok(json!({"data":{"type":"appStoreVersionReleaseRequests","id":"receipt"}}));
            response.status = status;
            response
        })
    }
    fn writes(t: &MockTransport) -> usize {
        t.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.method != Method::Get)
            .count()
    }
    #[test]
    fn only_explicit_approval_on_the_selected_platform_releases_once() {
        for (store, platform) in [("app_store", "IOS"), ("mac_app_store", "MAC_OS")] {
            let d = tempfile::tempdir().unwrap();
            let auth = values();
            let mut s = selection();
            s.store = store.into();
            let t = mock(platform, "", 201);
            let run = |ok| {
                s.run(
                    &t,
                    d.path(),
                    auth.clone(),
                    || Ok(auth.clone()),
                    |a| {
                        assert_eq!(a.build, "01.2");
                        ok
                    },
                )
            };
            assert!(!run(false).unwrap());
            assert_eq!(writes(&t), 0);
            assert!(run(true).unwrap());
            assert_eq!(run(true).unwrap_err(), RECENT);
            assert_eq!(writes(&t), 1);
        }
    }
    #[test]
    fn changes_during_confirmation_always_stop_before_post() {
        let auth = values();
        for why in [
            "version_id",
            "build_id",
            "number",
            "platform",
            "missing",
            "ambiguous",
            "PENDING_APPLE_RELEASE",
            "PENDING_CONTRACT",
            "ACCEPTED",
            "PROCESSING_FOR_DISTRIBUTION",
            "READY_FOR_DISTRIBUTION",
        ] {
            let d = tempfile::tempdir().unwrap();
            let t = mock("IOS", why, 201);
            let r = selection().run(&t, d.path(), auth.clone(), || Ok(auth.clone()), |_| true);
            assert_eq!(r.unwrap_err(), STALE);
            assert_eq!(writes(&t), 0);
        }
    }
    #[test]
    fn uncertain_response_is_not_replayed_and_auth_failures_are_safe() {
        let auth = values();
        for (status, expected) in [
            (0, UNCERTAIN),
            (500, UNCERTAIN),
            (200, UNCERTAIN),
            (401, DENIED),
            (403, DENIED),
            (409, STALE),
            (422, "approved.refused"),
        ] {
            let d = tempfile::tempdir().unwrap();
            let t = mock("IOS", "", status);
            let run = || selection().run(&t, d.path(), auth.clone(), || Ok(auth.clone()), |_| true);
            assert_eq!(run().unwrap_err(), expected);
            if expected == UNCERTAIN {
                assert_eq!(run().unwrap_err(), RECENT)
            }
            assert_eq!(writes(&t), 1)
        }
    }
    #[test]
    fn account_binding_and_local_app_are_revalidated() {
        let s = selection();
        let mut app = apps::App {
            id: s.app.clone(),
            stores: vec![s.store.clone()],
            ios_bundle_id: s.bundle.clone(),
            ..Default::default()
        };
        assert!(s.check_app(&app).is_ok());
        app.accounts.insert("apple".into(), "other".into());
        assert!(s.check_app(&app).is_err());
        let d = tempfile::tempdir().unwrap();
        let t = mock("IOS", "", 201);
        let auth = values();
        let changed = std::cell::Cell::new(false);
        let r = s.run(
            &t,
            d.path(),
            auth.clone(),
            || {
                if changed.get() {
                    Ok(Values::new())
                } else {
                    Ok(auth.clone())
                }
            },
            |_| {
                changed.set(true);
                true
            },
        );
        assert_eq!(r.unwrap_err(), STALE);
        assert_eq!(writes(&t), 0);
    }
}
