//! Microsoft Store submission API (Partner Center, MSIX/UWP apps).
//! Docs: https://learn.microsoft.com/windows/uwp/monetize/create-and-manage-submissions-using-windows-store-services
//!
//! Auth: an Azure AD app (tenant ID, client ID, client secret) associated
//! with the Partner Center account. Apps are matched by Store ID (e.g.
//! `9NBLGGH4R315`) or package identity name, not by an Android package.
//! MSI/EXE apps use a different API that is not covered here.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::*;
use crate::http::Request;

const API: &str = "https://manage.devcenter.microsoft.com/v1.0/my";

pub struct Microsoft {
    v: Values,
    token: Mutex<Option<String>>,
}

pub fn map_status(s: &str) -> Status {
    use Status::*;
    match s {
        "Published" => Live,
        "Release" | "PendingPublication" | "Publishing" => Pending,
        "Certification" | "PreProcessing" | "CommitStarted" => InReview,
        "CertificationFailed"
        | "PreProcessingFailed"
        | "CommitFailed"
        | "PublishFailed"
        | "ReleaseFailed" => Rejected,
        "PendingCommit" | "None" | "Canceled" => Draft,
        _ => Unknown,
    }
}

fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    if (200..300).contains(&r.status) {
        return Ok(j);
    }
    let code = str_of(&j["code"])
        .or_else(|| str_of(&j["error"]))
        .unwrap_or_else(|| r.status.to_string());
    let msg = str_of(&j["message"])
        .or_else(|| str_of(&j["error_description"]))
        .unwrap_or_default();
    let e = StoreError::api(code, format!("{what}: {msg}"));
    Err(if r.status == 401 || r.status == 403 {
        auth_failed(e)
    } else {
        e
    })
}

impl Microsoft {
    pub fn new(v: Values) -> Self {
        Microsoft {
            v,
            token: Mutex::new(None),
        }
    }

    fn auth(&self, t: &dyn Transport) -> Result<String> {
        if let Some(tok) = self.token.lock().unwrap().clone() {
            return Ok(tok);
        }
        let req = Request::post(format!(
            "https://login.microsoftonline.com/{}/oauth2/token",
            self.v["tenant_id"]
        ))
        .form(vec![
            ("grant_type".into(), "client_credentials".into()),
            ("client_id".into(), self.v["client_id"].clone()),
            ("client_secret".into(), self.v["client_secret"].clone()),
            (
                "resource".into(),
                "https://manage.devcenter.microsoft.com".into(),
            ),
        ]);
        let r = send(t, &req)?;
        let j = json_of(&r, "token").map_err(auth_failed)?;
        let Some(tok) = str_of(&j["access_token"]) else {
            let mut e = StoreError::new(
                ErrorKind::AuthFailed,
                format!(
                    "token: {}",
                    str_of(&j["error_description"]).unwrap_or_default()
                ),
            );
            e.code = str_of(&j["error"]);
            return Err(e);
        };
        *self.token.lock().unwrap() = Some(tok.clone());
        Ok(tok)
    }

    fn get(&self, t: &dyn Transport, url: String, what: &str) -> Result<Value> {
        let tok = self.auth(t)?;
        let req = Request::get(url).header("Authorization", &format!("Bearer {tok}"));
        ok(&send(t, &req)?, what)
    }

    fn find_app(&self, t: &dyn Transport, want: &str) -> Result<Value> {
        let mut url = format!("{API}/applications?top=100");
        for _ in 0..50 {
            let j = self.get(t, url, "applications")?;
            if let Some(found) = j["value"].as_array().and_then(|a| {
                a.iter()
                    .find(|x| {
                        x["id"].as_str() == Some(want)
                            || x["packageIdentityName"].as_str() == Some(want)
                    })
                    .cloned()
            }) {
                return Ok(found);
            }
            match j["@nextLink"].as_str() {
                Some(next) if !next.is_empty() => url = format!("{API}/{next}"),
                _ => break,
            }
        }
        Err(StoreError::new(ErrorKind::AppNotFound, want))
    }

