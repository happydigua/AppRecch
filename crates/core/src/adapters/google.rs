//! Google Play Developer API (Android Publisher v3).
//! Docs: https://developers.google.com/android-publisher/api-ref/rest
//!
//! Auth: a service account JSON key. Status comes from
//! `applications.tracks.releases.list`, which is read-only; the edits API
//! is not used for reading, because opening an edit discards any edit the
//! developer has open.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::jwt::{read_key_file, rs256};
use super::sign::unix_secs;
use super::*;
use crate::http::Request;

const API: &str = "https://androidpublisher.googleapis.com/androidpublisher/v3";
const UPLOAD_API: &str = "https://androidpublisher.googleapis.com/upload/androidpublisher/v3";
const SCOPE: &str = "https://www.googleapis.com/auth/androidpublisher";
const TRACKS: [&str; 4] = ["production", "beta", "alpha", "qa"];

pub struct Google {
    v: Values,
    token: Mutex<Option<String>>,
    track: Option<String>,
}

pub fn map_state(s: &str) -> Status {
    use Status::*;
    match s.trim_start_matches("RELEASE_LIFECYCLE_STATE_") {
        "PUBLISHED" => Live,
        "APPROVED_NOT_PUBLISHED" => Pending,
        "IN_REVIEW" => InReview,
        "NOT_APPROVED" => Rejected,
        "DRAFT" | "NOT_SENT_FOR_REVIEW" => Draft,
        _ => Unknown,
    }
}

/// Google's error body: `{"error":{"code","message","status"}}`.
fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    if (200..300).contains(&r.status) {
        return Ok(j);
    }
    let code = str_of(&j["error"]["status"])
        .or_else(|| str_of(&j["error"]))
        .unwrap_or_else(|| r.status.to_string());
    let msg = str_of(&j["error"]["message"])
        .or_else(|| str_of(&j["error_description"]))
        .unwrap_or_default();
    let e = StoreError::api(code, format!("{what}: {msg}"));
    Err(match r.status {
        401 | 403 => auth_failed(e),
        404 => e.with_kind(ErrorKind::AppNotFound),
        _ => e,
    })
}

impl Google {
    pub fn new(v: Values) -> Self {
        Google {
            v,
            token: Mutex::new(None),
            track: None,
        }
    }

    pub(super) fn for_track(v:Values,track:&str)->Result<Self>{
        if !TRACKS.contains(&track){return Err(StoreError::new(ErrorKind::Local,"Invalid Play track"))}
        Ok(Self { track:Some(track.to_owned()), ..Self::new(v) })
    }

    fn auth(&self, t: &dyn Transport) -> Result<String> {
        if let Some(tok) = self.token.lock().unwrap().clone() {
            return Ok(tok);
        }
        let text = read_key_file(&self.v["key_file"], "service account key file")?;
        let key: Value = serde_json::from_str(&text).map_err(|_| {
            StoreError::new(
                ErrorKind::Local,
                "service account key file is not valid JSON",
            )
        })?;
        let (Some(email), Some(pem)) = (key["client_email"].as_str(), key["private_key"].as_str())
        else {
            return Err(StoreError::new(
                ErrorKind::Local,
                "service account key file has no client_email or private_key",
            ));
        };
        let token_uri = key["token_uri"]
            .as_str()
            .unwrap_or("https://oauth2.googleapis.com/token");
        let now = unix_secs();
        let jwt = rs256(
            json!({}),
            &json!({"iss": email, "scope": SCOPE, "aud": token_uri, "iat": now, "exp": now + 3600}),
            pem,
        )?;
        let req = Request::post(token_uri).form(vec![
            (
                "grant_type".into(),
                "urn:ietf:params:oauth:grant-type:jwt-bearer".into(),
            ),
            ("assertion".into(), jwt),
        ]);
        let j = ok(&send(t, &req)?, "token").map_err(auth_failed)?;
        let tok = str_of(&j["access_token"])
            .ok_or_else(|| StoreError::new(ErrorKind::AuthFailed, "token: no access_token"))?;
        *self.token.lock().unwrap() = Some(tok.clone());
        Ok(tok)
    }

    fn open_edit(&self, t: &dyn Transport, tok: &str, package: &str) -> Result<String> {
        let req = Request::post(format!("{API}/applications/{package}/edits"))
            .header("Authorization", &format!("Bearer {tok}"))
            .json(json!({}));
        let j = ok(&send(t, &req)?, "edits.insert")?;
        str_of(&j["id"]).ok_or_else(|| StoreError::api("no_edit_id", "edits.insert: no id"))
    }

