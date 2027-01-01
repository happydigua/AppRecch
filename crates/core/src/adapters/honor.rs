//! Honor AppMarket publishing API.
//! Docs: https://developer.honor.com/cn/doc/guides/101359

use std::sync::Mutex;

use serde_json::Value;

use std::path::Path;

use super::*;
use crate::http::{Part, Request};

const TOKEN_URL: &str = "https://iam.developer.honor.com/auth/token";
const API: &str = "https://appmarket-openapi-drcn.cloud.honor.com/openapi/v1/publish";

pub struct Honor {
    v: Values,
    token: Mutex<Option<String>>,
}

/// `auditResult` from get-app-current-release.
fn audit_result(n: i64) -> (&'static str, Status) {
    use Status::*;
    match n {
        0 => ("审核中", InReview),
        1 => ("审核通过", Live),
        2 => ("审核不通过", Rejected),
        3 => ("非审核状态", Unknown),
        4 => ("编辑中，未提交审核", Draft),
        _ => ("", Unknown),
    }
}

/// Honor reports business results in `code`; 0 is success.
fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    if r.status == 200 && j["code"].as_i64() == Some(0) {
        return Ok(j["data"].clone());
    }
    let msg = j["msg"].as_str().or(j["message"].as_str()).unwrap_or("");
    let code = str_of(&j["code"]).unwrap_or_else(|| r.status.to_string());
    let e = StoreError::api(code, format!("{what}: {msg}"));
    Err(if r.status == 401 || r.status == 403 {
        auth_failed(e)
    } else {
        e
    })
}

impl Honor {
    pub fn new(v: Values) -> Self {
        Honor {
            v,
            token: Mutex::new(None),
        }
    }

    fn auth(&self, t: &dyn Transport) -> Result<Vec<(String, String)>> {
        if let Some(tok) = self.token.lock().unwrap().clone() {
            return Ok(vec![("Authorization".into(), format!("Bearer {tok}"))]);
        }
        let req = Request::post(TOKEN_URL).form(vec![
            ("grant_type".into(), "client_credentials".into()),
            ("client_id".into(), self.v["client_id"].clone()),
            ("client_secret".into(), self.v["client_secret"].clone()),
        ]);
        let r = send(t, &req)?;
        let j = json_of(&r, "token").map_err(auth_failed)?;
        let Some(tok) = j["access_token"].as_str() else {
            let msg = j["error_description"]
                .as_str()
                .or(j["msg"].as_str())
                .unwrap_or("no access_token");
            return Err(StoreError::new(
                ErrorKind::AuthFailed,
                format!("token: {msg}"),
            ));
        };
        *self.token.lock().unwrap() = Some(tok.to_string());
        Ok(vec![("Authorization".into(), format!("Bearer {tok}"))])
    }
}

impl Honor {
    fn app_id(&self, t: &dyn Transport, h: &[(String, String)], package: &str) -> Result<String> {
        let req = Request::get(format!("{API}/get-app-id")).headers(h).query("pkgName", package);
        let data = ok(&send(t, &req)?, "get-app-id")?;
        data.as_array()
            .and_then(|a| a.iter().find(|i| i["packageName"].as_str() == Some(package)))
            .and_then(|i| str_of(&i["appId"]))
            .ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, package.to_string()))
    }
}

/// Honor's limit for "what's new".
const NOTES_MAX: usize = 500;

fn honor_text(l: &Value) -> crate::metadata::Text {
    crate::metadata::Text {
        name: str_of(&l["appName"]),
        short_description: str_of(&l["briefIntro"]),
        description: str_of(&l["intro"]),
        release_notes: str_of(&l["newFeature"]),
    }
}

fn honor_entry(lang: &str, t: &crate::metadata::Text) -> Value {
    let mut e = serde_json::json!({"languageId": lang});
    for (k, v) in [("appName", &t.name), ("briefIntro", &t.short_description), ("intro", &t.description), ("newFeature", &t.release_notes)] {
        if let Some(v) = v {
            e[k] = Value::String(v.clone());
        }
    }
    e
}