    fn ensure_pending_submission(&self, t: &dyn Transport, app_id: &str, app: &Value) -> Result<String> {
        if let Some(sub) = str_of(&app["pendingApplicationSubmission"]["id"]) {
            return Ok(sub);
        }
        let tok = self.auth(t)?;
        let req = Request::post(format!("{API}/applications/{app_id}/submissions"))
            .header("Authorization", &format!("Bearer {tok}"))
            .header("Content-Type", "application/json")
            .json(json!({}));
        let j = ok(&send(t, &req)?, "create submission")?;
        str_of(&j["id"])
            .ok_or_else(|| StoreError::api("no_submission", "create submission: missing id"))
    }
}

fn package_archive(info: &PackageInfo, path: &std::path::Path) -> std::result::Result<tempfile::NamedTempFile, String> {
    if info.file_name.contains(['/', '\\']) || info.file_name.is_empty() {
        return Err("Invalid package filename".into());
    }
    let mut output = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    let mut z = zip::ZipWriter::new(output.as_file_mut());
    z.start_file(
        &info.file_name,
        zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(info.size > u32::MAX as u64),
    )
    .map_err(|e| e.to_string())?;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    std::io::copy(&mut f, &mut z).map_err(|e| e.to_string())?;
    z.finish().map_err(|e| e.to_string())?;
    Ok(output)
}

