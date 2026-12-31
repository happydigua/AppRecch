//! App-level availability across storefronts. This is separate from the review
//! state of a particular build. No requests are made during a status refresh.
//! https://developer.apple.com/documentation/appstoreconnectapi/get-v1-apps-_id_-appavailabilityv2
//! https://developer.apple.com/documentation/appstoreconnectapi/get-v2-appavailabilities-_id_-territoryavailabilities
use super::{Apple, ErrorKind, Request, StoreError, Transport, Value, API};
use crate::{apps, clients, creds::Vault, network, protection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const FAILED: &str = "regions.failed";
const CHANGED: &str = "regions.changed";
const DENIED: &str = "approved.denied";
type Outcome<T> = Result<T, String>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    client: String,
    app: String,
    store: String,
    bundle: String,
    account: String,
    apple_id: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Report {
    pub automatic: Option<bool>,
    pub regions: Vec<Region>,
}

#[derive(Serialize, Debug)]
pub struct Region {
    code: String,
    state: &'static str,
    reasons: Vec<String>,
    release_date: Option<String>,
}

fn public_error(err: StoreError) -> String {
    match err.kind {
        ErrorKind::AuthFailed | ErrorKind::NotConfigured => DENIED,
        ErrorKind::AppNotFound => CHANGED,
        _ => FAILED,
    }
    .into()
}

impl Target {
    fn matches(&self, app: &apps::App) -> bool {
        app.id == self.app
            && app.stores.contains(&self.store)
            && app.package_for(&self.store) == Some(self.bundle.as_str())
            && app
                .accounts
                .get("apple")
                .map(String::as_str)
                .unwrap_or("default")
                == self.account
    }

    fn active_app(&self, epoch: u64) -> Outcome<apps::App> {
        network::current().allow(true)?;
        if protection::locked() || protection::epoch()? != epoch {
            return Err("vault_locked".into());
        }
        let index = clients::load(&clients::root()).ok_or(CHANGED)?;
        if index.current != self.client || !index.clients.iter().any(|c| c.id == self.client) {
            return Err(CHANGED.into());
        }
        let library = apps::load(&apps::default_path()).map_err(|_| CHANGED)?;
        if library.current.as_ref() != Some(&self.app) {
            return Err(CHANGED.into());
        }
        library
            .apps
            .into_iter()
            .find(|a| self.matches(a))
            .ok_or_else(|| CHANGED.into())
    }

    pub fn read(&self, vault: &dyn Vault, t: &dyn Transport) -> Outcome<Report> {
        let platform = match self.store.as_str() {
            "app_store" => "IOS",
            "mac_app_store" => "MAC_OS",
            _ => return Err(CHANGED.into()),
        };
        if self.client.is_empty()
            || !self
                .client
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        {
            return Err(CHANGED.into());
        }
        let _client = clients::enter(self.client.clone());
        let epoch = protection::epoch()?;
        let app = self.active_app(epoch)?;
        let bound = clients::app_vault(&app, &self.store, vault);
        let values = super::super::load(bound.as_ref(), "apple").map_err(|_| DENIED)?;
        let apple = Apple::new(values, platform);
        self.fetch(&apple, t, || self.active_app(epoch).map(|_| ()))
    }

    fn fetch(
        &self,
        apple: &Apple,
        t: &dyn Transport,
        guard: impl Fn() -> Outcome<()>,
    ) -> Outcome<Report> {
        guard()?;
        let (id, _) = apple.find_app(t, &self.bundle).map_err(public_error)?;
        if id.is_empty()
            || !id.bytes().all(|c| c.is_ascii_digit())
            || self.apple_id.as_ref().is_some_and(|v| v != &id)
        {
            return Err(CHANGED.into());
        }
        let get = |req| {
            guard()?;
            apple.get(t, req, "appAvailability").map_err(public_error)
        };
        let info = get(Request::get(format!("{API}/apps/{id}/appAvailabilityV2")))?;
        let data = &info["data"];
        if data["type"] != "appAvailabilities" {
            return Err(FAILED.into());
        }
        let availability_id = data["id"]
            .as_str()
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 256
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'='))
            })
            .ok_or(FAILED)?;
        let automatic = data["attributes"]["availableInNewTerritories"].as_bool();
        let url=format!("https://api.appstoreconnect.apple.com/v2/appAvailabilities/{availability_id}/territoryAvailabilities");
        let mut regions = BTreeMap::new();
        let mut total = None;
        let mut cursor = None;
        let mut seen = BTreeSet::new();
        for _ in 0..10 {
            let mut req = Request::get(url.clone())
                .query("include", "territory")
                .query("limit", "200");
            if let Some(c) = cursor.as_deref() {
                req = req.query("cursor", c);
            }
            let page = get(req)?;
            let rows = page["data"].as_array().ok_or(FAILED)?;
            if let Some(n) = page["meta"]["paging"]["total"].as_u64() {
                if total.replace(n).is_some_and(|prev| prev != n) {
                    return Err(FAILED.into());
                }
            }
            for item in rows {
                let row = region(item)?;
                if regions.insert(row.code.clone(), row).is_some() {
                    return Err(FAILED.into());
                }
            }
            if page["links"]["next"].is_null() {
                if total.is_some_and(|n| n != regions.len() as u64) {
                    return Err(FAILED.into());
                }
                guard()?;
                return Ok(Report {
                    automatic,
                    regions: regions.into_values().collect(),
                });
            }
            // Send authorization only to the fixed Apple endpoint. Rebuild
            // pagination with the cursor alone, never follow arbitrary links.
            let next = page["links"]["next"].as_str().ok_or(FAILED)?;
            let query = next
                .strip_prefix(&url)
                .and_then(|v| v.strip_prefix('?'))
                .ok_or(FAILED)?;
            let cursors: Vec<_> = url::form_urlencoded::parse(query.as_bytes())
                .filter(|(k, _)| k == "cursor")
                .collect();
            let [(_, value)] = cursors.as_slice() else {
                return Err(FAILED.into());
            };
            if rows.is_empty()
                || value.is_empty()
                || value.len() > 2048
                || !seen.insert(value.to_string())
            {
                return Err(FAILED.into());
            }
            cursor = Some(value.to_string());
        }
        Err(FAILED.into())
    }
}

