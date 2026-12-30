//! Amazon Appstore App Submission API.
//! Docs: https://developer.amazon.com/docs/app-submission-api/overview.html
//!
//! Auth: a security profile's client ID and secret (scope
//! `appstore::apps:readwrite`; Amazon offers no read-only scope, but this
//! adapter only reads). There is no call to list apps; the API takes the
//! App ID from the developer console, and per Amazon's spec may also accept
//! the package name. Amazon does not document the values of an edit's
//! `status`, so it is shown as-is and not mapped.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::*;
use crate::http::Request;

const API: &str = "https://developer.amazon.com/api/appstore/v1";

pub struct Amazon {
    v: Values,
    token: Mutex<Option<String>>,
}

fn ok(r: &Response, what: &str) -> Result<Value> {
    // An empty body means "nothing here" (e.g. no open edit).
    if (200..300).contains(&r.status) && r.text.trim().is_empty() {
        return Ok(Value::Null);
    }
    let j = json_of(r, what)?;
    if (200..300).contains(&r.status) {
        return Ok(j);
    }
    let code = str_of(&j["errorCode"])
        .or_else(|| str_of(&j["error"]))
        .unwrap_or_else(|| r.status.to_string());
    let msg = str_of(&j["message"])
        .or_else(|| str_of(&j["error_description"]))
        .unwrap_or_default();
    let e = StoreError::api(code, format!("{what}: {msg}"));
    Err(match r.status {
        401 | 403 => auth_failed(e),
        404 => e.with_kind(ErrorKind::AppNotFound),
        _ => e,
    })
}

impl Amazon {
    pub fn new(v: Values) -> Self {
        Amazon {
            v,
            token: Mutex::new(None),
        }
    }

    fn auth(&self, t: &dyn Transport) -> Result<String> {
        if let Some(tok) = self.token.lock().unwrap().clone() {
            return Ok(tok);
        }
        let req = Request::post("https://api.amazon.com/auth/o2/token").form(vec![
            ("grant_type".into(), "client_credentials".into()),
            ("client_id".into(), self.v["client_id"].clone()),
            ("client_secret".into(), self.v["client_secret"].clone()),
            ("scope".into(), "appstore::apps:readwrite".into()),
        ]);
        let j = ok(&send(t, &req)?, "token").map_err(auth_failed)?;
        let tok = str_of(&j["access_token"])
            .ok_or_else(|| StoreError::new(ErrorKind::AuthFailed, "token: no access_token"))?;
        *self.token.lock().unwrap() = Some(tok.clone());
        Ok(tok)
    }

    fn get(&self, t: &dyn Transport, url: String, what: &str) -> Result<Value> {
        let tok = self.auth(t)?;
        let req = Request::get(url).header("Authorization", &format!("Bearer {tok}"));
        ok(&send(t, &req)?, what)
    }

    fn get_with_etag(&self, t: &dyn Transport, url: String, what: &str) -> Result<(Value, Option<String>)> {
        let tok = self.auth(t)?;
        let req = Request::get(url).header("Authorization", &format!("Bearer {tok}"));
        let r = send(t, &req)?;
        let etag = r.header("etag").map(str::to_string);
        let j = ok(&r, what)?;
        Ok((j, etag))
    }

    fn ensure_edit(&self, t: &dyn Transport, app_id: &str) -> Result<(String, Option<String>)> {
        let (edit, etag) = self.get_with_etag(t, format!("{API}/applications/{app_id}/edits"), "edits")?;
        if let Some(id) = str_of(&edit["id"]) {
            return Ok((id, etag));
        }
        let tok = self.auth(t)?;
        let req = Request::post(format!("{API}/applications/{app_id}/edits"))
            .header("Authorization", &format!("Bearer {tok}"));
        let r = send(t, &req)?;
        let etag2 = r.header("etag").map(str::to_string);
        let j = ok(&r, "create edit")?;
        let id = str_of(&j["id"])
            .ok_or_else(|| StoreError::api("no_edit", "create edit: missing edit id"))?;
        Ok((id, etag2))
    }
}