    fn commit_edit(&self, t: &dyn Transport, tok: &str, package: &str, edit_id: &str) -> Result<()> {
        let req = Request::post(format!("{API}/applications/{package}/edits/{edit_id}:commit"))
            .header("Authorization", &format!("Bearer {tok}"));
        ok(&send(t, &req)?, "edits.commit")?;
        Ok(())
    }

    fn delete_edit(&self, t: &dyn Transport, tok: &str, package: &str, edit_id: &str) -> Result<()> {
        let req = Request::with_method(
            crate::http::Method::Delete,
            format!("{API}/applications/{package}/edits/{edit_id}"),
        )
        .header("Authorization", &format!("Bearer {tok}"));
        match send(t,&req) {
            Ok(r) if (200..300).contains(&r.status) || r.status==404 => Ok(()),
            _=>Err(StoreError::api("edit_cleanup","Could not confirm removal of the Play edit. Check Play Console before making changes."))
        }
    }
}

impl Google {
    /// Replaces the icon and/or phone screenshots inside an open edit.
    #[allow(clippy::too_many_arguments)]
    fn edit_media(
        &self,
        t: &dyn Transport,
        tok: &str,
        package: &str,
        edit_id: &str,
        lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        if let Some(ic) = icon {
            let mut req = Request::post(format!(
                "{UPLOAD_API}/applications/{package}/edits/{edit_id}/listings/{lang}/icon"
            ))
            .query("uploadType", "media")
            .header("Authorization", &format!("Bearer {tok}"))
            .header("Content-Type", "image/png");
            req.body = crate::http::Body::File(ic.path.clone().into());
            ok(&send(t, &req)?, "images.upload (icon)")?;
        }
        if !screenshots.is_empty() {
            let del = Request::with_method(
                crate::http::Method::Delete,
                format!("{API}/applications/{package}/edits/{edit_id}/listings/{lang}/phoneScreenshots"),
            )
            .header("Authorization", &format!("Bearer {tok}"));
            let response = send(t, &del)?;
            if !(200..300).contains(&response.status) {
                return Err(StoreError::api(response.status, "Google Play refused to clear existing screenshots"));
            }
            for sc in screenshots.iter().take(8) {
                let mime = if sc.format == "jpeg" { "image/jpeg" } else { "image/png" };
                let mut req = Request::post(format!(
                    "{UPLOAD_API}/applications/{package}/edits/{edit_id}/listings/{lang}/phoneScreenshots"
                ))
                .query("uploadType", "media")
                .header("Authorization", &format!("Bearer {tok}"))
                .header("Content-Type", mime);
                req.body = crate::http::Body::File(sc.path.clone().into());
                ok(&send(t, &req)?, "images.upload (screenshot)")?;
            }
        }
        Ok(())
    }
}

/// Rank releases: work in flight first, then the newest published one.
fn rank(r: &Value) -> (u8, i64) {
    let state = r["releaseLifecycleState"].as_str().unwrap_or("");
    let pri = match map_state(state) {
        Status::Rejected | Status::InReview | Status::Pending => 3,
        Status::Draft => 1,
        Status::Live => 2,
        _ => 0,
    };
    (pri, max_code(r).unwrap_or(0))
}

fn max_code(r: &Value) -> Option<i64> {
    r["activeArtifacts"]
        .as_array()?
        .iter()
        .filter_map(|a| int_of(&a["versionCode"]))
        .max()
}

