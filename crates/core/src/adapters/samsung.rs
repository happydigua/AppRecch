//! Samsung Galaxy Store Developer API (Content Publish API).
//! Docs: https://developer.samsung.com/galaxy-store/galaxy-store-developer-api.html
//!
//! Auth: a service account ID and its private key sign a JWT (RS256,
//! scope `publishing`) that is exchanged for an access token. The app list
//! has no package names, so each app's details are read until one matches.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::jwt::{read_key_file, rs256};
use super::sign::unix_secs;
use super::*;
use crate::http::Request;

const API: &str = "https://devapi.samsungapps.com";

pub struct Samsung {
    v: Values,
    token: Mutex<Option<String>>,
}

/// Error code for Samsung refusing an app that has never been on sale:
/// its Developer API only updates apps already in service.
pub const NOT_IN_SERVICE: &str = "not_in_service";

fn is_not_in_service(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("app in service") || m.contains("does not support new app registration")
}

/// Statuses that only occur before an app's first sale.
pub fn first_release_status(raw: &str) -> bool {
    matches!(raw, "REGISTERING" | "READY_FOR_REVIEW")
}

/// `contentStatus` to the unified status. Samsung adds values over time;
/// unknown ones stay `Unknown` with the raw text shown.
pub fn map_status(s: &str) -> Status {
    use Status::*;
    match s {
        "FOR_SALE" => Live,
        "READY_FOR_SALE" | "READY_FOR_CHANGE" => Pending,
        "REGISTERING" | "UPDATING" | "RE_REGISTERING" | "CANCELED" => Draft,
        "READY_FOR_REVIEW" => InReview,
        "SUSPENDED" | "TERMINATED" => Withdrawn,
        _ if s.ends_with("_REJECTED") => Rejected,
        _ if s.ends_with("_SUSPENDED") => Withdrawn,
        _ if s.ends_with("_CANCELED") => Draft,
        _ if s.starts_with("BETA_") || s == "READY_FOR_BETA_TESTING" => Unknown,
        _ if s.starts_with("UNDER_")
            || s.starts_with("READY_FOR_")
            || s.starts_with("READY_TO_")
            || s.ends_with("_DELAYED") =>
        {
            InReview
        }
        _ => Unknown,
    }
}

/// Samsung errors look like `{"code":"AUTH_REQUIRE","message":"..."}` or
/// `{"ok":false,"errorCode":...,"errorMsg":...}`.
fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    if (200..300).contains(&r.status) && j["ok"].as_bool() != Some(false) {
        return Ok(j);
    }
    let code = str_of(&j["body"]["errorCode"])
        .or_else(|| str_of(&j["body"]["code"]))
        .or_else(|| str_of(&j["code"]))
        .or_else(|| str_of(&j["errorCode"]))
        .or_else(|| str_of(&j["resultCode"]))
        .unwrap_or_else(|| r.status.to_string());
    let nested = str_of(&j["body"]["errorMessage"])
        .or_else(|| str_of(&j["body"]["errorMsg"]))
        .or_else(|| str_of(&j["body"]["message"]))
        .or_else(|| str_of(&j["body"]["resultMessage"]))
        .or_else(|| str_of(&j["errorMessage"]))
        .or_else(|| str_of(&j["errorMsg"]))
        .or_else(|| str_of(&j["resultMessage"]))
        .or_else(|| str_of(&j["detail"]));
    let top_msg = str_of(&j["message"]).unwrap_or_default();
    let msg = if let Some(n) = nested {
        n
    } else if !top_msg.is_empty() && !top_msg.starts_with("Request failed with status code") {
        top_msg
    } else {
        // Recognize known errors without returning the complete API body.
        if is_not_in_service(&r.text) {
            return Err(StoreError::api(NOT_IN_SERVICE, format!("{what}: not in service")));
        }
        if r.text.to_ascii_lowercase().contains("status is not registration") {
            "status is not registration".to_string()
        } else {
            top_msg
        }
    };
    if is_not_in_service(&msg) {
        return Err(StoreError::api(NOT_IN_SERVICE, format!("{what}: {msg}")));
    }
    if msg.to_ascii_lowercase().contains("status is not registration") {
        return Err(StoreError::api(
            "in_review",
            format!("{what}: {msg}（三星当前已有版本处于审核或待发布状态，接口不允许修改素材或提交更新；请等待审核完成，或先到 Samsung Seller Portal 取消/撤回当前审核后再试）"),
        ));
    }
    let e = StoreError::api(code, format!("{what}: {msg}"));
    Err(if r.status == 401 || r.status == 403 {
        auth_failed(e)
    } else {
        e
    })
}

/// `contentSubmit` answers 204 with no body when it worked.
fn ok_submit(r: &Response) -> Result<Value> {
    if (200..300).contains(&r.status) && r.text.trim().is_empty() {
        return Ok(Value::Null);
    }
    ok(r, "contentSubmit")
}

/// Samsung `POST /seller/contentUpdate` strictly requires `contentId`,
/// `defaultLanguageCode`, `paid`, and `publicationType`.
fn base_update_payload(id: &str, info: &Value) -> Value {
    let mut payload = json!({
        "contentId": id,
        "defaultLanguageCode": str_of(&info["defaultLanguageCode"]).unwrap_or_else(|| "ENG".to_string()),
        "paid": str_of(&info["paid"]).unwrap_or_else(|| "N".to_string()),
        "publicationType": str_of(&info["publicationType"]).unwrap_or_else(|| "03".to_string()),
    });
    if let Some(title) = str_of(&info["appTitle"]) {
        payload["appTitle"] = json!(title);
    }
    payload
}