fn region(item: &Value) -> Outcome<Region> {
    let territory = &item["relationships"]["territory"]["data"];
    if item["type"] != "territoryAvailabilities" || territory["type"] != "territories" {
        return Err(FAILED.into());
    }
    let code = territory["id"]
        .as_str()
        .filter(|s| (2..=3).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_uppercase()))
        .ok_or(FAILED)?;
    let attrs = &item["attributes"];
    let selected = attrs["available"].as_bool();
    let mut reasons = Vec::new();
    if !attrs["contentStatuses"].is_null() {
        for item in attrs["contentStatuses"].as_array().ok_or(FAILED)? {
            let value = item
                .as_str()
                .filter(|s| {
                    !s.is_empty()
                        && s.len() <= 96
                        && s.bytes()
                            .all(|b| b.is_ascii_uppercase() || b == b'_' || b.is_ascii_digit())
                })
                .ok_or(FAILED)?;
            reasons.push(value.to_owned());
        }
    }
    // 'available' is an availability setting. It alone cannot establish
    // that this app is downloadable, especially for unreleased apps.
    let state = match reasons.as_slice() {
        [s] if s == "AVAILABLE" && selected != Some(false) && attrs["preOrderEnabled"] != true => {
            "available"
        }
        [s] if s == "AVAILABLE_FOR_PREORDER" && selected != Some(false) => "preorder",
        [] if selected == Some(false) => "unavailable",
        [] if selected == Some(true) => "selected",
        _ if reasons.iter().any(|s| {
            s.starts_with("CANNOT_SELL")
                || s.starts_with("MISSING_")
                || s.starts_with("ICP_NUMBER_")
                || s.starts_with("TRADER_STATUS_")
                || s.starts_with("BRAZIL_")
                || s == "UNVERIFIED_GRN"
        }) =>
        {
            "blocked"
        }
        _ if reasons.iter().any(|s| {
            s.starts_with("PROCESSING_")
                || matches!(
                    s.as_str(),
                    "AVAILABLE_FOR_PREORDER_ON_DATE"
                        | "AVAILABLE_FOR_SALE_UNRELEASED_APP"
                        | "PREORDER_ON_UNRELEASED_APP"
                )
        }) =>
        {
            "pending"
        }
        _ => "unknown",
    };
    if matches!(state, "available" | "preorder") {
        reasons.clear();
    }
    let release_date = attrs["releaseDate"]
        .as_str()
        .filter(|s| s.len() == 10 && s.bytes().all(|c| c.is_ascii_digit() || c == b'-'))
        .map(String::from);
    Ok(Region {
        code: code.to_owned(),
        state,
        reasons,
        release_date,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        creds::Values,
        http::{Method, MockTransport},
    };
    use serde_json::json;

    fn example() -> (Target, Apple) {
        let app = Target {
            client: "default".into(),
            app: "demo".into(),
            store: "app_store".into(),
            bundle: "org.example.demo".into(),
            account: "default".into(),
            apple_id: Some("123".into()),
        };
        let keys = Values::from([
            ("issuer_id".into(), "issuer".into()),
            ("key_id".into(), "id".into()),
            ("key_file".into(), crate::adapters::jwt::tests::test_p8()),
        ]);
        (app, Apple::new(keys, "IOS"))
    }
    fn item(code: &str, selected: bool, statuses: Value) -> Value {
        json!({"type":"territoryAvailabilities","attributes":{"available":selected,"contentStatuses":statuses},
            "relationships":{"territory":{"data":{"type":"territories","id":code}}}})
    }
    const LIST:&str="https://api.appstoreconnect.apple.com/v2/appAvailabilities/opaque-id/territoryAvailabilities";
    fn mock(handle: impl Fn(&Request) -> Value + Send + Sync + 'static) -> MockTransport {
        MockTransport::new(move |req| {
            assert_eq!(req.method, Method::Get);
            let response = match req.url.as_str() {
                "https://api.appstoreconnect.apple.com/v1/apps" => {
                    assert_eq!(req.param("filter[bundleId]"), Some("org.example.demo"));
                    json!({"data":[{"type":"apps","id":"123","attributes":{"bundleId":"org.example.demo"}}]})
                }
                "https://api.appstoreconnect.apple.com/v1/apps/123/appAvailabilityV2" => {
                    json!({"data":{"id":"opaque-id","type":"appAvailabilities","attributes":{"availableInNewTerritories":false}}})
                }
                LIST => {
                    assert_eq!(req.param("include"), Some("territory"));
                    assert_eq!(req.param("limit"), Some("200"));
                    handle(req)
                }
                _ => panic!("Unexpected endpoint"),
            };
            MockTransport::ok(&response.to_string())
        })
    }

    #[test]
    fn selection_is_not_a_live_storefront() {
        for (selected, statuses, expected) in [
            (true, json!(["AVAILABLE"]), "available"),
            (true, json!([]), "selected"),
            (true, json!(["AVAILABLE_FOR_PREORDER"]), "preorder"),
            (false, json!([]), "unavailable"),
            (false, json!(["AVAILABLE"]), "unknown"),
            (
                true,
                json!(["AVAILABLE_FOR_SALE_UNRELEASED_APP"]),
                "pending",
            ),
            (true, json!(["PROCESSING_TO_AVAILABLE"]), "pending"),
            (true, json!(["AVAILABLE_FOR_PREORDER_ON_DATE"]), "pending"),
            (true, json!(["AVAILABLE", "ICP_NUMBER_MISSING"]), "blocked"),
            (true, json!(["TRADER_STATUS_NOT_PROVIDED"]), "blocked"),
            (true, json!(["AVAILABLE", "FUTURE_CODE"]), "unknown"),
        ] {
            assert_eq!(
                region(&item("USA", selected, statuses)).unwrap().state,
                expected
            );
        }
        assert!(region(&item("", true, json!([]))).is_err());
        assert!(region(&item("CAN", true, json!(["<invalid>"]))).is_err());
    }

    #[test]
    fn follows_the_availability_resource_and_only_the_apple_cursor() {
        let (target, apple) = example();
        let t = mock(|req| {
            let (row, next) = match req.param("cursor") {
                None => (
                    item("CHN", true, json!(["AVAILABLE"])),
                    Some(format!("{LIST}?limit=200&cursor=A%2BB%3D")),
                ),
                Some("A+B=") => (item("FRA", true, json!(["AVAILABLE_FOR_PREORDER"])), None),
                _ => panic!("Unexpected cursor"),
            };
            json!({"data":[row],"meta":{"paging":{"total":2}},"links":{"next":next}})
        });
        let r = target.fetch(&apple, &t, || Ok(())).unwrap();
        assert_eq!(r.automatic, Some(false));
        assert_eq!(r.regions.len(), 2);
        assert_eq!(r.regions[0].code, "CHN");
        assert_eq!(r.regions[1].state, "preorder");
    }

    #[test]
    fn rejects_wrong_app_session_changes_and_partial_reports() {
        let (mut target, apple) = example();
        target.apple_id = Some("999".into());
        let t = mock(|_| panic!("No territory lookup for a stale selection"));
        assert_eq!(target.fetch(&apple, &t, || Ok(())).unwrap_err(), CHANGED);
        target.apple_id = Some("123".into());
        let calls = std::cell::Cell::new(0);
        assert_eq!(
            target
                .fetch(&apple, &t, || {
                    calls.set(calls.get() + 1);
                    if calls.get() > 1 {
                        Err("vault_locked".into())
                    } else {
                        Ok(())
                    }
                })
                .unwrap_err(),
            "vault_locked"
        );
        let us = item("USA", true, json!(["AVAILABLE"]));
        for page in [
            json!({"data":[us,us]}),
            json!({"data":[us],"links":{"next":"https://example.invalid/?cursor=2"}}),
            json!({"data":[us],"meta":{"paging":{"total":2}}}),
            json!({"data":[us],"links":{"next":format!("{LIST}?cursor=loop")}}),
        ] {
            assert_eq!(
                target
                    .fetch(&apple, &mock(move |_| page.clone()), || Ok(()))
                    .unwrap_err(),
                FAILED
            );
        }
    }
    #[test]
    fn permission_errors_do_not_echo_the_response() {
        let (target, apple) = example();
        let transport = MockTransport::new(|_| {
            let mut r = MockTransport::ok(r#"{"errors":[{"detail":"not for display"}]}"#);
            r.status = 403;
            r
        });
        assert_eq!(
            target.fetch(&apple, &transport, || Ok(())).unwrap_err(),
            DENIED
        );
    }
}