impl Adapter for Google {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let s = self.query(t, package, None)?;
        let blocked = if s.status.is_none() || s.status == Some(Status::Draft) { not_on_sale() } else { None };
        Ok(Current {
            listing: Some(self.get_listing(t, package)?),
            version: s.version_name,
            snapshot: format!("{} {:?}", s.raw_status, s.version_code),
            blocked,
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        // One edit holds the text and the images.
        let mut c = vec![PlannedCall::new("edit", "POST", format!("{API}/applications/{{pkg}}/edits"))];
        if up.has_text() {
            let changed = crate::metadata::Listing::from([(up.lang.clone(), up.changed.clone())]);
            c.extend(self.listing_calls(&changed)?.into_iter().filter(|x| x.step == "listing").map(|mut x| {
                x.method = "PATCH".into();
                x
            }));
        }
        if up.has_media() {
            c.extend(self.media_calls(&up.lang, up.icon.as_ref(), &up.screenshots)?.into_iter().filter(|x| x.step == "sync_media"));
        }
        c.push(PlannedCall::new("submit", "POST", format!("{API}/applications/{{pkg}}/edits/{{editId}}:commit")));
        Ok(c)
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let tok = self.auth(t).map_err(at("check"))?;
        let edit_id = self.open_edit(t, &tok, package).map_err(at("edit"))?;
        let r = (|| {
            done.complete("edit")?;
            if up.has_text() {
                let mut body = json!({"language": up.lang});
                for (k, v) in [("title", &up.changed.name), ("shortDescription", &up.changed.short_description), ("fullDescription", &up.changed.description)] {
                    if let Some(v) = v {
                        body[k] = json!(v);
                    }
                }
                // PATCH keeps what isn't sent, such as the promo video.
                let req = Request::with_method(crate::http::Method::Patch, format!("{API}/applications/{package}/edits/{edit_id}/listings/{}", up.lang))
                    .header("Authorization", &format!("Bearer {tok}"))
                    .json(body);
                ok(&send(t, &req).map_err(at("listing"))?, "listings.patch").map_err(at("listing"))?;
                done.complete("listing")?;
            }
            if up.has_media() {
                self.edit_media(t, &tok, package, &edit_id, &up.lang, up.icon.as_ref(), &up.screenshots).map_err(at("sync_media"))?;
                done.complete("sync_media")?;
            }
            self.commit_edit(t, &tok, package, &edit_id).map_err(at("submit"))?;
            done.complete("submit")
        })();
        if let Err((step, e)) = r {
            // An unanswered commit may have gone through; leave it alone.
            if step != "submit" || e.kind != ErrorKind::Network {
                self.delete_edit(t, &tok, package, &edit_id).map_err(|e| (step.clone(), e))?;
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
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let tok = self.auth(t)?;
        // Production first; fall back to testing tracks for apps not yet live.
        for track in TRACKS {
            if self.track.as_deref().is_some_and(|selected|selected!=track){continue;}
            let req = Request::get(format!(
                "{API}/applications/{package}/tracks/{track}/releases"
            ))
            .header("Authorization", &format!("Bearer {tok}"));
            let r = send(t, &req)?;
            if self.track.is_none() && r.status == 404 && track != "production" {
                continue;
            }
            let j = ok(&r, "releases").map_err(|e| {
                if e.kind == ErrorKind::AppNotFound {
                    StoreError::new(ErrorKind::AppNotFound, package)
                } else {
                    e
                }
            })?;
            let releases = j["releases"].as_array().cloned().unwrap_or_default();
            let Some(rel) = releases.iter().max_by_key(|r| rank(r)) else {
                continue;
            };
            let state = rel["releaseLifecycleState"].as_str().unwrap_or("");
            return Ok(RemoteState {
                version_name: str_of(&rel["releaseName"]),
                version_code: max_code(rel),
                status: Some(map_state(state)),
                raw_status: format!(
                    "{track} · {}",
                    state.trim_start_matches("RELEASE_LIFECYCLE_STATE_")
                ),
                ..Default::default()
            });
        }
        Ok(RemoteState {
            raw_status: "no releases".into(),
            ..Default::default()
        })
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let tok = self.auth(t)?;
        let edit_id = self.open_edit(t, &tok, package)?;
        let req = Request::get(format!("{API}/applications/{package}/edits/{edit_id}/listings"))
            .header("Authorization", &format!("Bearer {tok}"));
        let res = send(t, &req).and_then(|r| ok(&r, "listings.list"));
        self.delete_edit(t, &tok, package, &edit_id)?;
        let j = res?;
        let mut out = crate::metadata::Listing::new();
        for item in j["listings"].as_array().into_iter().flatten() {
            let Some(lang) = item["language"].as_str() else { continue };
            out.insert(
                lang.to_string(),
                crate::metadata::Text {
                    name: str_of(&item["title"]),
                    short_description: str_of(&item["shortDescription"]),
                    description: str_of(&item["fullDescription"]),
                    release_notes: None,
                },
            );
        }
        Ok(out)
    }

    fn listing_calls(&self, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        let mut out = vec![PlannedCall::new("edit", "POST", format!("{API}/applications/{{pkg}}/edits"))];
        for (lang, text) in listing {
            let mut c = PlannedCall::new(
                "listing",
                "PUT",
                format!("{API}/applications/{{pkg}}/edits/{{editId}}/listings/{lang}"),
            );
            if let Some(v) = &text.name {
                c = c.param("title", v);
            }
            if let Some(v) = &text.short_description {
                c = c.param("shortDescription", v);
            }
            if let Some(v) = &text.description {
                c = c.param("fullDescription", v);
            }
            out.push(c);
        }
        out.push(PlannedCall::new("commit", "POST", format!("{API}/applications/{{pkg}}/edits/{{editId}}:commit")));
        Ok(out)
    }

    fn put_listing(&self, t: &dyn Transport, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
        let tok = self.auth(t)?;
        let edit_id = self.open_edit(t, &tok, package)?;
        for (lang, text) in listing {
            let mut obj = serde_json::Map::new();
            obj.insert("language".into(), json!(lang));
            if let Some(v) = &text.name {
                obj.insert("title".into(), json!(v));
            }
            if let Some(v) = &text.short_description {
                obj.insert("shortDescription".into(), json!(v));
            }
            if let Some(v) = &text.description {
                obj.insert("fullDescription".into(), json!(v));
            }
            let req = Request::with_method(
                crate::http::Method::Put,
                format!("{API}/applications/{package}/edits/{edit_id}/listings/{lang}"),
            )
            .header("Authorization", &format!("Bearer {tok}"))
            .json(Value::Object(obj));
            if let Err(e) = send(t, &req).and_then(|r| ok(&r, "listings.update")) {
                self.delete_edit(t, &tok, package, &edit_id)?;
                return Err(e);
            }
        }
        self.commit_edit(t, &tok, package, &edit_id)
    }

    fn media_calls(
        &self,
        lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<Vec<PlannedCall>> {
        let mut out = vec![PlannedCall::new("edit", "POST", format!("{API}/applications/{{pkg}}/edits"))];
        if let Some(ic) = icon {
            out.push(
                PlannedCall::new(
                    "sync_media",
                    "POST",
                    format!("{UPLOAD_API}/applications/{{pkg}}/edits/{{editId}}/listings/{lang}/icon"),
                )
                .param("file", format!("{} ({}×{})", ic.name, ic.width, ic.height)),
            );
        }
        if !screenshots.is_empty() {
            out.push(PlannedCall::new(
                "sync_media",
                "DELETE",
                format!("{API}/applications/{{pkg}}/edits/{{editId}}/listings/{lang}/phoneScreenshots"),
            ));
            for sc in screenshots.iter().take(8) {
                out.push(
                    PlannedCall::new(
                        "sync_media",
                        "POST",
                        format!("{UPLOAD_API}/applications/{{pkg}}/edits/{{editId}}/listings/{lang}/phoneScreenshots"),
                    )
                    .param("file", format!("{} ({}×{})", sc.name, sc.width, sc.height)),
                );
            }
        }
        out.push(PlannedCall::new("commit", "POST", format!("{API}/applications/{{pkg}}/edits/{{editId}}:commit")));
        Ok(out)
    }

    fn put_media(
        &self,
        t: &dyn Transport,
        package: &str,
        lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        if icon.is_none() && screenshots.is_empty() {
            return Ok(());
        }
        let tok = self.auth(t)?;
        let edit_id = self.open_edit(t, &tok, package)?;
        let res: Result<()> = (|| {
            self.edit_media(t, &tok, package, &edit_id, lang, icon, screenshots)?;
            self.commit_edit(t, &tok, package, &edit_id)
        })();
        if res.is_err() {
            self.delete_edit(t, &tok, package, &edit_id)?;
        }
        res
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let is_aab = info.kind == crate::package::Kind::Aab || info.path.to_ascii_lowercase().ends_with(".aab");
        let ep = if is_aab { "bundles" } else { "apks" };
        let mut track = PlannedCall::new(
            "track",
            "PUT",
            format!("{API}/applications/{}/edits/{{editId}}/tracks/{}", info.package,input.track()),
        )
        .param("status", "completed");
        if !input.notes.trim().is_empty() {
            track = track.param("language",input.language()).param("releaseNotes", &input.notes);
        }
        Ok(vec![
            PlannedCall::new("edit", "POST", format!("{API}/applications/{}/edits", info.package)),
            PlannedCall::new(
                "upload",
                "POST",
                format!("{UPLOAD_API}/applications/{}/edits/{{editId}}/{ep}?uploadType=media", info.package),
            )
            .file(info),
            track,
            PlannedCall::new("submit", "POST", format!("{API}/applications/{}/edits/{{editId}}:commit", info.package)),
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
        let edit_id = self.open_edit(t, &tok, &info.package).map_err(at("edit"))?;
        done.complete("edit")?;

        let is_aab = info.kind == crate::package::Kind::Aab || info.path.to_ascii_lowercase().ends_with(".aab");
        let (ep, mime) = if is_aab {
            ("bundles", "application/octet-stream")
        } else {
            ("apks", "application/vnd.android.package-archive")
        };
        let mut up = Request::post(format!(
            "{UPLOAD_API}/applications/{}/edits/{edit_id}/{ep}",
            info.package
        ))
        .query("uploadType", "media")
        .header("Authorization", &format!("Bearer {tok}"))
        .header("Content-Type", mime);
        up.body = crate::http::Body::File(info.path.clone().into());
        let uploaded = send(t, &up)
            .and_then(|r| ok(&r, ep))
            .map_err(|e| {
                ("upload".into(), self.delete_edit(t,&tok,&info.package,&edit_id).err().unwrap_or(e))
            })?;
        let vc = int_of(&uploaded["versionCode"])
            .filter(|code|info.version_code.is_none_or(|expected|expected==*code))
            .ok_or_else(|| {
                let e=StoreError::api("no_version_code","Missing or unexpected versionCode. Verify the uploaded package.");
                ("upload".into(), self.delete_edit(t,&tok,&info.package,&edit_id).err().unwrap_or(e))
            })?;
        done.complete("upload")?;

        let mut release_obj = json!({
            "versionCodes": [vc.to_string()],
            "status": "completed",
        });
        if !input.notes.trim().is_empty() {
            release_obj["releaseNotes"] = json!([
                { "language": input.language(), "text": input.notes }
            ]);
        }
        let track_req = Request::with_method(
            crate::http::Method::Put,
            format!("{API}/applications/{}/edits/{edit_id}/tracks/{}", info.package,input.track()),
        )
        .header("Authorization", &format!("Bearer {tok}"))
        .json(json!({
            "track": input.track(),
            "releases": [release_obj],
        }));
        send(t, &track_req)
            .and_then(|r| ok(&r, "tracks.update"))
            .map_err(|e| {
                ("track".into(), self.delete_edit(t,&tok,&info.package,&edit_id).err().unwrap_or(e))
            })?;
        done.complete("track")?;

        self.commit_edit(t, &tok, &info.package, &edit_id)
            .map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(Some(edit_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn creds() -> crate::creds::MemoryVault {
        let d = std::env::temp_dir().join(format!("apprecch-google-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join("play.json");
        let key = json!({
            "type": "service_account",
            "client_email": "publisher@example.iam.gserviceaccount.com",
            "private_key": super::super::jwt::tests::test_rsa_pem(),
            "token_uri": "https://oauth2.googleapis.com/token",
        });
        // Written once: parallel tests must not read a half-written key.
        static KEY: std::sync::Once = std::sync::Once::new();
        KEY.call_once(|| std::fs::write(&path, key.to_string()).unwrap());
        testutil::vault("google_play", &[("key_file", path.to_str().unwrap())])
    }

    #[test]
    fn failed_screenshot_clear_abandons_edit_without_upload_or_commit() {
        let adapter = Google::new(Default::default());
        *adapter.token.lock().unwrap() = Some("mock".into());
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/edits") {
                return MockTransport::ok(r#"{"id":"temporary"}"#);
            }
            assert_eq!(req.method, crate::http::Method::Delete);
            if req.url.ends_with("/phoneScreenshots") {
                return crate::http::Response { status: 403, text: "{}".into(), headers: vec![] };
            }
            assert!(req.url.ends_with("/edits/temporary"));
            MockTransport::ok("")
        });
        let shot = crate::metadata::MediaFile {
            name: "example.png".into(), path: "example.png".into(), size: 1,
            width: 1080, height: 1920, format: "png".into(), sha256: String::new(),
            orientation: "portrait".into(), data_url: None,
        };
        assert!(adapter.put_media(&t, "org.example.demo", "en-US", None, &[shot]).is_err());
        assert_eq!(t.requests.lock().unwrap().len(), 3);
    }

    #[test]
    fn in_review_beats_published() {
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/token") {
                assert_eq!(
                    req.param("grant_type"),
                    Some("urn:ietf:params:oauth:grant-type:jwt-bearer")
                );
                return MockTransport::ok(r#"{"access_token":"tok","expires_in":3600}"#);
            }
            assert!(req
                .url
                .ends_with("/applications/com.example.app/tracks/production/releases"));
            MockTransport::ok(
                r#"{"releases":[
                  {"releaseName":"1.7.2","track":"production","activeArtifacts":[{"versionCode":"172"}],"releaseLifecycleState":"RELEASE_LIFECYCLE_STATE_PUBLISHED"},
                  {"releaseName":"1.8.0","track":"production","activeArtifacts":[{"versionCode":"180"}],"releaseLifecycleState":"RELEASE_LIFECYCLE_STATE_IN_REVIEW"}]}"#,
            )
        });
        let s = query(&creds(), &t, "google_play", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::InReview));
        assert_eq!(s.version_code, Some(180));
        assert_eq!(s.raw_status, "production · IN_REVIEW");
    }

    #[test]
    fn unknown_package() {
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/token") {
                return MockTransport::ok(r#"{"access_token":"tok"}"#);
            }
            Response {
                status: 404,
                text: r#"{"error":{"code":404,"message":"Package not found: com.nope.","status":"NOT_FOUND"}}"#.into(),
                headers: vec![],
            }
        });
        let e = query(&creds(), &t, "google_play", "com.nope").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AppNotFound);
    }

    #[test]
    fn bad_key_grant() {
        let t = MockTransport::new(|_| Response {
            status: 400,
            text: r#"{"error":"invalid_grant","error_description":"Invalid JWT Signature."}"#
                .into(),
            headers: vec![],
        });
        let e = verify(&creds(), &t, "google_play").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AuthFailed);
        assert_eq!(e.code.as_deref(), Some("invalid_grant"));
    }