impl Samsung {
    pub fn new(v: Values) -> Self {
        Samsung {
            v,
            token: Mutex::new(None),
        }
    }

    fn headers(&self, t: &dyn Transport) -> Result<Vec<(String, String)>> {
        let sa = self.v["service_account_id"].clone();
        let cached = self.token.lock().unwrap().clone();
        let token = match cached {
            Some(tok) => tok,
            None => {
                let pem = read_key_file(&self.v["key_file"], "private key file")?;
                let now = unix_secs();
                let jwt = rs256(
                    json!({}),
                    &json!({"iss": sa, "scopes": ["publishing"], "iat": now, "exp": now + 1200}),
                    &pem,
                )?;
                let req = Request::post(format!("{API}/auth/accessToken"))
                    .header("Authorization", &format!("Bearer {jwt}"))
                    .header("Content-Type", "application/json");
                let j = ok(&send(t, &req)?, "accessToken").map_err(auth_failed)?;
                let tok = str_of(&j["createdItem"]["accessToken"]).ok_or_else(|| {
                    StoreError::new(ErrorKind::AuthFailed, "accessToken: no token in response")
                })?;
                *self.token.lock().unwrap() = Some(tok.clone());
                tok
            }
        };
        Ok(vec![
            ("Authorization".into(), format!("Bearer {token}")),
            ("service-account-id".into(), sa),
        ])
    }

    fn find_content(&self, t: &dyn Transport, h: &[(String, String)], package: &str) -> Result<(String, Value)> {
        let (id, info, _) = self.find_content_with_lock(t, h, package)?;
        Ok((id, info))
    }

