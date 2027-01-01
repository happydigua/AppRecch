//! Amazon Appstore App Submission API.
//! Docs: https://developer.amazon.com/docs/app-submission-api/overview.html
//!
//! Auth: a security profile's client ID and secret (scope
//! `appstore::apps:readwrite`). Only an explicitly confirmed release may
//! create an edit. There is no call to list apps. The API takes the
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

    fn write_listing(
        &self, t: &dyn Transport, package: &str, edit_id: &str, listing: &crate::metadata::Listing,
    ) -> Result<()> {
        let tok = self.auth(t)?;
        for (lang, txt) in listing {
            let url = format!("{API}/applications/{package}/edits/{edit_id}/listings/{lang}");
            let (mut body, etag) = match self.get_with_etag(t, url.clone(), "get listing") {
                Ok((current, tag)) if current.is_object() => (current, tag),
                Ok(_) => return Err(StoreError::api("invalid_listing", "Cannot verify current Amazon listing")),
                Err(e) if e.kind == ErrorKind::AppNotFound => (json!({}), None),
                Err(e) => return Err(e),
            };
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

    fn existing_edit(&self, t: &dyn Transport, app_id: &str) -> Result<String> {
        let edit = self.get(t, format!("{API}/applications/{app_id}/edits"), "edits")?;
        str_of(&edit["id"]).filter(|id| !id.trim().is_empty()).ok_or_else(|| {
            StoreError::api("no_open_edit", "Open an Amazon edit in the console before comparing listing text")
        })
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
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let edit = self.get(t, format!("{API}/applications/{package}/edits"), "edits")?;
        let open = str_of(&edit["id"]);
        Ok(Current {
            blocked: open.is_some().then(|| {
                Msg::new(
                    "亚马逊后台已有一个打开的编辑（可能含新版本）。请先在后台提交或删除它",
                    "Amazon already has an open edit, which may hold a new version. Submit or delete it in the console first",
                )
            }),
            snapshot: format!("{open:?}"),
            ..Default::default()
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let mut c = PlannedCall::new("listing", "PUT", format!("{API}/applications/{{appId}}/edits/{{editId}}/listings/{}", up.lang));
        for (k, v) in [("title", &up.changed.name), ("shortDescription", &up.changed.short_description), ("fullDescription", &up.changed.description), ("recentChanges", &up.changed.release_notes)] {
            if let Some(v) = v {
                c = c.param(k, v);
            }
        }
        Ok(vec![
            PlannedCall::new("edit", "POST", format!("{API}/applications/{{appId}}/edits")),
            c,
            PlannedCall::new("submit", "POST", format!("{API}/applications/{{appId}}/edits/{{editId}}/commit")),
        ])
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let tok = self.auth(t).map_err(at("check"))?;
        let bearer = format!("Bearer {tok}");
        let base = format!("{API}/applications/{package}/edits");
        let open = self.get(t, base.clone(), "edits").map_err(at("check"))?;
        if str_of(&open["id"]).is_some() {
            return Err(("check".into(), StoreError::api("edit_open", "Amazon already has an open edit; submit or delete it in the console first")));
        }
        let j = ok(&send(t, &Request::post(base.clone()).header("Authorization", &bearer)).map_err(at("edit"))?, "create edit").map_err(at("edit"))?;
        let edit_id = str_of(&j["id"]).ok_or_else(|| ("edit".to_string(), StoreError::api("no_edit", "create edit: missing edit id")))?;
        // Writes change the edit's ETag, so commit and delete read it again.
        let etag = || self.get_with_etag(t, base.clone(), "edits").map(|(_, tag)| tag);
        let r = (|| {
            done.complete("edit")?;
            let have = self.get(t, format!("{base}/{edit_id}/listings"), "listings").map_err(at("listing"))?;
            let have = have["listings"].as_object().or_else(|| have.as_object()).cloned().unwrap_or_default();
            let Some(lang) = have.keys().find(|k| k.eq_ignore_ascii_case(&up.lang)) else {
                return Err(("listing".into(), StoreError::api("no_language", format!("Amazon has no {} listing (available: {})", up.lang, have.keys().cloned().collect::<Vec<_>>().join(", ")))));
            };
            let listing = crate::metadata::Listing::from([(lang.clone(), up.changed.clone())]);
            self.write_listing(t, package, &edit_id, &listing).map_err(at("listing"))?;
            done.complete("listing")?;
            let mut req = Request::post(format!("{base}/{edit_id}/commit")).header("Authorization", &bearer);
            if let Some(tag) = etag().map_err(at("check"))? {
                req = req.header("If-Match", &tag);
            }
            ok(&send(t, &req).map_err(at("submit"))?, "commit edit").map_err(at("submit"))?;
            done.complete("submit")
        })();
        if let Err((step, mut e)) = r {
            if step != "submit" {
                let mut del = Request::with_method(crate::http::Method::Delete, format!("{base}/{edit_id}")).header("Authorization", &bearer);
                if let Ok(Some(tag)) = etag() {
                    del = del.header("If-Match", &tag);
                }
                if !send(t, &del).is_ok_and(|r| (200..300).contains(&r.status)) {
                    e.detail.push_str(" (the new Amazon edit could not be removed; delete it in the console)");
                }
            }
            return Err((step, e));
        }
        Ok(Some(edit_id))
    }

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
        let edit_id = self.existing_edit(t, package)?;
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
        let edit_id = self.existing_edit(t, package)?;
        self.write_listing(t, package, &edit_id, listing)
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
                    format!("{API}/applications/{}/edits/{{editId}}/listings/{}", target,input.language()),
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
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let tok = self.auth(t).map_err(|e| ("auth".into(), e))?;
        done.complete("auth")?;
        let app_id = input.store_app_id.as_deref().unwrap_or(&info.package);
        let (edit_id, edit_etag) = self.ensure_edit(t, app_id).map_err(|e| ("edit".into(), e))?;
        done.complete("edit")?;

        let apks = self
            .get(t, format!("{API}/applications/{app_id}/edits/{edit_id}/apks"), "apks")
            .map_err(at("check"))?;
        let existing_apk_id = match apks.as_array().map(Vec::as_slice) {
            Some([]) => None,
            Some([apk]) => Some(str_of(&apk["id"]).filter(|id| !id.trim().is_empty())
                .ok_or_else(|| ("check".into(), StoreError::api("no_apk_id", "Amazon APK identifier missing")))?),
            _ => return Err(("check".into(), StoreError::api("ambiguous_apks", "Check Amazon APK selection in the console"))),
        };
        if let Some(apk_id) = existing_apk_id {
            let apk_url = format!("{API}/applications/{app_id}/edits/{edit_id}/apks/{apk_id}");
            let (_, apk_etag) = self.get_with_etag(t, apk_url.clone(), "get apk").map_err(at("check"))?;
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
        done.complete("upload")?;

        if !input.notes.is_empty() {
            let mut m = crate::metadata::Listing::new();
            m.insert(
                input.language().into(),
                crate::metadata::Text {
                    release_notes: Some(input.notes.clone()),
                    ..Default::default()
                },
            );
            self.write_listing(t, app_id, &edit_id, &m).map_err(at("notes"))?;
            done.complete("notes")?;
        }

        let mut creq = Request::post(format!("{API}/applications/{app_id}/edits/{edit_id}/commit"))
            .header("Authorization", &format!("Bearer {tok}"));
        if let Some(e) = edit_etag {
            creq = creq.header("If-Match", &e);
        }
        ok(&send(t, &creq).map_err(|e| ("submit".into(), e))?, "commit edit")
            .map_err(|e| ("submit".into(), e))?;
        done.complete("submit")?;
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
    fn listing_reads_use_the_amazon_id_and_never_create_an_edit() {
        let app = crate::apps::App {
            android_package: "org.example.app".into(),
            store_ids: [("amazon".into(), "store-id".into())].into(),
            ..Default::default()
        };
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/token") {
                return MockTransport::ok(r#"{"access_token":"mock"}"#);
            }
            assert!(req.url.ends_with("/applications/store-id/edits"));
            assert_eq!(req.method, crate::http::Method::Get);
            MockTransport::ok("")
        });
        let err = crate::metadata::pull(&creds(), &t, &app, "amazon", false).unwrap_err();
        assert_eq!(err.code.as_deref(), Some("no_open_edit"));
        assert_eq!(t.requests.lock().unwrap().len(), 2);
    }

    #[test]
    fn failed_listing_read_never_writes_an_empty_replacement() {
        let adapter = Amazon::new(creds().load("amazon").unwrap().unwrap());
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/token") {
                return MockTransport::ok(r#"{"access_token":"mock"}"#);
            }
            assert_eq!(req.method, crate::http::Method::Get);
            if req.url.ends_with("/edits") {
                return MockTransport::ok(r#"{"id":"edit-id"}"#);
            }
            crate::http::Response { status: 503, text: "{}".into(), headers: vec![] }
        });
        let listing = [("en-US".into(), crate::metadata::Text::default())].into();
        assert!(adapter.put_listing(&t, "store-id", &listing).is_err());
    }

    #[test]
    fn ambiguous_apk_or_failed_notes_stop_before_commit() {
        for (apks, stop_at) in [
            (r#"[{"id":"one"},{"id":"two"}]"#, "check"), ("[{}]", "check"), ("[]", "notes"),
        ] {
            let t = MockTransport::new(move |req| {
                if req.url.ends_with("/token") {
                    return MockTransport::ok(r#"{"access_token":"mock"}"#);
                }
                if req.url.ends_with("/edits") {
                    return MockTransport::ok(r#"{"id":"edit"}"#);
                }
                if req.url.ends_with("/apks") {
                    return MockTransport::ok(apks);
                }
                assert_eq!(stop_at, "notes", "must not upload an ambiguous package");
                if req.url.ends_with("/apks/upload") {
                    return MockTransport::ok("{}");
                }
                assert!(req.url.ends_with("/edits/edit/listings/en-US"), "must not commit after a failure");
                if req.method == crate::http::Method::Get {
                    return MockTransport::ok("{}");
                }
                crate::http::Response { status: 503, text: "{}".into(), headers: vec![] }
            });
            let adapter = Amazon::new(creds().load("amazon").unwrap().unwrap());
            let input = ReleaseInput { store:"amazon".into(), store_app_id: Some("store-id".into()), notes: "Update".into(), ..Default::default() };
            let mut done = vec![];
            let err = adapter.release(&t, &PackageInfo::default(), &input, &mut done).unwrap_err();
            assert_eq!(err.0, stop_at);
            assert!(!done.iter().any(|step| step == "notes" || step == "submit"));
            assert_eq!(t.requests.lock().unwrap().iter().filter(|r| r.url.ends_with("/edits")).count(), 1);
        }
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

    #[test]
    fn lost_commit_reply_never_repeats_the_edit() {
        let t=MockTransport::new(|req|{
            if req.url.ends_with("/token"){ return MockTransport::ok(r#"{"access_token":"mock"}"#) }
            if req.url.ends_with("/edits"){ return MockTransport::ok(r#"{"id":"edit"}"#) }
            if req.url.ends_with("/apks"){ return MockTransport::ok("[]") }
            assert!(req.url.ends_with("/apks/upload") || req.url.ends_with("/commit") || req.url.ends_with("/listings/fr-FR"));
            MockTransport::ok("{}")
        });
        let adapter=Amazon::new(creds().load("amazon").unwrap().unwrap());
        let info=testutil::package("example.apk","org.example.app",42);
        let input=ReleaseInput{store_app_id:Some("demo".into()),notes_locale:"fr-FR".into(),..testutil::input("amazon","Bonjour")};
        adapter.release(&t,&info,&input,&mut vec![]).unwrap();
        t.lose_final_reply(|wire,progress|adapter.release(wire,&info,&input,progress));
    }

}