impl Adapter for Amazon {
    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        self.auth(t)?;
        Ok(Verified::Online)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let app_id = store_app_id.unwrap_or(package);
        let edit = self
            .get(t, format!("{API}/applications/{app_id}/edits"), "edits")
            .map_err(|e| {
                if e.kind == ErrorKind::AppNotFound {
                    StoreError::new(ErrorKind::AppNotFound, app_id)
                } else {
                    e
                }
            })?;
        let mut s = RemoteState {
            app_id: Some(app_id.to_string()),
            ..Default::default()
        };
        let Some(edit_id) = str_of(&edit["id"]) else {
            s.raw_status = "no open edit".into();
            return Ok(s);
        };
        s.raw_status = str_of(&edit["status"]).unwrap_or_default();
        if let Ok(apks) = self.get(
            t,
            format!("{API}/applications/{app_id}/edits/{edit_id}/apks"),
            "apks",
        ) {
            s.version_code = apks
                .as_array()
                .and_then(|a| a.iter().filter_map(|x| int_of(&x["versionCode"])).max());
        }
        Ok(s)
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let (edit_id, _) = self.ensure_edit(t, package)?;
        let j = self.get(
            t,
            format!("{API}/applications/{package}/edits/{edit_id}/listings"),
            "listings",
        )?;
        let mut out = crate::metadata::Listing::new();
        if let Some(obj) = j["listings"].as_object().or_else(|| j.as_object()) {
            for (lang, val) in obj {
                if !val.is_object() {
                    continue;
                }
                let txt = crate::metadata::Text {
                    name: str_of(&val["title"]),
                    short_description: str_of(&val["shortDescription"]),
                    description: str_of(&val["fullDescription"]),
                    release_notes: str_of(&val["recentChanges"]),
                };
                if !txt.is_empty() {
                    out.insert(lang.clone(), txt);
                }
            }
        }
        Ok(out)
    }

    fn listing_calls(&self, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        let mut out = vec![];
        for lang in listing.keys() {
            out.push(
                PlannedCall::new(
                    "notes",
                    "PUT",
                    format!("{API}/applications/{{appId}}/edits/{{editId}}/listings/{lang}"),
                )
                .param("language", lang),
            );
        }
        Ok(out)
    }

    fn put_listing(&self, t: &dyn Transport, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
        let (edit_id, _) = self.ensure_edit(t, package)?;
        let tok = self.auth(t)?;
        for (lang, txt) in listing {
            let url = format!("{API}/applications/{package}/edits/{edit_id}/listings/{lang}");
            let (cur, etag) = self.get_with_etag(t, url.clone(), "get listing").unwrap_or((json!({}), None));
            let mut body = if cur.is_object() { cur } else { json!({}) };
            body["language"] = json!(lang);
            if let Some(v) = &txt.name {
                body["title"] = json!(v);
            }
            if let Some(v) = &txt.short_description {
                body["shortDescription"] = json!(v);
            }
            if let Some(v) = &txt.description {
                body["fullDescription"] = json!(v);
            }
            if let Some(v) = &txt.release_notes {
                body["recentChanges"] = json!(v);
            }
            let mut req = Request::with_method(crate::http::Method::Put, url)
                .header("Authorization", &format!("Bearer {tok}"))
                .header("Content-Type", "application/json")
                .json(body);
            if let Some(e) = etag {
                req = req.header("If-Match", &e);
            }
            ok(&send(t, &req)?, "put listing")?;
        }
        Ok(())
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let target = input.store_app_id.as_deref().unwrap_or(&info.package);
        let mut calls = vec![
            PlannedCall::new("edit", "POST", format!("{API}/applications/{}/edits", target)),
            PlannedCall::new(
                "upload",
                "PUT",
                format!("{API}/applications/{}/edits/{{editId}}/apks/replace", target),
            )
            .param("file", format!("{} ({} bytes)", info.file_name, info.size)),
        ];
        if !input.notes.is_empty() {
            calls.push(
                PlannedCall::new(
                    "notes",
                    "PUT",
                    format!("{API}/applications/{}/edits/{{editId}}/listings/en-US", target),
                )
                .param("recentChanges", &input.notes),
            );
        }
        calls.push(PlannedCall::new(
            "submit",
            "POST",
            format!("{API}/applications/{}/edits/{{editId}}/commit", target),
        ));
        Ok(calls)
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut Vec<String>,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let tok = self.auth(t).map_err(|e| ("auth".into(), e))?;
        done.push("auth".into());
        let app_id = input.store_app_id.as_deref().unwrap_or(&info.package);
        let (edit_id, edit_etag) = self.ensure_edit(t, app_id).map_err(|e| ("edit".into(), e))?;
        done.push("edit".into());

        let apks = self
            .get(t, format!("{API}/applications/{app_id}/edits/{edit_id}/apks"), "apks")
            .unwrap_or_else(|_| json!([]));
        let existing_apk_id = apks.as_array().and_then(|a| a.first()).and_then(|x| str_of(&x["id"]));
        if let Some(apk_id) = existing_apk_id {
            let apk_url = format!("{API}/applications/{app_id}/edits/{edit_id}/apks/{apk_id}");
            let (_, apk_etag) = self.get_with_etag(t, apk_url.clone(), "get apk").unwrap_or((json!({}), None));
            let mut ureq = Request::with_method(crate::http::Method::Put, format!("{apk_url}/replace"))
                .header("Authorization", &format!("Bearer {tok}"))
                .header("Content-Type", "application/vnd.android.package-archive")
                .header("fileName", &info.file_name);
            if let Some(e) = apk_etag {
                ureq = ureq.header("If-Match", &e);
            }
            ureq.body = crate::http::Body::File(input.package_path.clone());
            ok(&send(t, &ureq).map_err(|e| ("upload".into(), e))?, "replace apk")
                .map_err(|e| ("upload".into(), e))?;
        } else {
            let mut ureq = Request::post(format!("{API}/applications/{app_id}/edits/{edit_id}/apks/upload"))
                .header("Authorization", &format!("Bearer {tok}"))
                .header("Content-Type", "application/vnd.android.package-archive")
                .header("fileName", &info.file_name);
            ureq.body = crate::http::Body::File(input.package_path.clone());
            ok(&send(t, &ureq).map_err(|e| ("upload".into(), e))?, "upload apk")
                .map_err(|e| ("upload".into(), e))?;
        }
        done.push("upload".into());

        if !input.notes.is_empty() {
            let mut m = crate::metadata::Listing::new();
            m.insert(
                "en-US".into(),
                crate::metadata::Text {
                    release_notes: Some(input.notes.clone()),
                    ..Default::default()
                },
            );
            let _ = self.put_listing(t, app_id, &m);
            done.push("notes".into());
        }

        let mut creq = Request::post(format!("{API}/applications/{app_id}/edits/{edit_id}/commit"))
            .header("Authorization", &format!("Bearer {tok}"));
        if let Some(e) = edit_etag {
            creq = creq.header("If-Match", &e);
        }
        ok(&send(t, &creq).map_err(|e| ("submit".into(), e))?, "commit edit")
            .map_err(|e| ("submit".into(), e))?;
        done.push("submit".into());
        Ok(Some(edit_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn creds() -> crate::creds::MemoryVault {
        testutil::vault(
            "amazon",
            &[("client_id", "amzn1.application-oa2-client.x"), ("client_secret", "mock")],
        )
    }

    #[test]
    fn open_edit_shown_raw() {
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/auth/o2/token") {
                assert_eq!(req.param("scope"), Some("appstore::apps:readwrite"));
                r#"{"access_token":"tok","token_type":"bearer","expires_in":3600}"#
            } else if req
                .url
                .ends_with("/applications/amzn1.devportal.mobileapp.abc/edits")
            {
                r#"{"id":"amzn1.devportal.apprelease.1","status":"IN_PROGRESS"}"#
            } else {
                assert!(req
                    .url
                    .ends_with("/edits/amzn1.devportal.apprelease.1/apks"));
                r#"[{"id":"M1","name":"app.apk","versionCode":180}]"#
            })
        });
        let s = super::super::query_with(
            &creds(),
            &t,
            "amazon",
            "com.example.app",
            Some("amzn1.devportal.mobileapp.abc"),
        )
        .unwrap();
        assert_eq!(s.raw_status, "IN_PROGRESS");
        assert_eq!(s.status, None, "Amazon's status values are undocumented");
        assert_eq!(s.version_code, Some(180));
    }

    #[test]
    fn no_open_edit() {
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/token") {
                r#"{"access_token":"tok"}"#
            } else {
                ""
            })
        });
        let s = query(&creds(), &t, "amazon", "com.example.app").unwrap();
        assert_eq!(s.raw_status, "no open edit");
    }

    #[test]
    fn preview_and_execute_use_store_id() {
        let adapter = Amazon::new(creds().load("amazon").unwrap().unwrap());
        let info = PackageInfo {
            package: "com.example.demo".into(),
            ..Default::default()
        };
        let input = ReleaseInput {
            store_app_id: Some("app-id-demo".into()),
            ..Default::default()
        };
        let calls = adapter.release_calls(&info, &input).unwrap();
        assert!(calls.iter().all(|c| c.endpoint.contains("/applications/app-id-demo/")));
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/auth/o2/token") {
                return MockTransport::ok(r#"{"access_token":"tok"}"#);
            }
            assert!(req.url.contains("/applications/app-id-demo/"));
            crate::http::Response {
                status: 403,
                text: "{}".into(),
                headers: vec![],
            }
        });
        assert!(adapter.release(&t, &info, &input, &mut vec![]).is_err());
        assert!(t.requests.lock().unwrap().len() > 1);
    }
}