    /// Returns `(contentId, preferredInfo, blockingReviewStatus)` where
    /// `blockingReviewStatus` is `Some(raw)` if any sibling entry for the same
    /// `contentId` is already in review or waiting for release (Samsung rejects
    /// `contentUpdate` with "The application status is not REGISTRATION" then).
    fn find_content_with_lock(
        &self,
        t: &dyn Transport,
        h: &[(String, String)],
        package: &str,
    ) -> Result<(String, Value, Option<String>)> {
        let req = Request::get(format!("{API}/seller/contentList")).headers(h);
        let list = ok(&send(t, &req)?, "contentList")?;
        let mut ids: Vec<String> = Vec::new();
        let mut list_blocking: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        if let Some(arr) = list.as_array() {
            for c in arr {
                if let Some(id) = str_of(&c["contentId"]) {
                    let st = str_of(&c["contentStatus"]).unwrap_or_default();
                    if matches!(map_status(&st), Status::InReview | Status::Pending) {
                        list_blocking.entry(id.clone()).or_insert(st);
                    }
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        for id in ids {
            let req = Request::get(format!("{API}/seller/contentInfo"))
                .headers(h)
                .query("contentId", &id);
            let j = ok(&send(t, &req)?, "contentInfo")?;
            let entries: Vec<&Value> = if let Some(arr) = j.as_array() {
                arr.iter().collect()
            } else {
                vec![&j]
            };
            let matches_pkg = |info: &&Value| {
                info["binaryList"]
                    .as_array()
                    .map(|b| b.iter().any(|x| x["packageName"].as_str() == Some(package)))
                    .unwrap_or(false)
            };
            let chosen = entries
                .iter()
                .copied()
                .find(|info| matches_pkg(info) && map_status(&str_of(&info["contentStatus"]).unwrap_or_default()) == Status::Live)
                .or_else(|| entries.iter().copied().find(matches_pkg));
            if let Some(info) = chosen {
                let blocking = entries
                    .iter()
                    .find_map(|e| {
                        let st = str_of(&e["contentStatus"]).unwrap_or_default();
                        matches!(map_status(&st), Status::InReview | Status::Pending).then_some(st)
                    })
                    .or_else(|| list_blocking.get(&id).cloned());
                return Ok((id, info.clone(), blocking));
            }
        }
        Err(StoreError::new(ErrorKind::AppNotFound, package))
    }

    fn upload_file(
        &self,
        t: &dyn Transport,
        h: &[(String, String)],
        path: &std::path::Path,
        mime: &str,
    ) -> Result<String> {
        let sreq = Request::post(format!("{API}/seller/createUploadSessionId"))
            .headers(h)
            .header("Content-Type", "application/json")
            .json(json!({}));
        let sj = ok(&send(t, &sreq)?, "createUploadSessionId")?;
        let session_id = str_of(&sj["sessionId"])
            .ok_or_else(|| StoreError::api("no_session", "createUploadSessionId: missing sessionId"))?;
        let upload_url = str_of(&sj["url"])
            .unwrap_or_else(|| "https://seller.samsungapps.com/galaxyapi/fileUpload".to_string());
        let ureq = Request::post(upload_url)
            .headers(h)
            .multipart(vec![
                crate::http::Part::text("sessionId", &session_id),
                crate::http::Part::file("file", path, mime),
            ]);
        let uj = ok(&send(t, &ureq)?, "fileUpload")?;
        str_of(&uj["fileKey"])
            .or_else(|| str_of(&uj["filekey"]))
            .ok_or_else(|| StoreError::api("no_file_key", "fileUpload: missing fileKey"))
    }
}

impl Adapter for Samsung {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let h = self.headers(t)?;
        let (id, live, blocking) = self.find_content_with_lock(t, &h, package)?;
        let max = |e: &Value| {
            e["binaryList"].as_array().into_iter().flatten().filter(|b| b["packageName"].as_str() == Some(package)).filter_map(|b| int_of(&b["versionCode"])).max()
        };
        let code = max(&live);
        let mut drafts = vec![];
        if blocking.is_none() {
            let j = ok(&send(t, &Request::get(format!("{API}/seller/contentInfo")).headers(&h).query("contentId", &id))?, "contentInfo")?;
            let entries = j.as_array().cloned().unwrap_or_else(|| vec![j.clone()]);
            drafts = entries.iter().filter(|e| map_status(&str_of(&e["contentStatus"]).unwrap_or_default()) != Status::Live).map(max).collect();
        }
        let blocked = if blocking.is_some() {
            in_review()
        } else if map_status(&str_of(&live["contentStatus"]).unwrap_or_default()) != Status::Live {
            not_on_sale()
        } else if drafts.iter().any(|d| d.is_some() && *d != code) {
            other_version()
        } else {
            None
        };
        // Only the default language can be changed without resending the others.
        let def = str_of(&live["defaultLanguageCode"]).unwrap_or_else(|| "ENG".into());
        let lang = match def.as_str() {
            "ZHO" | "CHS" => "zh-CN",
            "ENG" => "en-US",
            "KOR" => "ko-KR",
            "POR" => "pt-BR",
            other => other,
        };
        let text = crate::metadata::Text {
            name: str_of(&live["appTitle"]),
            short_description: str_of(&live["shortDescription"]),
            description: str_of(&live["longDescription"]),
            release_notes: str_of(&live["newFeature"]),
        };
        Ok(Current {
            listing: Some([(lang.to_string(), text)].into()),
            version: live["binaryList"].as_array().into_iter().flatten().max_by_key(|b| int_of(&b["versionCode"])).and_then(|b| str_of(&b["versionName"])),
            snapshot: format!("{id} {code:?} {drafts:?} {blocking:?}"),
            blocked,
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let mut c = vec![];
        if up.has_media() {
            c.push(PlannedCall::new("sync_media", "POST", format!("{API}/seller/createUploadSessionId")).param("count", usize::from(up.icon.is_some()) + up.screenshots.len()));
        }
        let mut u = PlannedCall::new("listing", "POST", format!("{API}/seller/contentUpdate"));
        for (k, v) in [("appTitle", &up.changed.name), ("shortDescription", &up.changed.short_description), ("longDescription", &up.changed.description), ("newFeature", &up.changed.release_notes)] {
            if let Some(v) = v {
                u = u.param(k, v);
            }
        }
        c.push(u);
        c.push(PlannedCall::new("submit", "POST", format!("{API}/seller/contentSubmit")));
        Ok(c)
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let h = self.headers(t).map_err(at("check"))?;
        let (id, live) = self.find_content(t, &h, package).map_err(at("check"))?;
        let mut body = base_update_payload(&id, &live);
        for (k, v) in [("appTitle", &up.changed.name), ("shortDescription", &up.changed.short_description), ("longDescription", &up.changed.description), ("newFeature", &up.changed.release_notes)] {
            if let Some(v) = v {
                body[k] = json!(v);
            }
        }
        if up.has_media() {
            let key = |mf: &crate::metadata::MediaFile| {
                let mime = if mf.format == "jpeg" { "image/jpeg" } else { "image/png" };
                self.upload_file(t, &h, std::path::Path::new(&mf.path), mime).map_err(at("sync_media"))
            };
            if let Some(ic) = &up.icon {
                body["iconKey"] = json!(key(ic)?);
            }
            let mut shots = vec![];
            for sc in up.screenshots.iter().take(8) {
                shots.push(json!({"screenshotKey": key(sc)?, "reuseYn": false}));
            }
            if !shots.is_empty() {
                body["screenshots"] = json!(shots);
            }
            done.complete("sync_media")?;
        }
        let post = |path: &str, body: Value| Request::post(format!("{API}/seller/{path}")).headers(&h).header("Content-Type", "application/json").json(body);
        ok(&send(t, &post("contentUpdate", body)).map_err(at("listing"))?, "contentUpdate").map_err(at("listing"))?;
        done.complete("listing")?;
        ok_submit(&send(t, &post("contentSubmit", json!({"contentId": id}))).map_err(at("submit"))?).map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(Some(id))
    }

    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        self.headers(t)?;
        Ok(Verified::Online)
    }

    fn list_apps(&self, t: &dyn Transport) -> Result<Vec<super::ListedApp>> {
        let h = self.headers(t)?;
        let req = Request::get(format!("{API}/seller/contentList")).headers(&h);
        let list = ok(&send(t, &req)?, "contentList")?;
        let mut out = vec![];
        // contentList has no package names; contentInfo does. Cap the calls.
        for c in list.as_array().into_iter().flatten().take(100) {
            let Some(id) = str_of(&c["contentId"]) else {
                continue;
            };
            let req = Request::get(format!("{API}/seller/contentInfo"))
                .headers(&h)
                .query("contentId", &id);
            let j = ok(&send(t, &req)?, "contentInfo")?;
            let info = if j.is_array() { &j[0] } else { &j };
            let package = info["binaryList"]
                .as_array()
                .and_then(|b| b.iter().find_map(|x| str_of(&x["packageName"])))
                .unwrap_or_default();
            out.push(super::ListedApp {
                store: String::new(),
                package,
                name: str_of(&info["appTitle"]).or_else(|| str_of(&c["contentName"])),
                app_id: Some(id),
            });
        }
        Ok(out)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let h = self.headers(t)?;
        let req = Request::get(format!("{API}/seller/contentList")).headers(&h);
        let list = ok(&send(t, &req)?, "contentList")?;
        let mut ids: Vec<String> = Vec::new();
        let mut live_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut list_active: std::collections::HashMap<String, String> = std::collections::HashMap::new();
        if let Some(arr) = list.as_array() {
            for c in arr {
                if let Some(id) = str_of(&c["contentId"]) {
                    let st = str_of(&c["contentStatus"]).unwrap_or_default();
                    let mapped = map_status(&st);
                    if mapped == Status::Live {
                        live_ids.insert(id.clone());
                    } else if matches!(mapped, Status::InReview | Status::Pending | Status::Rejected) {
                        list_active.entry(id.clone()).or_insert(st);
                    }
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        for id in ids {
            let req = Request::get(format!("{API}/seller/contentInfo"))
                .headers(&h)
                .query("contentId", &id);
            let j = ok(&send(t, &req)?, "contentInfo")?;
            let entries: Vec<&Value> = if let Some(arr) = j.as_array() {
                arr.iter().collect()
            } else {
                vec![&j]
            };
            let has_live_entry = live_ids.contains(&id)
                || entries
                    .iter()
                    .any(|e| map_status(&str_of(&e["contentStatus"]).unwrap_or_default()) == Status::Live);
            let matches_pkg = |e: &&Value| {
                e["binaryList"]
                    .as_array()
                    .map(|b| b.iter().any(|x| x["packageName"].as_str() == Some(package)))
                    .unwrap_or(false)
            };
            let live_entry = entries
                .iter()
                .copied()
                .find(|e| matches_pkg(e) && map_status(&str_of(&e["contentStatus"]).unwrap_or_default()) == Status::Live);
            let non_live_entry = entries
                .iter()
                .copied()
                .find(|e| matches_pkg(e) && map_status(&str_of(&e["contentStatus"]).unwrap_or_default()) != Status::Live);
            // Prefer an active in-review / pending / rejected update entry for status
            // reporting so the UI warns before submitting, while keeping the FOR_SALE
            // shelf version populated so `samsung_not_in_service` never misfires.
            let active_update = non_live_entry.filter(|e| {
                let st = map_status(&str_of(&e["contentStatus"]).unwrap_or_default());
                matches!(st, Status::InReview | Status::Pending | Status::Rejected)
            });
            let Some(info) = active_update.or(live_entry).or(non_live_entry) else {
                continue;
            };
            let max_bin = |entry: &Value| -> Option<Value> {
                entry["binaryList"]
                    .as_array()
                    .and_then(|b| {
                        b.iter()
                            .filter(|x| x["packageName"].as_str() == Some(package))
                            .max_by_key(|x| int_of(&x["versionCode"]).unwrap_or(0))
                            .cloned()
                    })
            };
            let Some(bin) = max_bin(info) else {
                continue;
            };
            let shelf_bin = live_entry.and_then(max_bin);
            let shelf_version_name = shelf_bin.as_ref().and_then(|b| str_of(&b["versionName"]));
            let shelf_version_code = shelf_bin.as_ref().and_then(|b| int_of(&b["versionCode"]));
            let raw = if active_update.is_some() {
                str_of(&info["contentStatus"]).unwrap_or_default()
            } else if let Some(st) = list_active.get(&id) {
                st.clone()
            } else if has_live_entry {
                "FOR_SALE".to_string()
            } else {
                str_of(&info["contentStatus"]).unwrap_or_default()
            };
            let status = map_status(&raw);
            let reason = if status == Status::Rejected {
                str_of(&info["reviewComment"])
            } else {
                None
            };
            let icon_url = str_of(&info["icon"])
                .or_else(|| str_of(&info["appIconUrl"]))
                .or_else(|| str_of(&info["iconUrl"]));
            let extract_shots = |arr: Option<&Vec<Value>>| -> Vec<String> {
                arr.into_iter()
                    .flatten()
                    .filter_map(|x| {
                        str_of(&x["screenshotPath"])
                            .or_else(|| str_of(x))
                            .or_else(|| str_of(&x["screenshotUrl"]))
                            .or_else(|| str_of(&x["url"]))
                    })
                    .collect()
            };
            let mut screenshots = extract_shots(
                info["screenshots"]
                    .as_array()
                    .or_else(|| info["screenshotList"].as_array()),
            );
            if screenshots.is_empty() {
                if let Some(langs) = info["addLanguage"].as_array() {
                    for l in langs {
                        let s = extract_shots(l["screenshots"].as_array());
                        if !s.is_empty() {
                            screenshots = s;
                            break;
                        }
                    }
                }
            }
            let miit = if info["miitData"].is_object() {
                Some(&info["miitData"])
            } else {
                info["addLanguage"].as_array().and_then(|langs| {
                    langs
                        .iter()
                        .find_map(|l| l["miitDataLang"].is_object().then_some(&l["miitDataLang"]))
                })
            };
            let icp_number = miit.and_then(|m| str_of(&m["miitNum"]));
            let icp_entity = miit.and_then(|m| str_of(&m["miitCmpnyNm"]));
            let age_rating = str_of(&info["ageLimit"]).map(|a| {
                if a.chars().all(|c| c.is_ascii_digit()) {
                    format!("{a}+")
                } else {
                    a
                }
            });
            let detail = StoreDetail {
                icon_url,
                screenshots,
                short_description: str_of(&info["shortDescription"]),
                description: str_of(&info["longDescription"])
                    .or_else(|| str_of(&info["appDescription"]))
                    .or_else(|| str_of(&info["description"])),
                release_notes: str_of(&info["newFeature"]),
                privacy_url: str_of(&info["privacyPolicyUrl"]),
                icp_number,
                icp_entity,
                support_email: str_of(&info["supportEmail"]),
                website: str_of(&info["supportSiteUrl"]).or_else(|| str_of(&info["openSourceUrl"])),
                age_rating,
                ..Default::default()
            };
            return Ok(RemoteState {
                app_id: Some(id),
                app_name: str_of(&info["appTitle"]),
                version_name: str_of(&bin["versionName"]),
                version_code: int_of(&bin["versionCode"]),
                shelf_version_name,
                shelf_version_code,
                status: (!raw.is_empty()).then_some(status),
                raw_status: raw,
                reason,
                detail: (!detail.is_empty()).then_some(detail),
                ..Default::default()
            });
        }
        Err(StoreError::new(ErrorKind::AppNotFound, package))
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let h = self.headers(t)?;
        let (_id, info) = self.find_content(t, &h, package)?;
        let mut out = crate::metadata::Listing::new();
        let def_lang = str_of(&info["defaultLanguageCode"]).unwrap_or_else(|| "ENG".to_string());
        let lang_key = match def_lang.as_str() {
            "ZHO" | "CHS" => "zh-CN",
            "KOR" => "ko-KR",
            "POR" => "pt-BR",
            _ => "en-US",
        };
        let txt = crate::metadata::Text {
            name: str_of(&info["appTitle"]),
            short_description: str_of(&info["shortDescription"]),
            description: str_of(&info["longDescription"])
                .or_else(|| str_of(&info["appDescription"]))
                .or_else(|| str_of(&info["description"])),
            release_notes: str_of(&info["newFeature"]),
        };
        if !txt.is_empty() {
            out.insert(lang_key.to_string(), txt);
        }
        if let Some(langs) = info["addLanguage"].as_array() {
            for l in langs {
                let code = str_of(&l["languageCode"]).unwrap_or_default();
                if code.is_empty() {
                    continue;
                }
                let k = match code.as_str() {
                    "ZHO" | "CHS" => "zh-CN".to_string(),
                    "ENG" => "en-US".to_string(),
                    "KOR" => "ko-KR".to_string(),
                    "POR" => "pt-BR".to_string(),
                    other => other.to_string(),
                };
                let t2 = crate::metadata::Text {
                    name: str_of(&l["appTitle"]),
                    short_description: None,
                    description: str_of(&l["description"]).or_else(|| str_of(&l["appDescription"])),
                    release_notes: str_of(&l["newFeature"]),
                };
                if !t2.is_empty() {
                    out.insert(k, t2);
                }
            }
        }
        Ok(out)
    }

    fn listing_calls(&self, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        let langs: Vec<String> = listing.keys().cloned().collect();
        Ok(vec![
            PlannedCall::new("notes", "POST", format!("{API}/seller/contentUpdate"))
                .param("languages", langs.join(", ")),
        ])
    }

    fn put_listing(&self, t: &dyn Transport, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
        let h = self.headers(t)?;
        let (id, info) = self.find_content(t, &h, package)?;
        let mut payload = base_update_payload(&id, &info);
        if let Some((_k, first)) = listing.iter().next() {
            if let Some(v) = &first.name {
                payload["appTitle"] = json!(v);
            }
            if let Some(v) = &first.short_description {
                payload["shortDescription"] = json!(v);
            }
            if let Some(v) = &first.description {
                payload["longDescription"] = json!(v);
            }
            if let Some(v) = &first.release_notes {
                payload["newFeature"] = json!(v);
            }
        }
        let req = Request::post(format!("{API}/seller/contentUpdate"))
            .headers(&h)
            .header("Content-Type", "application/json")
            .json(payload);
        ok(&send(t, &req)?, "contentUpdate")?;
        Ok(())
    }

    fn media_calls(
        &self,
        _lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<Vec<PlannedCall>> {
        let mut out = vec![];
        if let Some(ic) = icon {
            out.push(
                PlannedCall::new("sync_media", "POST", format!("{API}/seller/createUploadSessionId"))
                    .param("icon", format!("{} ({}×{})", ic.name, ic.width, ic.height)),
            );
        }
        if !screenshots.is_empty() {
            out.push(
                PlannedCall::new("sync_media", "POST", format!("{API}/seller/contentUpdate"))
                    .param("screenshots", format!("{} file(s)", screenshots.len())),
            );
        }
        Ok(out)
    }

    fn put_media(
        &self,
        t: &dyn Transport,
        package: &str,
        _lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        let h = self.headers(t)?;
        let (id, info, blocking) = self.find_content_with_lock(t, &h, package)?;
        if let Some(st) = blocking {
            return Err(StoreError::api(
                "in_review",
                format!("三星应用商店当前已有版本处于审核或待发布状态（{st}），三星接口在此期间不允许修改图标或截图，请等待审核完成或先到 Samsung Seller Portal 取消当前审核后再同步。"),
            ));
        }
        let mut payload = base_update_payload(&id, &info);
        if let Some(ic) = icon {
            let mime = if ic.format == "jpeg" { "image/jpeg" } else { "image/png" };
            let key = self.upload_file(t, &h, std::path::Path::new(&ic.path), mime)?;
            payload["iconKey"] = json!(key);
        }
        if !screenshots.is_empty() {
            let mut list = vec![];
            for sc in screenshots.iter().take(8) {
                let mime = if sc.format == "jpeg" { "image/jpeg" } else { "image/png" };
                let key = self.upload_file(t, &h, std::path::Path::new(&sc.path), mime)?;
                list.push(json!({ "screenshotKey": key, "reuseYn": false }));
            }
            payload["screenshots"] = json!(list);
        }
        let req = Request::post(format!("{API}/seller/contentUpdate"))
            .headers(&h)
            .header("Content-Type", "application/json")
            .json(payload);
        ok(&send(t, &req)?, "contentUpdate (media)")?;
        Ok(())
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let mut calls = vec![
            PlannedCall::new("upload_url", "POST", format!("{API}/seller/createUploadSessionId")),
            PlannedCall::new("upload", "POST", "https://seller.samsungapps.com/galaxyapi/fileUpload")
                .param("file", format!("{} ({} bytes)", info.file_name, info.size)),
            {
                let mut bc = PlannedCall::new("bind", "POST", format!("{API}/seller/contentUpdate"))
                    .param("newFeature", &input.notes);
                if let Some(rc) = input.review_info.combined_text(500) {
                    bc = bc.param("reviewComment", rc);
                }
                if let Some(icp) = input.icp_number.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    bc = bc.param("miitNum", icp);
                }
                bc
            },
            PlannedCall::new("bind", "POST", format!("{API}/seller/v2/content/binary"))
                .param("file", &info.file_name),
            PlannedCall::new("submit", "POST", format!("{API}/seller/contentSubmit")),
        ];
        if input.sync_media && (input.icon.is_some() || !input.screenshots.is_empty()) {
            calls.insert(2, PlannedCall::new("sync_media", "POST", format!("{API}/seller/contentUpdate")).param("media", "icon/screenshots"));
        }
        Ok(calls)
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let h = self.headers(t).map_err(|e| ("auth".into(), e))?;
        done.complete("auth")?;
        let (id, cur, blocking) = self
            .find_content_with_lock(t, &h, &info.package)
            .map_err(|e| ("app_id".into(), e))?;
        if let Some(st) = blocking {
            return Err((
                "check".into(),
                StoreError::api(
                    "in_review",
                    format!("三星应用商店当前已有版本处于审核或待发布状态（{st}），三星接口在此期间不允许提交新版本。请等待当前审核完成，或先前往 Samsung Seller Portal 取消/撤回当前审核后再提交。"),
                ),
            ));
        }
        done.complete("app_id")?;
        let apk_key = self
            .upload_file(t, &h, &input.package_path, "application/vnd.android.package-archive")
            .map_err(|e| ("upload".into(), e))?;
        done.complete("upload")?;

        let mut payload = base_update_payload(&id, &cur);
        payload["newFeature"] = json!(input.notes);
        if let Some(rc) = input.review_info.combined_text(500) {
            payload["reviewComment"] = json!(rc);
        }
        if let Some(icp) = input.icp_number.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let mut miit = json!({ "miitNum": icp });
            if let Some(ent) = input.icp_entity.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                miit["miitCmpnyNm"] = json!(ent);
            }
            payload["miitData"] = miit;
        }
        // Step 1: contentUpdate creates/updates the REGISTERING draft (no binaryList allowed).
        let req = Request::post(format!("{API}/seller/contentUpdate"))
            .headers(&h)
            .header("Content-Type", "application/json")
            .json(payload);
        ok(&send(t, &req).map_err(|e| ("bind".into(), e))?, "contentUpdate")
            .map_err(|e| ("bind".into(), e))?;

        // Step 2: Register the uploaded APK via POST /seller/v2/content/binary.
        let prev_bin = cur["binaryList"].as_array().and_then(|arr| arr.last());
        let gms = prev_bin
            .and_then(|b| str_of(&b["gms"]))
            .filter(|g| g == "Y" || g == "N")
            .unwrap_or_else(|| "N".to_string());
        let mut bin_payload = json!({
            "contentId": id,
            "gms": gms,
            "filekey": apk_key,
        });
        if let Some(seq) = prev_bin.and_then(|b| str_of(&b["binarySeq"])) {
            bin_payload["binarySeqForDeviceInfo"] = json!(seq);
        }
        let breq = Request::post(format!("{API}/seller/v2/content/binary"))
            .headers(&h)
            .header("Content-Type", "application/json")
            .json(bin_payload);
        ok(&send(t, &breq).map_err(|e| ("bind".into(), e))?, "content/binary")
            .map_err(|e| ("bind".into(), e))?;
        done.complete("bind")?;

        let sreq = Request::post(format!("{API}/seller/contentSubmit"))
            .headers(&h)
            .header("Content-Type", "application/json")
            .json(json!({ "contentId": id }));
        ok_submit(&send(t, &sreq).map_err(|e| ("submit".into(), e))?)
            .map_err(|e| ("submit".into(), e))?;
        done.complete("submit")?;
        Ok(Some(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn creds() -> crate::creds::MemoryVault {
        let d = std::env::temp_dir().join(format!("apprecch-samsung-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let path = d.join("samsung.pem");
        // Written once: parallel tests must not read a half-written key.
        static KEY: std::sync::Once = std::sync::Once::new();
        KEY.call_once(|| std::fs::write(&path, super::super::jwt::tests::test_rsa_pem()).unwrap());
        testutil::vault(
            "samsung",
            &[
                ("service_account_id", "sa-0001"),
                ("key_file", path.to_str().unwrap()),
            ],
        )
    }

    #[test]
    fn finds_app_by_package_in_details() {
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/auth/accessToken") {
                return MockTransport::ok(r#"{"ok":true,"createdItem":{"accessToken":"tok"}}"#);
            }
            assert!(req
                .headers
                .iter()
                .any(|(k, v)| k == "service-account-id" && v == "sa-0001"));
            if req.url.ends_with("/contentList") {
                return MockTransport::ok(
                    r#"[{"contentName":"Other","contentId":"000001000001","contentStatus":"FOR_SALE"},{"contentName":"轻记账","contentId":"000001000002","contentStatus":"CONTENT_REVIEW_REJECTED"}]"#,
                );
            }
            MockTransport::ok(match req.param("contentId") {
                Some("000001000001") => {
                    r#"[{"contentId":"000001000001","appTitle":"Other","contentStatus":"FOR_SALE","binaryList":[{"packageName":"com.other","versionCode":"3","versionName":"1.0"}]}]"#
                }
                _ => {
                    r#"[{"contentId":"000001000002","appTitle":"轻记账","contentStatus":"CONTENT_REVIEW_REJECTED","reviewComment":"Crash on launch","binaryList":[{"packageName":"com.example.app","versionCode":"172","versionName":"1.7.2"},{"packageName":"com.example.app","versionCode":180,"versionName":"1.8.0"}]}]"#
                }
            })
        });
        let s = query(&creds(), &t, "samsung", "com.example.app").unwrap();
        assert_eq!(s.app_id.as_deref(), Some("000001000002"));
        assert_eq!(s.status, Some(Status::Rejected));
        assert_eq!(s.version_code, Some(180));
        assert_eq!(s.reason.as_deref(), Some("Crash on launch"));
        // One token for all calls.
        let n = t
            .requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r.url.ends_with("/accessToken"))
            .count();
        assert_eq!(n, 1);
    }

    #[test]
    fn token_rejected() {
        let t = MockTransport::new(|_| Response {
            status: 401,
            text: r#"{"code":"AUTH_REQUIRE","message":"Invalid JWT"}"#.into(),
            headers: vec![],
        });
        let e = verify(&creds(), &t, "samsung").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AuthFailed);
        assert_eq!(e.code.as_deref(), Some("AUTH_REQUIRE"));
    }

    #[test]
    fn statuses() {
        assert_eq!(map_status("UNDER_DEVICE_TEST"), Status::InReview);
        assert_eq!(map_status("READY_TO_PRE_REVIEWS"), Status::InReview);
        assert_eq!(map_status("PRE_REVIEWS_REJECTED"), Status::Rejected);
        assert_eq!(map_status("READY_FOR_SALE"), Status::Pending);
        assert_eq!(map_status("FOR_SALE"), Status::Live);
        assert_eq!(map_status("SUSPENDED"), Status::Withdrawn);
    }

    #[test]
    fn lists_apps_with_packages() {
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/auth/accessToken") {
                return MockTransport::ok(r#"{"ok":true,"createdItem":{"accessToken":"tok"}}"#);
            }
            if req.url.ends_with("/contentList") {
                return MockTransport::ok(
                    r#"[{"contentName":"轻记账","contentId":"000001000002","contentStatus":"FOR_SALE"}]"#,
                );
            }
            MockTransport::ok(
                r#"[{"contentId":"000001000002","appTitle":"轻记账","binaryList":[{"packageName":"com.example.ledger","versionCode":"12"}]}]"#,
            )
        });
        let list = super::super::list_apps(&creds(), &t, "samsung").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].package, "com.example.ledger");
        assert_eq!(list[0].name.as_deref(), Some("轻记账"));
    }

    #[test]
    fn not_in_service_has_its_own_code() {
        let r = Response {
            status: 400,
            text: r#"{"ok":false,"body":{"errorCode":"400","errorMessage":"You must have an app in service that is already registered on the Seller Portal. The Developer API does not support new app registration."}}"#.into(),
            headers: vec![],
        };
        let e = ok(&r, "contentUpdate (media)").unwrap_err();
        assert_eq!(e.code.as_deref(), Some(NOT_IN_SERVICE));
    }

    #[test]
    fn surfaces_nested_400_error_body() {
        let r = Response {
            status: 400,
            text: r#"{"message":"Request failed with status code 400","body":{"errorCode":"ERR_ICON","errorMessage":"Icon size must be 512x512"}}"#.into(),
            headers: vec![],
        };
        let e = ok(&r, "contentUpdate (media)").unwrap_err();
        assert_eq!(e.code.as_deref(), Some("ERR_ICON"));
        assert!(e.detail.contains("Icon size must be 512x512"), "{}", e.detail);
    }

    #[test]
    fn release_uses_v2_binary_endpoint_without_binary_list_in_content_update() {
        let v = creds();
        let info = testutil::package("s.apk", "com.example.ledger", 10);
        let input = testutil::input("samsung", "修复若干问题");
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/auth/accessToken") {
                MockTransport::ok(r#"{"ok":true,"createdItem":{"accessToken":"tok"}}"#)
            } else if req.url.ends_with("/seller/contentList") {
                MockTransport::ok(r#"[{"contentId":"000001234567","contentName":"轻记账","contentStatus":"FOR_SALE"}]"#)
            } else if req.url.contains("/seller/contentInfo") {
                MockTransport::ok(r#"[{"contentId":"000001234567","appTitle":"轻记账","defaultLanguageCode":"ZHO","paid":"N","publicationType":"03","binaryList":[{"packageName":"com.example.ledger","binarySeq":"2","gms":"N","versionCode":"9"}]}]"#)
            } else if req.url.ends_with("/seller/createUploadSessionId") {
                MockTransport::ok(r#"{"sessionId":"sess-1","url":"https://seller.samsungapps.com/galaxyapi/fileUpload"}"#)
            } else if req.url.ends_with("/galaxyapi/fileUpload") {
                MockTransport::ok(r#"{"fileKey":"fk-123"}"#)
            } else if req.url.ends_with("/seller/contentUpdate") {
                let crate::http::Body::Json(body) = &req.body else { panic!("expected json") };
                assert!(body.get("binaryList").is_none(), "contentUpdate must not include binaryList");
                assert_eq!(body["newFeature"], "修复若干问题");
                MockTransport::ok(r#"{"contentId":"000001234567","contentStatus":"REGISTERING"}"#)
            } else if req.url.ends_with("/seller/v2/content/binary") {
                let crate::http::Body::Json(body) = &req.body else { panic!("expected json") };
                assert_eq!(body["contentId"], "000001234567");
                assert_eq!(body["gms"], "N");
                assert_eq!(body["filekey"], "fk-123");
                assert_eq!(body["binarySeqForDeviceInfo"], "2");
                MockTransport::ok(r#"{"resultCode":"0000","resultMessage":"Ok","data":{"binarySeq":"3"}}"#)
            } else if req.url.ends_with("/seller/contentSubmit") {
                MockTransport::ok(r#"{"contentId":"000001234567"}"#)
            } else {
                panic!("unexpected url: {}", req.url)
            }
        });
        let mut done = vec![];
        let id = super::super::release(&v, &t, "samsung", &info, &input, &mut done).unwrap();
        t.lose_final_reply(|wire,progress|super::super::release(&v, wire, "samsung", &info, &input, progress));
        assert_eq!(id.as_deref(), Some("000001234567"));
        assert_eq!(done, ["auth", "app_id", "upload", "bind", "submit"]);
    }

    #[test]
    fn query_reports_in_review_and_keeps_shelf_version_when_ready_for_review_coexists_with_for_sale() {
        let v = creds();
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/auth/accessToken") {
                MockTransport::ok(r#"{"ok":true,"createdItem":{"accessToken":"tok"}}"#)
            } else if req.url.ends_with("/seller/contentList") {
                MockTransport::ok(r#"[
                    {"contentId":"000001234567","contentName":"曼尔菲菲","contentStatus":"READY_FOR_REVIEW"},
                    {"contentId":"000001234567","contentName":"曼尔菲菲","contentStatus":"FOR_SALE"}
                ]"#)
            } else if req.url.contains("/seller/contentInfo") {
                MockTransport::ok(r#"[
                    {"contentId":"000001234567","contentStatus":"READY_FOR_REVIEW","binaryList":[{"packageName":"com.lv.manerfeifei","versionCode":"13527","versionName":"1.2.41"}]},
                    {"contentId":"000001234567","contentStatus":"FOR_SALE","binaryList":[{"packageName":"com.lv.manerfeifei","versionCode":"13526","versionName":"1.2.40"}]}
                ]"#)
            } else {
                panic!("unexpected url: {}", req.url)
            }
        });
        let st = super::super::query(&v, &t, "samsung", "com.lv.manerfeifei").unwrap();
        assert_eq!(st.status, Some(Status::InReview));
        assert_eq!(st.raw_status, "READY_FOR_REVIEW");
        assert_eq!(st.version_code, Some(13527));
        assert_eq!(st.shelf_version_code, Some(13526));
        assert_eq!(st.shelf_version_name.as_deref(), Some("1.2.40"));
    }
}