impl Adapter for Microsoft {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let app = self.find_app(t, package)?;
        let pending = str_of(&app["pendingApplicationSubmission"]["id"]);
        let last = str_of(&app["lastPublishedApplicationSubmission"]["id"]);
        let blocked = if last.is_none() {
            not_on_sale()
        } else if pending.is_some() {
            Some(Msg::new(
                "微软合作伙伴中心已有一个未完成的提交（可能含新版本）。请先在后台完成或删除它",
                "Partner Center already has a pending submission, which may hold a new version. Finish or delete it there first",
            ))
        } else {
            None
        };
        let listing = if last.is_some() { self.get_listing(t, package)? } else { Default::default() };
        Ok(Current { listing: Some(listing), version: None, snapshot: format!("{pending:?} {last:?}"), blocked })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let mut c = PlannedCall::new("listing", "PUT", format!("{API}/applications/{{appId}}/submissions/{{subId}}")).param("language", &up.lang);
        for (k, v) in [("title", &up.changed.name), ("shortDescription", &up.changed.short_description), ("description", &up.changed.description), ("releaseNotes", &up.changed.release_notes)] {
            if let Some(v) = v {
                c = c.param(k, v);
            }
        }
        Ok(vec![
            PlannedCall::new("edit", "POST", format!("{API}/applications/{{appId}}/submissions")),
            c,
            PlannedCall::new("submit", "POST", format!("{API}/applications/{{appId}}/submissions/{{subId}}/commit")),
        ])
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let app = self.find_app(t, package).map_err(at("check"))?;
        if str_of(&app["pendingApplicationSubmission"]["id"]).is_some() {
            return Err(("check".into(), StoreError::api("submission_pending", "Partner Center already has a pending submission; finish or delete it first")));
        }
        let app_id = str_of(&app["id"]).unwrap_or_default();
        let bearer = format!("Bearer {}", self.auth(t).map_err(at("check"))?);
        // Starts as a copy of the last published submission.
        let sub_id = self.ensure_pending_submission(t, &app_id, &app).map_err(at("edit"))?;
        let url = format!("{API}/applications/{app_id}/submissions/{sub_id}");
        let r = (|| {
            done.complete("edit")?;
            let mut sub = self.get(t, url.clone(), "submission detail").map_err(at("listing"))?;
            let base = sub["listings"]
                .as_object_mut()
                .and_then(|m| m.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(&up.lang)))
                .map(|(_, v)| &mut v["baseListing"])
                .filter(|b| b.is_object())
                .ok_or_else(|| ("listing".to_string(), StoreError::api("no_language", format!("the submission has no {} listing", up.lang))))?;
            for (k, v) in [("title", &up.changed.name), ("shortDescription", &up.changed.short_description), ("description", &up.changed.description), ("releaseNotes", &up.changed.release_notes)] {
                if let Some(v) = v {
                    base[k] = json!(v);
                }
            }
            let req = Request::with_method(crate::http::Method::Put, url.clone()).header("Authorization", &bearer).header("Content-Type", "application/json").json(sub);
            ok(&send(t, &req).map_err(at("listing"))?, "update submission").map_err(at("listing"))?;
            done.complete("listing")?;
            let req = Request::post(format!("{url}/commit")).header("Authorization", &bearer);
            ok(&send(t, &req).map_err(at("submit"))?, "commit submission").map_err(at("submit"))?;
            done.complete("submit")
        })();
        if let Err((step, mut e)) = r {
            if step != "submit" {
                let del = Request::with_method(crate::http::Method::Delete, url).header("Authorization", &bearer);
                if !send(t, &del).is_ok_and(|r| (200..300).contains(&r.status)) {
                    e.detail.push_str(" (the new submission could not be removed; delete it in Partner Center)");
                }
            }
            return Err((step, e));
        }
        Ok(Some(sub_id))
    }

    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        self.auth(t)?;
        Ok(Verified::Online)
    }

    fn list_apps(&self, t: &dyn Transport) -> Result<Vec<super::ListedApp>> {
        let mut url = format!("{API}/applications?top=100");
        let mut out = vec![];
        for _ in 0..50 {
            let j = self.get(t, url, "applications")?;
            for a in j["value"].as_array().into_iter().flatten() {
                out.push(super::ListedApp {
                    store: String::new(),
                    // Windows apps have no Android-style package; the Store
                    // ID is how AppRecch finds them.
                    package: str_of(&a["packageIdentityName"]).unwrap_or_default(),
                    name: str_of(&a["primaryName"]),
                    app_id: str_of(&a["id"]),
                });
            }
            match j["@nextLink"].as_str() {
                Some(next) if !next.is_empty() => url = format!("{API}/{next}"),
                _ => break,
            }
        }
        Ok(out)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let want = store_app_id.unwrap_or(package);
        let mut url = format!("{API}/applications?top=100");
        let mut found = None;
        // Follow @nextLink, with a hard stop.
        for _ in 0..50 {
            let j = self.get(t, url, "applications")?;
            found = j["value"].as_array().and_then(|a| {
                a.iter()
                    .find(|x| {
                        x["id"].as_str() == Some(want)
                            || x["packageIdentityName"].as_str() == Some(want)
                    })
                    .cloned()
            });
            match (&found, j["@nextLink"].as_str()) {
                (None, Some(next)) if !next.is_empty() => url = format!("{API}/{next}"),
                _ => break,
            }
        }
        let app = found.ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, want))?;
        let app_id = str_of(&app["id"]).unwrap_or_default();
        let sub = str_of(&app["pendingApplicationSubmission"]["id"])
            .or_else(|| str_of(&app["lastPublishedApplicationSubmission"]["id"]));
        let mut state = RemoteState {
            package: str_of(&app["packageIdentityName"]).unwrap_or_default(),
            app_id: Some(app_id.clone()),
            app_name: str_of(&app["primaryName"]),
            ..Default::default()
        };
        let Some(sub) = sub else {
            state.raw_status = "no submissions".into();
            return Ok(state);
        };
        let j = self.get(
            t,
            format!("{API}/applications/{app_id}/submissions/{sub}/status"),
            "submission status",
        )?;
        let raw = str_of(&j["status"]).unwrap_or_default();
        let errors: Vec<String> = j["statusDetails"]["errors"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|e| {
                        format!(
                            "{}: {}",
                            e["code"].as_str().unwrap_or(""),
                            e["details"].as_str().unwrap_or("")
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        state.status = (!raw.is_empty()).then(|| map_status(&raw));
        state.raw_status = raw;
        state.reason = (!errors.is_empty()).then(|| errors.join("; "));
        Ok(state)
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let app = self.find_app(t, package)?;
        let app_id = str_of(&app["id"]).unwrap_or_default();
        let sub = str_of(&app["pendingApplicationSubmission"]["id"])
            .or_else(|| str_of(&app["lastPublishedApplicationSubmission"]["id"]))
            .ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, "no submission found"))?;
        let j = self.get(
            t,
            format!("{API}/applications/{app_id}/submissions/{sub}"),
            "submission detail",
        )?;
        let mut out = crate::metadata::Listing::new();
        if let Some(obj) = j["listings"].as_object() {
            for (lang, val) in obj {
                let base = &val["baseListing"];
                let txt = crate::metadata::Text {
                    name: str_of(&base["title"]),
                    short_description: str_of(&base["shortDescription"]),
                    description: str_of(&base["description"]),
                    release_notes: str_of(&base["releaseNotes"]),
                };
                if !txt.is_empty() {
                    out.insert(lang.clone(), txt);
                }
            }
        }
        Ok(out)
    }

    fn listing_calls(&self, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        let langs: Vec<String> = listing.keys().cloned().collect();
        Ok(vec![
            PlannedCall::new("notes", "PUT", format!("{API}/applications/{{appId}}/submissions/{{subId}}"))
                .param("languages", langs.join(", ")),
        ])
    }

    fn put_listing(&self, t: &dyn Transport, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
        let app = self.find_app(t, package)?;
        let app_id = str_of(&app["id"]).unwrap_or_default();
        let sub_id = self.ensure_pending_submission(t, &app_id, &app)?;
        let mut sub = self.get(
            t,
            format!("{API}/applications/{app_id}/submissions/{sub_id}"),
            "submission detail",
        )?;
        if !sub["listings"].is_object() {
            sub["listings"] = json!({});
        }
        for (lang, txt) in listing {
            let key = lang.to_lowercase();
            let entry = sub["listings"]
                .as_object_mut()
                .unwrap()
                .entry(key)
                .or_insert_with(|| json!({ "baseListing": {} }));
            if !entry["baseListing"].is_object() {
                entry["baseListing"] = json!({});
            }
            if let Some(v) = &txt.name {
                entry["baseListing"]["title"] = json!(v);
            }
            if let Some(v) = &txt.short_description {
                entry["baseListing"]["shortDescription"] = json!(v);
            }
            if let Some(v) = &txt.description {
                entry["baseListing"]["description"] = json!(v);
            }
            if let Some(v) = &txt.release_notes {
                entry["baseListing"]["releaseNotes"] = json!(v);
            }
        }
        let tok = self.auth(t)?;
        let req = Request::with_method(
            crate::http::Method::Put,
            format!("{API}/applications/{app_id}/submissions/{sub_id}"),
        )
        .header("Authorization", &format!("Bearer {tok}"))
        .header("Content-Type", "application/json")
        .json(sub);
        ok(&send(t, &req)?, "update submission")?;
        Ok(())
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let target = input.store_app_id.as_deref().unwrap_or(&info.package);
        Ok(vec![
            PlannedCall::new("draft", "POST", format!("{API}/applications/{}/submissions", target)),
            {
                let mut bc = PlannedCall::new("bind", "PUT", format!("{API}/applications/{}/submissions/{{subId}}", target))
                    .param("releaseNotes", &input.notes);
                if let Some(nc) = input.review_info.combined_text(4000) {
                    bc = bc.param("notesForCertification", nc);
                }
                bc
            },
            PlannedCall::new("upload", "PUT", "https://<azure-blob-sas-url>")
                .param("file", format!("{} ({} bytes)", info.file_name, info.size)),
            PlannedCall::new(
                "submit",
                "POST",
                format!("{API}/applications/{}/submissions/{{subId}}/commit", target),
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
        let tok = self.auth(t).map_err(|e| ("auth".into(), e))?;
        done.complete("auth")?;
        let app = self
            .find_app(t, input.store_app_id.as_deref().unwrap_or(&info.package))
            .map_err(|e| ("app_id".into(), e))?;
        if app["packageIdentityName"].as_str() != Some(info.package.as_str()) {
            return Err((
                "check".into(),
                StoreError::new(ErrorKind::Local, "Windows identity does not match the selected Store ID"),
            ));
        }
        let archive = package_archive(info, &input.package_path)
            .map_err(|e| ("package".into(), StoreError::new(ErrorKind::Local, e)))?;
        let app_id = str_of(&app["id"]).unwrap_or_default();
        done.complete("app_id")?;

        let sub_id = self
            .ensure_pending_submission(t, &app_id, &app)
            .map_err(|e| ("draft".into(), e))?;
        let mut sub = self
            .get(
                t,
                format!("{API}/applications/{app_id}/submissions/{sub_id}"),
                "submission detail",
            )
            .map_err(|e| ("draft".into(), e))?;
        done.complete("draft")?;

        let upload_url = str_of(&sub["fileUploadUrl"]).ok_or_else(|| {
            (
                "upload".into(),
                StoreError::api("no_upload_url", "submission detail: missing fileUploadUrl"),
            )
        })?;
        if let Some(pkgs) = sub["applicationPackages"].as_array_mut() {
            pkgs.push(json!({
                "fileName": info.file_name,
                "fileStatus": "PendingUpload",
            }));
        } else {
            sub["applicationPackages"] = json!([{
                "fileName": info.file_name,
                "fileStatus": "PendingUpload",
            }]);
        }
        if !input.notes.is_empty() {
            if let Some(listings) = sub["listings"].as_object_mut() {
                for (_lang, val) in listings.iter_mut() {
                    if val["baseListing"].is_object() {
                        val["baseListing"]["releaseNotes"] = json!(input.notes);
                    }
                }
            }
        }
        if let Some(nc) = input.review_info.combined_text(4000) {
            sub["notesForCertification"] = json!(nc);
        }
        let preq = Request::with_method(
            crate::http::Method::Put,
            format!("{API}/applications/{app_id}/submissions/{sub_id}"),
        )
        .header("Authorization", &format!("Bearer {tok}"))
        .header("Content-Type", "application/json")
        .json(sub);
        ok(&send(t, &preq).map_err(|e| ("bind".into(), e))?, "update submission")
            .map_err(|e| ("bind".into(), e))?;
        done.complete("bind")?;

        let mut ureq = Request::with_method(crate::http::Method::Put, upload_url)
            .header("x-ms-blob-type", "BlockBlob")
            .header("Content-Type", "application/octet-stream");
        ureq.body = crate::http::Body::File(archive.path().to_owned());
        let ur = send(t, &ureq).map_err(|e| ("upload".into(), e))?;
        if !(200..300).contains(&ur.status) {
            return Err((
                "upload".into(),
                StoreError::api(ur.status.to_string(), "Archive upload failed"),
            ));
        }
        done.complete("upload")?;

        let creq = Request::post(format!("{API}/applications/{app_id}/submissions/{sub_id}/commit"))
            .header("Authorization", &format!("Bearer {tok}"));
        ok(&send(t, &creq).map_err(|e| ("submit".into(), e))?, "commit submission")
            .map_err(|e| ("submit".into(), e))?;
        done.complete("submit")?;
        Ok(Some(sub_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn creds() -> crate::creds::MemoryVault {
        testutil::vault(
            "microsoft",
            &[
                ("tenant_id", "tenant-1"),
                ("client_id", "client-1"),
                ("client_secret", "mock"),
            ],
        )
    }

    #[test]
    fn pending_submission_failed_certification() {
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.contains("login.microsoftonline.com/tenant-1/") {
                assert_eq!(
                    req.param("resource"),
                    Some("https://manage.devcenter.microsoft.com")
                );
                r#"{"token_type":"Bearer","access_token":"tok"}"#
            } else if req.url.contains("/applications?top=100") {
                r#"{"value":[{"id":"9OTHER","packageIdentityName":"Other.App"}],"@nextLink":"applications?skip=1&top=1"}"#
            } else if req.url.ends_with("/applications?skip=1&top=1") {
                r#"{"value":[{"id":"9NBLGGH4R315","primaryName":"轻记账","packageIdentityName":"Example.App","pendingApplicationSubmission":{"id":"1152921504621243680"},"lastPublishedApplicationSubmission":{"id":"1"}}]}"#
            } else {
                assert!(req.url.ends_with(
                    "/applications/9NBLGGH4R315/submissions/1152921504621243680/status"
                ));
                r#"{"status":"CertificationFailed","statusDetails":{"errors":[{"code":"InvalidState","details":"Privacy policy missing"}],"warnings":[],"certificationReports":[]}}"#
            })
        });
        let s = query(&creds(), &t, "microsoft", "Example.App").unwrap();
        assert_eq!(s.app_id.as_deref(), Some("9NBLGGH4R315"));
        assert_eq!(s.status, Some(Status::Rejected));
        assert_eq!(
            s.reason.as_deref(),
            Some("InvalidState: Privacy policy missing")
        );
    }

    #[test]
    fn bad_secret() {
        let t = MockTransport::new(|_| {
            Response {
                status: 401,
                text: r#"{"error":"invalid_client","error_description":"AADSTS7000215: Invalid client secret provided."}"#.into(),
                headers: vec![],
            }
        });
        let e = verify(&creds(), &t, "microsoft").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AuthFailed);
    }

    #[test]
    fn lists_apps() {
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.contains("login.microsoftonline.com") {
                r#"{"token_type":"Bearer","access_token":"tok"}"#
            } else {
                r#"{"value":[{"id":"9NBLGGH4R315","primaryName":"Ledger","packageIdentityName":"Contoso.Ledger"}],"@nextLink":""}"#
            })
        });
        let list = super::super::list_apps(&creds(), &t, "microsoft").unwrap();
        assert_eq!(list[0].app_id.as_deref(), Some("9NBLGGH4R315"));
        assert_eq!(list[0].name.as_deref(), Some("Ledger"));
    }

    #[test]
    fn other_stores_cannot_list() {
        let v = testutil::vault("oppo", &[("client_id", "c"), ("client_secret", "s")]);
        let t = MockTransport::new(|_| MockTransport::ok("{}"));
        let e = super::super::list_apps(&v, &t, "oppo").unwrap_err();
        assert_eq!(e.kind, super::super::ErrorKind::Unsupported);
    }

    #[test]
    fn register_then_upload_a_zip_then_commit() {
        use crate::http::{Body, Method};
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("example.msix");
        std::fs::write(&file, b"fixture-bytes").unwrap();
        let t = MockTransport::new(|req| {
            if req.url.contains("login.microsoftonline.com") {
                return MockTransport::ok(r#"{"access_token":"mock"}"#);
            }
            if req.url.ends_with("/applications?top=100") {
                return MockTransport::ok(
                    r#"{"value":[{"id":"store-id","packageIdentityName":"Demo.App","pendingApplicationSubmission":{"id":"submission-id"}}]}"#,
                );
            }
            if req.url.ends_with("/applications/store-id/submissions/submission-id") {
                if req.method == Method::Get {
                    return MockTransport::ok(
                        r#"{"fileUploadUrl":"https://blob.example.invalid/test","applicationPackages":[]}"#,
                    );
                }
                assert_eq!(req.method, Method::Put);
                let Body::Json(body) = &req.body else {
                    panic!("expected metadata")
                };
                assert_eq!(body["applicationPackages"][0]["fileName"], "example.msix");
                assert_eq!(body["applicationPackages"][0]["fileStatus"], "PendingUpload");
            } else if req.url == "https://blob.example.invalid/test" {
                assert!(!req.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("Authorization")));
                let Body::File(zip) = &req.body else {
                    panic!("missing archive")
                };
                let mut archive = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
                assert_eq!(archive.len(), 1);
                assert_eq!(archive.by_index(0).unwrap().name(), "example.msix");
            } else {
                assert!(req.url.ends_with("/applications/store-id/submissions/submission-id/commit"));
            }
            MockTransport::ok("{}")
        });
        let info = PackageInfo {
            package: "Demo.App".into(),
            file_name: "example.msix".into(),
            ..Default::default()
        };
        let input = ReleaseInput {
            store_app_id: Some("store-id".into()),
            package_path: file,
            ..Default::default()
        };
        let mut done = vec![];
        let adapter = Microsoft::new(creds().load("microsoft").unwrap().unwrap());
        adapter.release(&t, &info, &input, &mut done).unwrap();
        t.lose_final_reply(|wire,progress|adapter.release(wire, &info, &input, progress));
        assert!(done.ends_with(&["bind".into(), "upload".into(), "submit".into()]));
    }
}