impl Adapter for Honor {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let h = self.auth(t)?;
        let app_id = self.app_id(t, &h, package)?;
        let d = ok(&send(t, &Request::get(format!("{API}/get-app-detail")).headers(&h).query("appId", &app_id))?, "get-app-detail")?;
        let rel = ok(&send(t, &Request::get(format!("{API}/get-app-current-release")).headers(&h).query("appId", &app_id))?, "get-app-current-release")?;
        let rel = if rel.is_array() { rel[0].clone() } else { rel };
        let live = int_of(&d["releaseInfo"]["versionCode"]);
        let audit = int_of(&rel["auditResult"]);
        // Empty while a listing-only change has no package bound.
        let code = int_of(&rel["versionCode"]).filter(|c| *c > 0);
        let blocked = if audit == Some(0) {
            in_review()
        } else if live.is_none() {
            not_on_sale()
        } else if code.is_some_and(|c| Some(c) != live) {
            other_version()
        } else {
            None
        };
        Ok(Current {
            listing: Some(d["languageInfo"].as_array().into_iter().flatten().filter_map(|l| Some((str_of(&l["languageId"])?, honor_text(l)))).collect()),
            version: str_of(&d["releaseInfo"]["versionName"]),
            snapshot: format!("{audit:?} {code:?} {live:?}"),
            blocked,
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let mut c = vec![];
        if up.has_text() {
            c.extend(self.listing_calls(&up.listing())?);
        }
        if up.has_media() {
            c.extend(self.media_calls(&up.lang, up.icon.as_ref(), &up.screenshots)?);
        }
        c.push(PlannedCall::new("submit", "POST", format!("{API}/submit-audit")).param("releaseType", "1 (everyone, once approved)"));
        Ok(c)
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let h = self.auth(t).map_err(at("check"))?;
        let app_id = self.app_id(t, &h, package).map_err(at("check"))?;
        if up.has_text() {
            self.put_listing(t, package, &up.listing()).map_err(at("listing"))?;
            done.complete("listing")?;
        }
        if up.has_media() {
            self.put_media(t, package, &up.lang, up.icon.as_ref(), &up.screenshots).map_err(at("sync_media"))?;
            done.complete("sync_media")?;
        }
        let req = Request::post(format!("{API}/submit-audit")).headers(&h).query("appId", &app_id).json(serde_json::json!({"releaseType": 1}));
        let d = ok(&send(t, &req).map_err(at("submit"))?, "submit-audit").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(str_of(&d))
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let h = self.auth(t)?;
        let app_id = self.app_id(t, &h, package)?;
        let req = Request::get(format!("{API}/get-app-detail")).headers(&h).query("appId", &app_id);
        let d = ok(&send(t, &req)?, "get-app-detail")?;
        Ok(d["languageInfo"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| Some((str_of(&l["languageId"])?, honor_text(l))))
            .collect())
    }

    fn listing_calls(&self, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        let mut c = PlannedCall::new("listing", "POST", format!("{API}/update-language-info")).param("setAll", "0 (other languages untouched)");
        for (lang, t) in listing {
            c = c.param("languageId", lang);
            for f in crate::metadata::FIELDS {
                if let Some(v) = t.get(f) {
                    c = c.param(&format!("{lang}.{f}"), v);
                }
            }
        }
        Ok(vec![c])
    }

    fn put_listing(&self, t: &dyn Transport, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
        let h = self.auth(t)?;
        let app_id = self.app_id(t, &h, package)?;
        let list: Vec<Value> = listing.iter().map(|(l, x)| honor_entry(l, x)).collect();
        let req = Request::post(format!("{API}/update-language-info"))
            .headers(&h)
            .query("appId", &app_id)
            .json(serde_json::json!({"languageInfoList": list, "setAll": 0}));
        ok(&send(t, &req)?, "update-language-info")?;
        Ok(())
    }

    fn media_calls(
        &self,
        lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<Vec<PlannedCall>> {
        let mut calls = vec![];
        if let Some(ic) = icon {
            calls.push(
                PlannedCall::new("upload_icon", "POST", format!("{API}/get-file-upload-url → file-upload"))
                    .param("fileName", &ic.name)
                    .param("fileType", "1 (应用图标)")
                    .param("size", format!("{}×{} · {} B", ic.width, ic.height, ic.size)),
            );
        }
        if !screenshots.is_empty() {
            let landscape = screenshots[0].orientation == "landscape";
            let ft = if landscape { "2 (横屏截图)" } else { "3 (竖屏截图)" };
            for sc in screenshots {
                calls.push(
                    PlannedCall::new("upload_screenshot", "POST", format!("{API}/get-file-upload-url → file-upload"))
                        .param("fileName", &sc.name)
                        .param("fileType", ft)
                        .param("size", format!("{}×{} · {} B", sc.width, sc.height, sc.size)),
                );
            }
        }
        calls.push(
            PlannedCall::new("bind_media", "POST", format!("{API}/update-file-info"))
                .param("languageId", lang)
                .param("count", (usize::from(icon.is_some()) + screenshots.len()).to_string()),
        );
        Ok(calls)
    }

    fn put_media(
        &self,
        t: &dyn Transport,
        package: &str,
        lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        let h = self.auth(t)?;
        let app_id = self.app_id(t, &h, package)?;
        let mut req_list: Vec<Value> = vec![];
        let mut file_refs: Vec<(&crate::metadata::MediaFile, Option<usize>)> = vec![];
        if let Some(ic) = icon {
            req_list.push(serde_json::json!({
                "fileName": ic.name,
                "fileType": 1,
                "fileSize": ic.size,
                "fileSha256": ic.sha256,
            }));
            file_refs.push((ic, None));
        }
        if !screenshots.is_empty() {
            let ft = if screenshots[0].orientation == "landscape" { 2 } else { 3 };
            for (idx, sc) in screenshots.iter().enumerate() {
                req_list.push(serde_json::json!({
                    "fileName": sc.name,
                    "fileType": ft,
                    "fileSize": sc.size,
                    "fileSha256": sc.sha256,
                }));
                file_refs.push((sc, Some(idx)));
            }
        }
        if req_list.is_empty() {
            return Ok(());
        }
        let req = Request::post(format!("{API}/get-file-upload-url"))
            .headers(&h)
            .query("appId", &app_id)
            .json(Value::Array(req_list));
        let d = ok(&send(t, &req)?, "get-file-upload-url")?;
        let arr = d.as_array().ok_or_else(|| StoreError::api("no_objects", "get-file-upload-url: empty list"))?;

        let mut bindings: Vec<Value> = vec![];
        for (mf, order) in file_refs {
            let entry = arr
                .iter()
                .find(|x| x["fileName"].as_str() == Some(mf.name.as_str()))
                .ok_or_else(|| StoreError::api("no_object", format!("missing upload objectId for {}", mf.name)))?;
            let object_id = entry["objectId"].clone();
            let oid = str_of(&object_id).ok_or_else(|| StoreError::api("no_object", "invalid objectId"))?;
            let mime = if mf.format == "png" { "image/png" } else { "image/jpeg" };
            let up = Request::post(format!("{API}/file-upload"))
                .headers(&h)
                .query("appId", &app_id)
                .query("objectId", &oid)
                .multipart(vec![Part::file("file", Path::new(&mf.path), mime)]);
            ok(&send(t, &up)?, "file-upload")?;
            let mut b = serde_json::json!({"objectId": object_id, "languageId": lang});
            if let Some(ord) = order {
                b["order"] = Value::Number(ord.into());
            }
            bindings.push(b);
        }
        let bind_req = Request::post(format!("{API}/update-file-info"))
            .headers(&h)
            .query("appId", &app_id)
            .json(serde_json::json!({"bindingFileList": bindings}));
        ok(&send(t, &bind_req)?, "update-file-info")?;
        Ok(())
    }

    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        self.auth(t)?;
        Ok(Verified::Online)
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        if input.notes.chars().count() > NOTES_MAX {
            return Err(StoreError::new(ErrorKind::Local, format!("release notes are longer than Honor's {NOTES_MAX} characters")));
        }
        let mut c = vec![
            PlannedCall::new("upload_url", "POST", format!("{API}/get-file-upload-url"))
                .param("fileType", "100 (APK)")
                .param("fileSha256", &info.sha256)
                .file(info),
            PlannedCall::new("upload", "POST", format!("{API}/file-upload")).file(info),
            PlannedCall::new("bind", "POST", format!("{API}/update-file-info")).param("bindingFileList", "objectId of the upload"),
        ];
        if !input.notes.is_empty() {
            c.push(PlannedCall::new("notes", "POST", format!("{API}/update-language-info")).param("languageId",input.language()).param("newFeature", &input.notes).param("setAll", "0 (other languages untouched)"));
        }
        if let Some(icp) = input.icp_number.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            c.push(
                PlannedCall::new("icp", "POST", format!("{API}/update-basic-info"))
                    .param("appRegistrationNumber", icp),
            );
        }
        let mut submit = PlannedCall::new("submit", "POST", format!("{API}/submit-audit"));
        submit = match input.release_at {
            Some(at) => submit.param("releaseType", "2 (scheduled)").param("releaseTime", crate::release::china_time(at)),
            None => submit.param("releaseType", "1 (everyone, once approved)"),
        };
        let ri = input.review_info.normalized();
        if ri.has_account() {
            submit = submit.param("testAccount", &ri.account);
        }
        if let Some(tc) = ri.notes_text(500) {
            submit = submit.param("testComment", crate::apps::ReviewInfo::truncate_chars(&tc, 500));
        }
        c.push(submit);
        Ok(c)
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let h = self.auth(t).map_err(at("auth"))?;
        let app_id = self.app_id(t, &h, &info.package).map_err(at("app_id"))?;

        let req = Request::post(format!("{API}/get-file-upload-url"))
            .headers(&h)
            .query("appId", &app_id)
            .json(serde_json::json!([{"fileName": info.file_name, "fileType": 100, "fileSize": info.size, "fileSha256": info.sha256}]));
        let d = ok(&send(t, &req).map_err(at("upload_url"))?, "get-file-upload-url").map_err(at("upload_url"))?;
        let object_id = d.as_array().and_then(|a| a.first()).map(|x| x["objectId"].clone()).filter(|v| !v.is_null());
        let Some(object_id) = object_id else {
            return Err(("upload_url".into(), StoreError::api("no_object", "get-file-upload-url: no objectId")));
        };
        let oid = str_of(&object_id).unwrap_or_default();
        done.complete("upload_url")?;

        let req = Request::post(format!("{API}/file-upload"))
            .headers(&h)
            .query("appId", &app_id)
            .query("objectId", &oid)
            .multipart(vec![Part::file("file", Path::new(&info.path), "application/vnd.android.package-archive")]);
        ok(&send(t, &req).map_err(at("upload"))?, "file-upload").map_err(at("upload"))?;
        done.complete("upload")?;

        let req = Request::post(format!("{API}/update-file-info"))
            .headers(&h)
            .query("appId", &app_id)
            .json(serde_json::json!({"bindingFileList": [{"objectId": object_id}]}));
        ok(&send(t, &req).map_err(at("bind"))?, "update-file-info").map_err(at("bind"))?;
        done.complete("bind")?;

        if !input.notes.is_empty() {
            // Send the chosen language back with the new notes; setAll 0
            // leaves every other language as it is.
            let req = Request::get(format!("{API}/get-app-detail")).headers(&h).query("appId", &app_id);
            let d = ok(&send(t, &req).map_err(at("notes"))?, "get-app-detail").map_err(at("notes"))?;
            let target_lang=Some(input.language());
            let langs = d["languageInfo"].as_array().cloned().unwrap_or_default();
            let Some(l) = langs.iter().find(|l| l["languageId"].as_str() == target_lang) else {
                return Err(("notes".into(), StoreError::api("no_language", "get-app-detail: the app has no language info")));
            };
            let mut entry = serde_json::json!({
                "languageId": l["languageId"], "appName": l["appName"], "intro": l["intro"], "newFeature": input.notes,
            });
            if !l["briefIntro"].is_null() {
                entry["briefIntro"] = l["briefIntro"].clone();
            }
            let req = Request::post(format!("{API}/update-language-info"))
                .headers(&h)
                .query("appId", &app_id)
                .json(serde_json::json!({"languageInfoList": [entry], "setAll": 0}));
            ok(&send(t, &req).map_err(at("notes"))?, "update-language-info").map_err(at("notes"))?;
            done.complete("notes")?;
        }

        if let Some(icp) = input.icp_number.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let ireq = Request::post(format!("{API}/update-basic-info"))
                .headers(&h)
                .query("appId", &app_id)
                .json(serde_json::json!({"appRegistrationNumber": icp}));
            if ok(&send(t, &ireq).map_err(at("icp"))?, "update-basic-info").is_ok() {
                done.complete("icp")?;
            }
        }