    #[test]
    fn qa_preview_lookup_and_write_use_one_track_and_one_language() {
        let adapter=Google::for_track(Default::default(),"qa").unwrap();
        *adapter.token.lock().unwrap()=Some("mock".into());
        let info=testutil::package("example.aab","org.example.demo",42);
        let mut input=testutil::input("google_play","Bonjour");
        input.google_track="qa".into();
        input.notes_locale="fr-FR".into();
        let calls=adapter.release_calls(&info,&input).unwrap();
        assert!(calls.iter().any(|c| c.endpoint.ends_with("/tracks/qa")));
        let t=MockTransport::new(|req|{
            assert!(!req.url.contains("production"));
            if req.url.ends_with("/tracks/qa/releases") {
                return MockTransport::ok(r#"{"releases":[]}"#)
            }
            if req.url.ends_with("/edits") { return MockTransport::ok(r#"{"id":"demo"}"#) }
            if req.url.ends_with("/bundles") {return MockTransport::ok(r#"{"versionCode":42}"#)}
            if req.url.ends_with("/tracks/qa"){
                let crate::http::Body::Json(body)=&req.body else {panic!("expected a track update")};
                assert_eq!(body["track"],"qa");
                assert_eq!(body["releases"][0]["releaseNotes"],json!([{"language":"fr-FR","text":"Bonjour"}]));
                return MockTransport::ok("{}")
            }
            assert!(req.url.ends_with("demo:commit"));
            // A store can receive a submission even if the response is lost.
            Response{status:0,text:"response lost".into(),headers:vec![]}
        });
        adapter.query(&t,&info.package,None).unwrap();
        let mut steps=vec![];
        assert_eq!(adapter.release(&t,&info,&input,&mut steps).unwrap_err().0,"submit");
        assert_eq!(steps,["edit","upload","track"]);
        assert_eq!(t.requests.lock().unwrap().len(),5);
        assert!(Google::for_track(Default::default(),"bad/track").is_err());
    }

    #[test]
    fn mismatched_upload_or_failed_cleanup_never_commits() {
        let adapter=Google::new(Default::default());
        *adapter.token.lock().unwrap()=Some("mock".into());
        let t=MockTransport::new(|req|{
            if req.url.ends_with("/edits") {return MockTransport::ok(r#"{"id":"demo"}"#)}
            if req.url.ends_with("/apks") {return MockTransport::ok(r#"{"versionCode":41}"#)}
            assert_eq!(req.method,crate::http::Method::Delete);
            Response{status:403,text:"{}".into(),headers:vec![]}
        });
        let info=testutil::package("example.apk","org.example.demo",42);
        let (step,e)=adapter.release(&t,&info,&testutil::input("google_play",""),&mut vec![]).unwrap_err();
        assert_eq!(step,"upload");
        assert_eq!(e.code.as_deref(),Some("edit_cleanup"));
        assert_eq!(t.requests.lock().unwrap().len(),3);
    }

}
