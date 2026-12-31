//! RuStore Public API.
//! Docs: https://www.rustore.ru/help/work-with-rustore-api/api-authorization-token
//!
//! Auth: the key ID and private key from RuStore Console sign
//! `keyId + timestamp` (SHA512withRSA); the returned token goes in the
//! `Public-Token` header and lasts 15 minutes.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::jwt::rsa_sha512_b64;
use super::sign::unix_millis;
use super::*;
use crate::http::Request;

const API: &str = "https://public-api-m.rustore.ru";

pub struct RuStore {
    v: Values,
    token: Mutex<Option<String>>,
}

pub fn map_status(s: &str) -> Status {
    use Status::*;
    match s {
        "ACTIVE" | "PARTIAL_ACTIVE" => Live,
        "READY_FOR_PUBLICATION" => Pending,
        "MODERATION" | "TAKEN_FOR_MODERATION" | "AUTO_CHECK" => InReview,
        "REJECTED_BY_MODERATOR" | "AUTO_CHECK_FAILED" | "REJECTED_BY_SECURITY" => Rejected,
        "DRAFT" | "DELETED_DRAFT" => Draft,
        "PREVIOUS_ACTIVE" | "ARCHIVED" => Withdrawn,
        _ => Unknown,
    }
}

/// ISO 8601 in UTC with milliseconds, e.g. `2024-06-18T08:49:08.290+00:00`.
pub fn iso_utc(millis: u128) -> String {
    let secs = (millis / 1000) as i64;
    let ms = millis % 1000;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{ms:03}+00:00",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    if (200..300).contains(&r.status) && j["code"].as_str() == Some("OK") {
        return Ok(j["body"].clone());
    }
    let code = str_of(&j["code"]).unwrap_or_else(|| r.status.to_string());
    let msg = str_of(&j["message"]).unwrap_or_default();
    let e = StoreError::api(code, format!("{what}: {msg}"));
    Err(match r.status {
        401 | 403 => auth_failed(e),
        _ => e,
    })
}

impl RuStore {
    pub fn new(v: Values) -> Self {
        RuStore {
            v,
            token: Mutex::new(None),
        }
    }

    fn auth(&self, t: &dyn Transport) -> Result<String> {
        if let Some(tok) = self.token.lock().unwrap().clone() {
            return Ok(tok);
        }
        let key_id = &self.v["key_id"];
        let ts = iso_utc(unix_millis());
        let signature = rsa_sha512_b64(&format!("{key_id}{ts}"), &self.v["private_key"])?;
        let req = Request::post(format!("{API}/public/auth/"))
            .json(json!({"keyId": key_id, "timestamp": ts, "signature": signature}));
        let body = ok(&send(t, &req)?, "auth").map_err(auth_failed)?;
        let tok = str_of(&body["jwe"])
            .ok_or_else(|| StoreError::new(ErrorKind::AuthFailed, "auth: no token in response"))?;
        *self.token.lock().unwrap() = Some(tok.clone());
        Ok(tok)
    }
}

impl Adapter for RuStore {
    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        self.auth(t)?;
        Ok(Verified::Online)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let tok = self.auth(t)?;
        let req = Request::get(format!("{API}/public/v1/application/{package}/version"))
            .header("Public-Token", &tok)
            .query("filterTestingType", "RELEASE")
            .query("page", "0")
            .query("size", "20");
        let r = send(t, &req)?;
        if r.status == 404 {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        }
        let body = ok(&r, "version")?;
        let versions = body["content"].as_array().cloned().unwrap_or_default();
        let Some(v) = versions
            .iter()
            .filter(|v| v["versionStatus"].as_str() != Some("DELETED_DRAFT"))
            .max_by_key(|v| int_of(&v["versionCode"]).unwrap_or(0))
        else {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        };
        let raw = str_of(&v["versionStatus"]).unwrap_or_default();
        Ok(RemoteState {
            app_id: None,
            app_name: str_of(&v["appName"]),
            version_name: str_of(&v["versionName"]),
            version_code: int_of(&v["versionCode"]),
            status: (!raw.is_empty()).then(|| map_status(&raw)),
            raw_status: raw,
            reason: None,
            ..Default::default()
        })
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let mut draft = PlannedCall::new(
            "draft",
            "POST",
            format!("{API}/public/v1/application/{}/version", info.package),
        );
        if !input.notes.trim().is_empty() {
            draft = draft.param("whatsNew", &input.notes);
        }
        if let Some(mi) = input.review_info.combined_text(180) {
            draft = draft.param("moderInfo", mi);
        }
        Ok(vec![
            draft,
            PlannedCall::new(
                "upload",
                "POST",
                format!("{API}/public/v1/application/{}/version/{{versionId}}/apk", info.package),
            )
            .file(info),
            PlannedCall::new(
                "submit",
                "POST",
                format!("{API}/public/v1/application/{}/version/{{versionId}}/commit", info.package),
            ),
        ])
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let tok = self.auth(t).map_err(at("auth"))?;
        let mut body = serde_json::Map::new();
        if !input.notes.trim().is_empty() {
            body.insert("whatsNew".into(), json!(input.notes));
        }
        if let Some(mi) = input.review_info.combined_text(180) {
            body.insert("moderInfo".into(), json!(mi));
        }
        let draft_req = Request::post(format!("{API}/public/v1/application/{}/version", info.package))
            .header("Public-Token", &tok)
            .json(Value::Object(body));
        let d = ok(&send(t, &draft_req).map_err(at("draft"))?, "create version").map_err(at("draft"))?;
        // ok() already extracted the response body. Only accept a positive numeric id.
        let version_id = int_of(&d)
            .or_else(|| int_of(&d["versionId"]))
            .filter(|id| *id > 0)
            .ok_or_else(|| ("draft".into(), StoreError::api("no_version_id", "create version: no versionId")))?;
        done.complete("draft")?;