        let mut body = match input.release_at {
            Some(ts) => serde_json::json!({"releaseType": 2, "releaseTime": crate::release::china_time(ts)}),
            None => serde_json::json!({"releaseType": 1}),
        };
        let ri = input.review_info.normalized();
        if ri.has_account() {
            body["testAccount"] = Value::String(ri.account.clone());
            let pw = if ri.is_sms() && ri.password.is_empty() { &ri.access_code } else { &ri.password };
            if !pw.is_empty() {
                body["testPassword"] = Value::String(pw.clone());
            }
        }
        let mut comment_parts: Vec<String> = vec![];
        if ri.is_sms() && !ri.access_code.is_empty() {
            comment_parts.push(format!("登录方式：短信验证码，验证码：{}", ri.access_code));
        } else if !ri.access_code.is_empty() {
            comment_parts.push(format!("附加口令/邀请码：{}", ri.access_code));
        }
        if !ri.notes.is_empty() {
            comment_parts.push(ri.notes.clone());
        }
        if !comment_parts.is_empty() {
            body["testComment"] = Value::String(crate::apps::ReviewInfo::truncate_chars(&comment_parts.join("；"), 500));
        }
        let req = Request::post(format!("{API}/submit-audit")).headers(&h).query("appId", &app_id).json(body);
        let d = ok(&send(t, &req).map_err(at("submit"))?, "submit-audit").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(str_of(&d))
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let h = self.auth(t)?;
        let req = Request::get(format!("{API}/get-app-id"))
            .headers(&h)
            .query("pkgName", package);
        let data = ok(&send(t, &req)?, "get-app-id")?;
        let app_id = data
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|i| i["packageName"].as_str() == Some(package))
            })
            .and_then(|i| str_of(&i["appId"]));
        let Some(app_id) = app_id else {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        };

        let req = Request::get(format!("{API}/get-app-detail"))
            .headers(&h)
            .query("appId", &app_id);
        let d = ok(&send(t, &req)?, "get-app-detail")?;
        let basic = &d["basicInfo"];
        let default_lang = basic["defaultLanguage"].as_str();
        let langs = d["languageInfo"].as_array().cloned().unwrap_or_default();
        let lang = langs
            .iter()
            .find(|l| l["languageId"].as_str() == default_lang)
            .or(langs.first());

        let files = d["fileInfo"].as_array().cloned().unwrap_or_default();
        let target_lang = lang.and_then(|l| l["languageId"].as_str());
        let icon_url = files
            .iter()
            .filter(|f| int_of(&f["fileType"]) == Some(1))
            .find(|f| target_lang.is_none() || f["languageId"].as_str() == target_lang)
            .or_else(|| files.iter().find(|f| int_of(&f["fileType"]) == Some(1)))
            .and_then(|f| str_of(&f["fileUrl"]));
        let mut shot_entries: Vec<(i64, String)> = files
            .iter()
            .filter(|f| matches!(int_of(&f["fileType"]), Some(2) | Some(3)))
            .filter(|f| target_lang.is_none() || f["languageId"].as_str() == target_lang || f["languageId"].is_null())
            .filter_map(|f| Some((int_of(&f["order"]).unwrap_or(99), str_of(&f["fileUrl"])?)))
            .collect();
        shot_entries.sort_by_key(|(ord, _)| *ord);
        let screenshots: Vec<String> = shot_entries.into_iter().map(|(_, u)| u).collect();

        let detail = StoreDetail {
            icon_url,
            screenshots,
            short_description: lang.and_then(|l| str_of(&l["briefIntro"])),
            description: lang.and_then(|l| str_of(&l["intro"])),
            release_notes: lang.and_then(|l| str_of(&l["newFeature"])),
            privacy_url: str_of(&basic["privacyPolicyUrl"]),
            icp_number: str_of(&basic["appRegistrationNumber"]),
            icp_entity: str_of(&basic["appRegistrationEntityName"]),
            developer_name: str_of(&basic["devName"]).or_else(|| str_of(&basic["supplyName"])),
            support_email: str_of(&basic["customerServiceEmail"]),
            support_phone: str_of(&basic["customerServiceTel"]),
            website: str_of(&basic["webUrl"]),
            age_rating: int_of(&basic["ratingId"]).map(|r| format!("{r}+")),
            category: str_of(&basic["appClassification"]),
        };

        let mut s = RemoteState {
            app_id: Some(app_id.clone()),
            app_name: lang.and_then(|l| str_of(&l["appName"])),
            version_name: str_of(&d["releaseInfo"]["versionName"]),
            version_code: int_of(&d["releaseInfo"]["versionCode"]),
            detail: (!detail.is_empty()).then_some(detail),
            ..Default::default()
        };

        let req = Request::get(format!("{API}/get-app-current-release"))
            .headers(&h)
            .query("appId", &app_id);
        let rel = ok(&send(t, &req)?, "get-app-current-release")?;
        // The docs show both a list and a single object here.
        let rel = if rel.is_array() { rel[0].clone() } else { rel };
        if let Some(n) = int_of(&rel["auditResult"]) {
            let (text, status) = audit_result(n);
            s.raw_status = if text.is_empty() {
                format!("auditResult={n}")
            } else {
                text.to_string()
            };
            s.status = Some(status);
            if status != Status::Live {
                let shelf_name = s.version_name.clone();
                let shelf_code = s.version_code;
                s.shelf_version_name = shelf_name.clone();
                s.shelf_version_code = shelf_code;
                let rel_name = str_of(&rel["versionName"]).or_else(|| str_of(&rel["pkgVersionName"]));
                let rel_code = int_of(&rel["versionCode"]).or_else(|| int_of(&rel["pkgVersionCode"]));
                if rel_name.is_some() {
                    s.version_name = rel_name;
                }
                if rel_code.is_some() {
                    s.version_code = rel_code;
                }
                if s.reason.is_none()
                    && ((shelf_name.is_some() && shelf_name != s.version_name)
                        || (shelf_code.is_some() && shelf_code != s.version_code))
                {
                    let shelf = match (&shelf_name, shelf_code) {
                        (Some(n), Some(c)) => format!("{n} ({c})"),
                        (Some(n), None) => n.clone(),
                        (None, Some(c)) => format!("({c})"),
                        (None, None) => String::new(),
                    };
                    if !shelf.is_empty() {
                        s.reason = Some(format!("当前线上版本 {shelf}"));
                    }
                }
            }
            if status == Status::Rejected {
                s.reason = str_of(&rel["auditMessage"]);
            }
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    #[test]
    fn in_review() {
        let vault = testutil::vault(
            "honor",
            &[("client_id", "cid"), ("client_secret", "sec-456789")],
        );
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url == TOKEN_URL {
                assert_eq!(req.param("grant_type"), Some("client_credentials"));
                r#"{"access_token":"tok","expires_in":3600}"#
            } else if req.url.ends_with("/get-app-id") {
                r#"{"code":0,"msg":"success","data":[{"packageName":"com.example.app","appId":104000001}]}"#
            } else if req.url.ends_with("/get-app-detail") {
                r#"{"code":0,"data":{"basicInfo":{"defaultLanguage":"zh-CN"},"languageInfo":[{"languageId":"zh-CN","appName":"示例"}],"releaseInfo":{"versionCode":180,"versionName":"1.8.0"}}}"#
            } else {
                r#"{"code":0,"data":[{"auditResult":0}]}"#
            })
        });
        let s = query(&vault, &t, "honor", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::InReview));
        assert_eq!(s.app_id.as_deref(), Some("104000001"));
        assert_eq!(s.app_name.as_deref(), Some("示例"));
        assert_eq!(s.version_name.as_deref(), Some("1.8.0"));
    }

    #[test]
    fn release_uploads_binds_notes_and_submits() {
        let v = testutil::vault("honor", &[("client_id", "cid"), ("client_secret", "sec-456789")]);
        let info = testutil::package("app.apk", "com.example.app", 190);
        let input = testutil::input("honor", "修复问题");
        let plan = release_calls(&v, "honor", &info, &input).unwrap();
        let steps: Vec<_> = plan.iter().map(|c| c.step.as_str()).collect();
        assert_eq!(steps, ["upload_url", "upload", "bind", "notes", "submit"]);
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url == TOKEN_URL {
                r#"{"access_token":"tok"}"#
            } else if req.url.ends_with("/get-app-id") {
                r#"{"code":0,"data":[{"packageName":"com.example.app","appId":104000001}]}"#
            } else if req.url.ends_with("/get-file-upload-url") {
                r#"{"code":0,"data":[{"fileName":"app.apk","objectId":777,"uploadUrl":"x"}]}"#
            } else if req.url.ends_with("/get-app-detail") {
                r#"{"code":0,"data":{"basicInfo":{"defaultLanguage":"zh-CN"},"languageInfo":[{"languageId":"zh-CN","appName":"示例","intro":"介绍"}]}}"#
            } else if req.url.ends_with("/submit-audit") {
                r#"{"code":0,"data":"rel-1"}"#
            } else {
                r#"{"code":0,"msg":"ok"}"#
            })
        });
        let mut done = vec![];
        let r = release(&v, &t, "honor", &info, &input, &mut done).unwrap();
        t.lose_final_reply(|wire,progress|release(&v, wire, "honor", &info, &input, progress));
        assert_eq!(r.as_deref(), Some("rel-1"));
        assert_eq!(done, ["upload_url", "upload", "bind", "notes", "submit"]);
        let reqs = t.requests.lock().unwrap();
        let lang = reqs.iter().find(|r| r.url.ends_with("/update-language-info")).unwrap();
        match &lang.body {
            crate::http::Body::Json(j) => {
                assert_eq!(j["setAll"], 0);
                assert_eq!(j["languageInfoList"][0]["newFeature"], "修复问题");
                assert_eq!(j["languageInfoList"][0]["intro"], "介绍");
            }
            _ => panic!(),
        }
        let up = reqs.iter().find(|r| r.url.ends_with("/file-upload")).unwrap();
        assert_eq!(up.param("objectId"), Some("777"));
        assert!(reqs.iter().all(|r| r.param("client_secret").is_none() || r.url == TOKEN_URL));
    }

    #[test]
    fn failed_submit_is_reported_once() {
        let v = testutil::vault("honor", &[("client_id", "cid"), ("client_secret", "sec-456789")]);
        let info = testutil::package("app2.apk", "com.example.app", 190);
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url == TOKEN_URL {
                r#"{"access_token":"tok"}"#
            } else if req.url.ends_with("/get-app-id") {
                r#"{"code":0,"data":[{"packageName":"com.example.app","appId":1}]}"#
            } else if req.url.ends_with("/get-file-upload-url") {
                r#"{"code":0,"data":[{"objectId":5}]}"#
            } else if req.url.ends_with("/submit-audit") {
                r#"{"code":20022,"msg":"app in review"}"#
            } else {
                r#"{"code":0}"#
            })
        });
        let mut done = vec![];
        let (step, e) = release(&v, &t, "honor", &info, &testutil::input("honor", ""), &mut done).unwrap_err();
        assert_eq!(step, "submit");
        assert_eq!(e.code.as_deref(), Some("20022"));
        assert_eq!(done, ["upload_url", "upload", "bind"]);
        let n = t.requests.lock().unwrap().iter().filter(|r| r.url.ends_with("/submit-audit")).count();
        assert_eq!(n, 1, "never retried");
    }
}
