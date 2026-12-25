//! Tencent MyApp (应用宝) developer publishing API.
//!
//! Unverified: Tencent's own documentation sits behind the developer
//! console (管理中心 → 账户管理 → API发布接口). The endpoints, signing and
//! fields here follow how existing open-source tools call it, and must be
//! confirmed with a real account before upload/submit is built on them.
//!
//! Every call is a form POST signed with HMAC-SHA256 over the sorted
//! parameters (key = access_secret). Apps are addressed by package name
//! plus Tencent's own app ID.

use serde_json::Value;

use super::sign::{hmac_sorted, unix_secs};
use super::*;
use crate::http::Request;

const API: &str = "https://p.open.qq.com/open_file/developer_api";

pub struct Tencent {
    v: Values,
}

/// `audit_status` of the latest update: 1 in review, 2 rejected,
/// 3 approved, 8 withdrawn by the developer.
pub fn map_audit(n: i64) -> (&'static str, Status) {
    match n {
        1 => ("更新审核中", Status::InReview),
        2 => ("更新审核不通过", Status::Rejected),
        3 => ("更新审核通过", Status::Live),
        8 => ("开发者已撤回更新，线上仍是旧版本", Status::Live),
        _ => ("", Status::Unknown),
    }
}

impl Tencent {
    pub fn new(v: Values) -> Self {
        Tencent { v }
    }

    fn call(&self, t: &dyn Transport, path: &str, params: &[(&str, &str)]) -> Result<Value> {
        let mut p: Vec<(String, String)> = params
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        p.push(("user_id".into(), self.v["user_id"].clone()));
        p.push(("timestamp".into(), unix_secs().to_string()));
        let sign = hmac_sorted(&p, "sign", &self.v["access_secret"]);
        p.push(("sign".into(), sign));
        let r = send(t, &Request::post(format!("{API}{path}")).form(p))?;
        let j = json_of(&r, path)?;
        if r.status == 200 && j["ret"].as_i64() == Some(0) {
            return Ok(j);
        }
        let code = str_of(&j["ret"]).unwrap_or_else(|| r.status.to_string());
        let msg = str_of(&j["msg"]).unwrap_or_default();
        Err(StoreError::api(code, format!("{path}: {msg}")))
    }
}

impl Adapter for Tencent {
    /// No documented call checks credentials alone.
    fn verify(&self, _t: &dyn Transport) -> Result<Verified> {
        Ok(Verified::LocalOnly)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let Some(app_id) = store_app_id else {
            return Err(StoreError::new(
                ErrorKind::NoPackage,
                "tencent: 应用宝 app ID is not set for this app",
            ));
        };
        let params = [("pkg_name", package), ("app_id", app_id)];
        let d = self.call(t, "/query_app_detail", &params)?;
        let d = if d["data"].is_object() {
            &d["data"]
        } else {
            &d
        };
        let icon_url = str_of(&d["IconUrl"]).or_else(|| str_of(&d["icon_url"]));
        let screenshots: Vec<String> = d["Snapshots"]
            .as_array()
            .or_else(|| d["snapshots"].as_array())
            .or_else(|| d["screenshots"].as_array())
            .into_iter()
            .flatten()
            .filter_map(|x| str_of(x).or_else(|| str_of(&x["url"])))
            .collect();
        let detail = StoreDetail {
            icon_url,
            screenshots,
            description: str_of(&d["Description"]).or_else(|| str_of(&d["description"])),
            release_notes: str_of(&d["NewFeature"]).or_else(|| str_of(&d["new_feature"])),
            ..Default::default()
        };
        let has_detail = detail.icon_url.is_some()
            || !detail.screenshots.is_empty()
            || detail.description.is_some()
            || detail.release_notes.is_some();
        let mut s = RemoteState {
            app_id: Some(app_id.to_string()),
            app_name: str_of(&d["AppName"]).or_else(|| str_of(&d["app_name"])),
            version_name: str_of(&d["VersionName"]).or_else(|| str_of(&d["version_name"])),
            version_code: int_of(&d["VersionCode"]).or_else(|| int_of(&d["version_code"])),
            status: Some(Status::Live),
            raw_status: "已上架".into(),
            detail: has_detail.then_some(detail),
            ..Default::default()
        };
        // The update status call fails when there has never been an update;
        // the live version above still stands then.
        if let Ok(u) = self.call(t, "/query_app_update_status", &params) {
            let u = if u["data"].is_object() {
                &u["data"]
            } else {
                &u
            };
            if let Some(n) = int_of(&u["audit_status"]) {
                let (text, st) = map_audit(n);
                s.status = Some(st);
                // The detail call always reports the live version.
                s.shelf_version_name = s.version_name.clone();
                s.shelf_version_code = s.version_code;
                s.raw_status = if text.is_empty() {
                    format!("audit_status={n}")
                } else {
                    text.to_string()
                };
                if st == Status::Rejected {
                    s.reason = str_of(&u["audit_reason"]);
                }
            }
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn creds() -> crate::creds::MemoryVault {
        testutil::vault(
            "tencent",
            &[("user_id", "10001"), ("access_secret", "secret-123456")],
        )
    }

    #[test]
    fn rejected_update_keeps_live_version() {
        let t = MockTransport::new(|req| {
            assert_eq!(req.param("user_id"), Some("10001"));
            assert_eq!(req.param("app_id"), Some("1101234567"));
            assert_eq!(req.param("sign").map(str::len), Some(64));
            MockTransport::ok(if req.url.ends_with("/query_app_detail") {
                r#"{"ret":0,"msg":"ok","VersionName":"1.7.2","VersionCode":172}"#
            } else {
                r#"{"ret":0,"msg":"ok","audit_status":2,"audit_reason":"截图与应用不符"}"#
            })
        });
        let s = super::super::query_with(
            &creds(),
            &t,
            "tencent",
            "com.example.app",
            Some("1101234567"),
        )
        .unwrap();
        assert_eq!(s.status, Some(Status::Rejected));
        assert_eq!(s.version_code, Some(172));
        assert_eq!(s.reason.as_deref(), Some("截图与应用不符"));
    }

    #[test]
    fn needs_app_id() {
        let t = MockTransport::new(|_| MockTransport::ok("{}"));
        let e = query(&creds(), &t, "tencent", "com.example.app").unwrap_err();
        assert_eq!(e.kind, ErrorKind::NoPackage);
        assert!(t.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn api_error() {
        let t = MockTransport::new(|_| MockTransport::ok(r#"{"ret":1001,"msg":"sign error"}"#));
        let e = super::super::query_with(&creds(), &t, "tencent", "com.example.app", Some("1"))
            .unwrap_err();
        assert_eq!(e.code.as_deref(), Some("1001"));
    }
}