        let up_req = Request::post(format!(
            "{API}/public/v1/application/{}/version/{version_id}/apk",
            info.package
        ))
        .header("Public-Token", &tok)
        .query("servicesType", "Unknown")
        .query("isMainApk", "true")
        .multipart(vec![crate::http::Part::file(
            "file",
            std::path::Path::new(&info.path),
            "application/vnd.android.package-archive",
        )]);
        ok(&send(t, &up_req).map_err(at("upload"))?, "upload apk").map_err(at("upload"))?;
        done.complete("upload")?;

        let commit_req = Request::post(format!(
            "{API}/public/v1/application/{}/version/{version_id}/commit",
            info.package
        ))
        .header("Public-Token", &tok)
        .query("priorityUpdate", "0");
        ok(&send(t, &commit_req).map_err(at("submit"))?, "commit version").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(Some(version_id.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn creds() -> crate::creds::MemoryVault {
        let pem = super::super::jwt::tests::test_rsa_pem();
        let bare: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
        testutil::vault("rustore", &[("key_id", "1234567"), ("private_key", &bare)])
    }

    #[test]
    fn newest_version_in_moderation() {
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/public/auth/") {
                let crate::http::Body::Json(b) = &req.body else {
                    panic!()
                };
                assert_eq!(b["keyId"], "1234567");
                assert!(b["timestamp"].as_str().unwrap().ends_with("+00:00"));
                assert!(!b["signature"].as_str().unwrap().is_empty());
                return MockTransport::ok(
                    r#"{"code":"OK","message":null,"body":{"jwe":"tok","ttl":900}}"#,
                );
            }
            assert!(req
                .headers
                .iter()
                .any(|(k, v)| k == "Public-Token" && v == "tok"));
            MockTransport::ok(
                r#"{"code":"OK","body":{"content":[
                  {"versionId":1,"appName":"Ledger","versionName":"1.7.2","versionCode":172,"versionStatus":"ACTIVE"},
                  {"versionId":2,"appName":"Ledger","versionName":"1.8.0","versionCode":180,"versionStatus":"MODERATION"}]}}"#,
            )
        });
        let s = query(&creds(), &t, "rustore", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::InReview));
        assert_eq!(s.version_code, Some(180));
    }

    #[test]
    fn bad_signature() {
        let t = MockTransport::new(|_| Response {
            status: 400,
            text: r#"{"code":"ERROR","message":"Signature encode error"}"#.into(),
            headers: vec![],
        });
        let e = verify(&creds(), &t, "rustore").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AuthFailed);
    }

    #[test]
    fn iso_format() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00.000+00:00");
        assert_eq!(iso_utc(1_718_700_548_290), "2024-06-18T08:49:08.290+00:00");
        assert_eq!(iso_utc(951_782_400_000), "2000-02-29T00:00:00.000+00:00");
    }

    #[test]
    fn lost_commit_reply_does_not_retry() {
        let t=MockTransport::new(|req|{
            if req.url.ends_with("/public/auth/"){return MockTransport::ok(r#"{"code":"OK","body":{"jwe":"demo","ttl":900}}"#)}
            if req.url.ends_with("/version"){return MockTransport::ok(r#"{"code":"OK","body":30}"#)}
            MockTransport::ok(r#"{"code":"OK"}"#)
        });
        let v=creds();
        let info=testutil::package("example.apk","org.example.app",22);
        let input=testutil::input("rustore","test");
        super::super::release(&v,&t,"rustore",&info,&input,&mut vec![]).unwrap();
        t.lose_final_reply(|wire,progress|super::super::release(&v,wire,"rustore",&info,&input,progress));
    }

}
