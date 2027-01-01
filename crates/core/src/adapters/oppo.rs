//! OPPO Open Platform publishing API.
//! Docs: https://open.oppomobile.com/new/developmentDoc/info?id=10998

use std::sync::Mutex;

use serde_json::Value;

use super::sign::{hmac_sorted, unix_secs};
use super::*;
use crate::http::{Part, Request};

const API: &str = "https://oop-openapi-cn.heytapmobi.com";

pub struct Oppo {
    v: Values,
    token: Mutex<Option<String>>,
}

/// OPPO reports business results in `errno`; 0 is success.
fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    if r.status == 200 && j["errno"].as_i64() == Some(0) {
        return Ok(j["data"].clone());
    }
    let msg = j["data"]["message"]
        .as_str()
        .or(j["message"].as_str())
        .unwrap_or("");
    let code = str_of(&j["errno"]).unwrap_or_else(|| r.status.to_string());
    Err(StoreError::api(code, format!("{what}: {msg}")))
}

fn is_token_invalid(e: &StoreError) -> bool {
    let lower = e.detail.to_ascii_lowercase();
    lower.contains("access token")
        || lower.contains("token无效")
        || lower.contains("token失效")
        || lower.contains("invalid token")
        || matches!(e.code.as_deref(), Some("10001" | "10002" | "10003" | "10005"))
}

/// OPPO documents no value table for `audit_status`, so classify by the
/// Chinese `audit_status_name`.
pub fn status_from_name(name: &str) -> Status {
    use Status::*;
    if name.contains('撤') {
        Withdrawn
    } else if ["不通过", "驳回", "打回", "拒绝"]
        .iter()
        .any(|w| name.contains(w))
    {
        Rejected
    } else if name.contains("下架") || name.contains("下线") {
        Withdrawn
    } else if ["通过", "上线", "上架"].iter().any(|w| name.contains(w)) {
        Live
    } else if name.contains("审核") {
        InReview
    } else {
        Unknown
    }
}

/// `refuse_reason` is a PHP-serialized array like `a:1:{i:0;s:6:"理由";}`;
/// pull out its strings. Plain strings come back unchanged.
pub fn unserialize_strings(s: &str) -> String {
    if !s.starts_with("a:") {
        return s.to_string();
    }
    let mut out = vec![];
    let mut rest = s;
    while let Some(i) = rest.find("s:") {
        rest = &rest[i + 2..];
        let Some(colon) = rest.find(':') else { break };
        let Ok(len) = rest[..colon].parse::<usize>() else {
            continue;
        };
        let body = &rest[colon + 1..];
        if !body.starts_with('"') || body.len() < len + 1 {
            continue;
        }
        if let Some(text) = body.get(1..1 + len) {
            out.push(text.to_string());
            rest = &body[1 + len..];
        }
    }
    out.join("；")
}

impl Oppo {
    pub fn new(v: Values) -> Self {
        Oppo {
            v,
            token: Mutex::new(None),
        }
    }

    fn token(&self, t: &dyn Transport) -> Result<String> {
        if let Some(tok) = self.token.lock().unwrap().clone() {
            return Ok(tok);
        }
        let req = Request::get(format!("{API}/developer/v1/token"))
            .query("client_id", &self.v["client_id"])
            .query("client_secret", &self.v["client_secret"]);
        let data = ok(&send(t, &req)?, "token").map_err(auth_failed)?;
        let Some(tok) = data["access_token"].as_str().filter(|s| !s.is_empty()) else {
            return Err(StoreError::new(
                ErrorKind::AuthFailed,
                "token: no access_token",
            ));
        };
        *self.token.lock().unwrap() = Some(tok.to_string());
        Ok(tok.to_string())
    }

    fn clear_token(&self) {
        *self.token.lock().unwrap() = None;
    }

    fn post_signed(
        &self,
        t: &dyn Transport,
        path: &str,
        fields: Vec<(String, String)>,
        what: &str,
    ) -> Result<Value> {
        let p = self.signed(t, fields.clone())?;
        let first = ok(&send(t, &Request::post(format!("{API}{path}")).form(p))?, what);
        match first {
            Err(e) if is_token_invalid(&e) => {
                self.clear_token();
                let p2 = self.signed(t, fields)?;
                ok(&send(t, &Request::post(format!("{API}{path}")).form(p2))?, what)
            }
            other => other,
        }
    }

    fn signed(
        &self,
        t: &dyn Transport,
        mut p: Vec<(String, String)>,
    ) -> Result<Vec<(String, String)>> {
        p.push(("access_token".into(), self.token(t)?));
        p.push(("timestamp".into(), unix_secs().to_string()));
        let sign = hmac_sorted(&p, "api_sign", &self.v["client_secret"]);
        p.push(("api_sign".into(), sign));
        Ok(p)
    }
}

/// App info fields `app/upd` needs again with every version, read from
/// `app/info`. OPPO's own page needs a login to read; this list follows
/// open-source clients that cite it (doc 10999).
const RESEND: [&str; 15] = [
    "app_name", "second_category_id", "third_category_id", "summary", "detail_desc", "privacy_source_url",
    "icon_url", "pic_url", "test_desc", "copyright_url", "business_username", "business_email",
    "business_mobile", "age_level", "adaptive_equipment",
];

/// `app/updm` fields: every required one must be sent, the rest are sent
/// back as the store has them. It has no name field.
const UPDM_REQUIRED: [&str; 13] = [
    "version_code", "summary", "detail_desc", "update_desc", "privacy_source_url", "icon_url", "pic_url",
    "test_desc", "copyright_url", "business_username", "business_email", "business_mobile", "pkg_name",
];
const UPDM_OPTIONAL: [&str; 10] = [
    "landscape_pic_url", "electronic_cert_url", "icp_url", "special_url", "special_file_url", "video_url",
    "video_pic_url", "cover_url", "customer_contact", "business_qq",
];

impl Oppo {
    fn info(&self, t: &dyn Transport, package: &str) -> Result<Value> {
        let p = self.signed(t, vec![("pkg_name".into(), package.into())])?;
        let d = ok(&send(t, &Request::get(format!("{API}/resource/v1/app/info")).query_all(p))?, "app/info")?;
        if d.is_null() || d.as_object().is_some_and(|o| o.is_empty()) {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        }
        Ok(d)
    }

    fn upload_photo(&self, t: &dyn Transport, mf: &crate::metadata::MediaFile) -> Result<String> {
        let p = self.signed(t, vec![])?;
        let u = ok(&send(t, &Request::get(format!("{API}/resource/v1/upload/get-upload-url")).query_all(p))?, "get-upload-url")?;
        let (Some(url), Some(sign)) = (str_of(&u["upload_url"]), str_of(&u["sign"])) else {
            return Err(StoreError::api("no_url", "get-upload-url: no upload_url"));
        };
        let mime = if mf.format == "jpeg" { "image/jpeg" } else { "image/png" };
        let req = Request::post(url).multipart(vec![Part::text("type", "photo"), Part::text("sign", sign), Part::file("file", std::path::Path::new(&mf.path), mime)]);
        let f = ok(&send(t, &req)?, "upload photo")?;
        str_of(&f["url"]).ok_or_else(|| StoreError::api("no_file", "upload photo: no url"))
    }
}

/// The store's own value of an `app/updm` field.
fn updm_value(cur: &Value, key: &str) -> Option<String> {
    let get = |k: &str| str_of(&cur[k]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    match key {
        "copyright_url" => get(key).or_else(|| get("electronic_cert_url")),
        _ => get(key),
    }
}

#[cfg(not(test))]
const POLL: (u64, u32) = (15, 40);
#[cfg(test)]
const POLL: (u64, u32) = (0, 3);

impl Adapter for Oppo {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let d = self.info(t, package)?;
        let raw = str_of(&d["audit_status_name"]).unwrap_or_default();
        let blocked = match status_from_name(&raw) {
            Status::Live => None,
            Status::InReview | Status::Pending => in_review(),
            _ => Some(Msg::new(
                format!("OPPO 当前状态是「{raw}」，只有已上架时才能单独更新资料，请先在 OPPO 开放平台处理"),
                format!("OPPO reports \"{raw}\"; the listing can only be updated while the app is live. Check its console first"),
            )),
        };
        Ok(Current {
            listing: Some([("zh-CN".to_string(), crate::metadata::Text {
                name: str_of(&d["app_name"]),
                short_description: str_of(&d["summary"]),
                description: str_of(&d["detail_desc"]),
                release_notes: str_of(&d["update_desc"]),
            })].into()),
            version: str_of(&d["version_name"]),
            snapshot: format!("{raw} {:?}", str_of(&d["version_code"])),
            blocked,
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let mut c = vec![];
        if up.has_media() {
            c.push(PlannedCall::new("sync_media", "POST", "OPPO upload URL").param("type", "photo").param("count", usize::from(up.icon.is_some()) + up.screenshots.len()));
        }
        let mut s = PlannedCall::new("submit", "POST", format!("{API}/resource/v1/app/updm"));
        for (k, v) in [("summary", &up.changed.short_description), ("detail_desc", &up.changed.description), ("update_desc", &up.changed.release_notes)] {
            if let Some(v) = v {
                s = s.param(k, v);
            }
        }
        c.push(s.param("other fields", "sent again as the store has them"));
        Ok(c)
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let cur = self.info(t, package).map_err(at("check"))?;
        let mut new: Vec<(&str, String)> = vec![("pkg_name", package.into())];
        for (k, v) in [("summary", &up.changed.short_description), ("detail_desc", &up.changed.description), ("update_desc", &up.changed.release_notes)] {
            if let Some(v) = v {
                new.push((k, v.clone()));
            }
        }
        // Know that the form can be filled before uploading anything.
        let missing: Vec<&str> = UPDM_REQUIRED
            .into_iter()
            .filter(|k| {
                let replaced = new.iter().any(|(n, _)| n == k) || (*k == "icon_url" && up.icon.is_some()) || (*k == "pic_url" && !up.screenshots.is_empty());
                !replaced && updm_value(&cur, k).is_none()
            })
            .collect();
        if !missing.is_empty() {
            return Err(("check".into(), StoreError::api("missing_fields", format!("OPPO needs fields its app info doesn't have: {}. Fill them in on OPPO's console first", missing.join(", ")))));
        }
        if up.has_media() {
            if let Some(ic) = &up.icon {
                new.push(("icon_url", self.upload_photo(t, ic).map_err(at("sync_media"))?));
            }
            let mut pics = vec![];
            for sc in up.screenshots.iter().take(5) {
                pics.push(self.upload_photo(t, sc).map_err(at("sync_media"))?);
            }
            if !pics.is_empty() {
                new.push(("pic_url", pics.join(",")));
            }
            done.complete("sync_media")?;
        }
        let fields = UPDM_REQUIRED
            .into_iter()
            .chain(UPDM_OPTIONAL)
            .filter_map(|k| Some((k.to_string(), new.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()).or_else(|| updm_value(&cur, k))?)))
            .collect();
        let p = self.signed(t, fields).map_err(at("submit"))?;
        let d = ok(&send(t, &Request::post(format!("{API}/resource/v1/app/updm")).form(p)).map_err(at("submit"))?, "app/updm").map_err(at("submit"))?;
        if d["success"].as_bool() == Some(false) {
            return Err(("submit".into(), StoreError::api("updm_failed", format!("app/updm: {}", str_of(&d["message"]).unwrap_or_default()))));
        }
        done.complete("submit")?;
        Ok(None)
    }

    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        self.token(t)?;
        Ok(Verified::Online)
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        if input.notes.trim().is_empty() {
            return Err(StoreError::new(ErrorKind::Local, "OPPO needs release notes (update_desc)"));
        }
        let mut upd = PlannedCall::new("submit", "POST", format!("{API}/resource/v1/app/upd"))
            .param("pkg_name", &info.package)
            .param("version_code", info.version_code.unwrap_or_default())
            .param("update_desc", &input.notes)
            .param("other fields", "sent again as the store has them (name, category, description, icon, screenshots, contacts…)");
        if let Some(ic) = &input.icon {
            upd = upd.param("icon_url", format!("upload {}", ic.display()));
        }
        if !input.screenshots.is_empty() {
            upd = upd.param("pic_url", format!("upload {} screenshot(s)", input.screenshots.len().min(5)));
        }
        if let Some(td) = input.review_info.combined_text(400) {
            upd = upd.param("test_desc", td);
        }
        upd = match input.release_at {
            Some(at) => upd.param("online_type", "2 (scheduled)").param("sche_online_time", crate::release::china_time(at)),
            None => upd.param("online_type", "1 (once approved)"),
        };
        Ok(vec![
            PlannedCall::new("upload_url", "GET", format!("{API}/resource/v1/upload/get-upload-url")),
            PlannedCall::new("upload", "POST", "upload URL from the previous step").param("type", "apk").file(info),
            upd,
            PlannedCall::new("wait", "POST", format!("{API}/resource/v1/app/task-state")).param("until", "OPPO has processed the version (a few minutes)"),
        ])
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let p = self.signed(t, vec![("pkg_name".into(), info.package.clone())]).map_err(at("check"))?;
        let cur = ok(&send(t, &Request::get(format!("{API}/resource/v1/app/info")).query_all(p)).map_err(at("check"))?, "app/info").map_err(at("check"))?;

        let p = self.signed(t, vec![]).map_err(at("upload_url"))?;
        let u = ok(&send(t, &Request::get(format!("{API}/resource/v1/upload/get-upload-url")).query_all(p)).map_err(at("upload_url"))?, "get-upload-url").map_err(at("upload_url"))?;
        let (Some(url), Some(sign)) = (str_of(&u["upload_url"]), str_of(&u["sign"])) else {
            return Err(("upload_url".into(), StoreError::api("no_url", "get-upload-url: no upload_url")));
        };
        done.complete("upload_url")?;

        let req = Request::post(url).multipart(vec![
            Part::text("type", "apk"),
            Part::text("sign", sign),
            Part::file("file", std::path::Path::new(&info.path), "application/vnd.android.package-archive"),
        ]);
        let f = ok(&send(t, &req).map_err(at("upload"))?, "upload").map_err(at("upload"))?;
        let (Some(file_url), Some(md5)) = (str_of(&f["url"]), str_of(&f["md5"])) else {
            return Err(("upload".into(), StoreError::api("no_file", "upload: no url or md5")));
        };
        done.complete("upload")?;

        let version = info.version_code.unwrap_or_default().to_string();
        let mut fields: Vec<(String, String)> = vec![
            ("pkg_name".into(), info.package.clone()),
            ("version_code".into(), version.clone()),
            ("apk_url".into(), serde_json::json!([{"url": file_url, "md5": md5, "cpu_code": 0}]).to_string()),
            ("update_desc".into(), input.notes.clone()),
        ];
        match input.release_at {
            Some(ts) => {
                fields.push(("online_type".into(), "2".into()));
                fields.push(("sche_online_time".into(), crate::release::china_time(ts).replace('T', " ").trim_end_matches("+0800").to_string()));
            }
            None => fields.push(("online_type".into(), "1".into())),
        }
        // Upload updated local icon / screenshots via OPPO photo upload API when requested.
        let mut new_icon_url: Option<String> = None;
        let mut new_pic_urls: Vec<String> = vec![];
        if input.icon.is_some() || !input.screenshots.is_empty() {
            let upload_photo = |path: &std::path::Path| -> std::result::Result<String, (String, StoreError)> {
                let p = self.signed(t, vec![]).map_err(at("sync_media"))?;
                let u = ok(
                    &send(t, &Request::get(format!("{API}/resource/v1/upload/get-upload-url")).query_all(p))
                        .map_err(at("sync_media"))?,
                    "get-upload-url",
                )
                .map_err(at("sync_media"))?;
                let (Some(purl), Some(psign)) = (str_of(&u["upload_url"]), str_of(&u["sign"])) else {
                    return Err(("sync_media".into(), StoreError::api("no_url", "get-upload-url: no upload_url")));
                };
                let mime = match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
                    Some("jpg" | "jpeg") => "image/jpeg",
                    Some("webp") => "image/webp",
                    _ => "image/png",
                };
                let req = Request::post(purl).multipart(vec![
                    Part::text("type", "photo"),
                    Part::text("sign", psign),
                    Part::file("file", path, mime),
                ]);
                let f = ok(&send(t, &req).map_err(at("sync_media"))?, "upload photo").map_err(at("sync_media"))?;
                str_of(&f["url"]).ok_or_else(|| ("sync_media".into(), StoreError::api("no_file", "upload photo: no url")))
            };
            if let Some(ic) = &input.icon {
                new_icon_url = Some(upload_photo(ic)?);
            }
            for sc in input.screenshots.iter().take(5) {
                new_pic_urls.push(upload_photo(sc)?);
            }
            if new_icon_url.is_some() || !new_pic_urls.is_empty() {
                done.complete("sync_media")?;
            }
        }
        let custom_test_desc = input.review_info.combined_text(400);
        for k in RESEND {
            let mut v = if k == "icon_url" && new_icon_url.is_some() {
                new_icon_url.clone().unwrap_or_default()
            } else if k == "pic_url" && !new_pic_urls.is_empty() {
                new_pic_urls.join(",")
            } else if k == "test_desc" && custom_test_desc.is_some() {
                custom_test_desc.clone().unwrap_or_default()
            } else {
                str_of(&cur[k]).map(|s| s.trim().to_string()).unwrap_or_default()
            };
            if k == "copyright_url" && v.is_empty() {
                v = str_of(&cur["electronic_cert_url"]).unwrap_or_default();
            }
            if !v.is_empty() {
                fields.push((k.to_string(), v));
            }
        }
        let p = self.signed(t, fields).map_err(at("submit"))?;
        let d = ok(&send(t, &Request::post(format!("{API}/resource/v1/app/upd")).form(p)).map_err(at("submit"))?, "app/upd").map_err(at("submit"))?;
        if d["success"].as_bool() == Some(false) {
            let msg = str_of(&d["message"]).unwrap_or_default();
            return Err(("submit".into(), StoreError::api("upd_failed", format!("app/upd: {msg}"))));
        }
        done.complete("submit")?;

        // OPPO processes the version in the background (read-only checks).
        for i in 0..POLL.1 {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_secs(POLL.0));
            }
            let s = self
                .post_signed(
                    t,
                    "/resource/v1/app/task-state",
                    vec![("pkg_name".into(), info.package.clone()), ("version_code".into(), version.clone())],
                    "task-state",
                )
                .map_err(at("wait"))?;
            match str_of(&s["task_state"]).as_deref() {
                Some("2") => {
                    done.complete("wait")?;
                    return Ok(None);
                }
                Some("3") => {
                    let why = str_of(&s["err_msg"]).unwrap_or_default();
                    return Err(("wait".into(), StoreError::api("task_failed", format!("OPPO couldn't process the version: {why}"))));
                }
                _ => {}
            }
        }
        // Submitted, still processing: don't send it again.
        Err(("wait".into(), StoreError::api("still_processing", "OPPO is still processing the version; check its status in a few minutes, don't submit it again")))
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let p = self.signed(t, vec![("pkg_name".into(), package.into())])?;
        let req = Request::get(format!("{API}/resource/v1/app/info")).query_all(p);
        let d = ok(&send(t, &req)?, "app/info")?;
        if d.is_null() || d.as_object().is_some_and(|o| o.is_empty()) {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        }
        let mut out = crate::metadata::Listing::new();
        out.insert(
            "zh-CN".into(),
            crate::metadata::Text {
                name: str_of(&d["app_name"]),
                short_description: str_of(&d["summary"]),
                description: str_of(&d["detail_desc"]),
                release_notes: str_of(&d["update_desc"]),
            },
        );
        Ok(out)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let p = self.signed(t, vec![("pkg_name".into(), package.into())])?;
        let req = Request::get(format!("{API}/resource/v1/app/info")).query_all(p);
        // An unknown package comes back as an errno with a message, which
        // stays an API error: OPPO has no distinct "not found" code.
        let d = ok(&send(t, &req)?, "app/info")?;
        if d.is_null() || d.as_object().is_some_and(|o| o.is_empty()) {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        }
        let raw = d["audit_status_name"].as_str().unwrap_or("").to_string();
        let status = (!raw.is_empty()).then(|| status_from_name(&raw));
        let reason = if status == Some(Status::Rejected) {
            let parts: Vec<String> = [&d["refuse_reason"], &d["refuse_advice"]]
                .iter()
                .filter_map(|v| v.as_str())
                .map(unserialize_strings)
                .filter(|s| !s.is_empty())
                .collect();
            (!parts.is_empty()).then(|| parts.join("；"))
        } else {
            None
        };
        let screenshots: Vec<String> = str_of(&d["pic_url"])
            .map(|s| {
                s.split(',')
                    .map(str::trim)
                    .filter(|u| u.starts_with("http"))
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        let detail = StoreDetail {
            icon_url: str_of(&d["icon_url"]),
            screenshots,
            short_description: str_of(&d["summary"]),
            description: str_of(&d["detail_desc"]),
            release_notes: str_of(&d["update_desc"]),
            privacy_url: str_of(&d["privacy_source_url"]),
            icp_number: str_of(&d["icp_no"])
                .or_else(|| str_of(&d["icp_number"]))
                .or_else(|| str_of(&d["record_no"])),
            developer_name: str_of(&d["business_username"]),
            support_email: str_of(&d["business_email"]),
            support_phone: str_of(&d["business_mobile"]),
            age_rating: str_of(&d["age_level"]),
            ..Default::default()
        };
        Ok(RemoteState {
            app_id: str_of(&d["app_id"]),
            app_name: str_of(&d["app_name"]),
            version_name: str_of(&d["version_name"]),
            version_code: int_of(&d["version_code"]),
            status,
            raw_status: raw,
            reason,
            detail: (!detail.is_empty()).then_some(detail),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    #[test]
    fn names_map_to_status() {
        assert_eq!(status_from_name("审核不通过"), Status::Rejected);
        assert_eq!(status_from_name("已上线"), Status::Live);
        assert_eq!(status_from_name("审核中"), Status::InReview);
        assert_eq!(status_from_name("已撤销"), Status::Withdrawn);
        assert_eq!(status_from_name("已下架"), Status::Withdrawn);
    }

    #[test]
    fn php_strings() {
        assert_eq!(unserialize_strings("plain"), "plain");
        assert_eq!(
            unserialize_strings(r#"a:2:{i:0;s:6:"理由";i:1;s:3:"abc";}"#),
            "理由；abc"
        );
    }

    #[test]
    fn rejected_and_signed() {
        let vault = testutil::vault(
            "oppo",
            &[("client_id", "cid"), ("client_secret", "csecret-1")],
        );
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/token") {
                r#"{"errno":0,"data":{"access_token":"tok","expire_in":172800}}"#
            } else {
                assert_eq!(req.param("access_token"), Some("tok"));
                let sign = req.param("api_sign").unwrap();
                let rest: Vec<_> = req.query.clone();
                assert_eq!(hmac_sorted(&rest, "api_sign", "csecret-1"), sign);
                r#"{"errno":0,"data":{"app_id":"3000001","app_name":"示例","version_code":"180","version_name":"1.8.0","audit_status_name":"审核不通过","refuse_reason":"a:1:{i:0;s:6:\"截图\";}"}}"#
            })
        });
        let s = query(&vault, &t, "oppo", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::Rejected));
        assert_eq!(s.reason.as_deref(), Some("截图"));
        assert_eq!(s.version_code, Some(180));
    }

    #[test]
    fn upload_publish_and_wait() {
        let v = testutil::vault("oppo", &[("client_id", "cid"), ("client_secret", "os-secret")]);
        let info = testutil::package("o.apk", "com.example.app", 190);
        let input = testutil::input("oppo", "修复问题");
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/developer/v1/token") {
                r#"{"errno":0,"data":{"access_token":"tok"}}"#
            } else if req.url.ends_with("/app/info") {
                r#"{"errno":0,"data":{"app_name":"示例","business_email":"  a@example.com ","copyright_url":"","electronic_cert_url":"https://x/c.pdf"}}"#
            } else if req.url.ends_with("/get-upload-url") {
                r#"{"errno":0,"data":{"upload_url":"https://up.example/u","sign":"s1"}}"#
            } else if req.url == "https://up.example/u" {
                assert_eq!(req.param("sign"), Some("s1"));
                r#"{"errno":0,"data":{"url":"http://dl/x.apk","md5":"m5"}}"#
            } else if req.url.ends_with("/app/upd") {
                assert_eq!(req.param("business_email"), Some("a@example.com"));
                assert_eq!(req.param("copyright_url"), Some("https://x/c.pdf"));
                assert!(req.param("apk_url").unwrap().contains("\"md5\":\"m5\""));
                assert!(req.param("api_sign").is_some());
                r#"{"errno":0,"data":{"success":true}}"#
            } else if req.url.ends_with("/task-state") {
                r#"{"errno":0,"data":{"task_state":"2"}}"#
            } else {
                panic!("{}", req.url)
            })
        });
        let mut done = vec![];
        release(&v, &t, "oppo", &info, &input, &mut done).unwrap();
        let replay = |wire: &dyn Transport, progress: &mut Vec<String>|
            release(&v, wire, "oppo", &info, &input, progress);
        t.lose_reply_at(Some("/resource/v1/app/upd"), "submit", replay);
        t.lose_reply_at(None, "wait", replay);
        assert_eq!(done, ["upload_url", "upload", "submit", "wait"]);
        assert!(t.requests.lock().unwrap().iter().all(|r| r.url.ends_with("/token") || r.param("client_secret").is_none()));
    }

    #[test]
    fn task_state_refreshes_expired_token() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let v = testutil::vault("oppo", &[("client_id", "cid"), ("client_secret", "os-secret")]);
        let info = testutil::package("o.apk", "com.example.app", 191);
        let input = testutil::input("oppo", "修复问题");
        let token_calls = AtomicUsize::new(0);
        let t = MockTransport::new(move |req| {
            MockTransport::ok(if req.url.ends_with("/developer/v1/token") {
                let n = token_calls.fetch_add(1, Ordering::SeqCst) + 1;
                if n == 1 {
                    r#"{"errno":0,"data":{"access_token":"tok1"}}"#
                } else {
                    r#"{"errno":0,"data":{"access_token":"tok2"}}"#
                }
            } else if req.url.ends_with("/app/info") {
                r#"{"errno":0,"data":{"app_name":"示例"}}"#
            } else if req.url.ends_with("/get-upload-url") {
                r#"{"errno":0,"data":{"upload_url":"https://up.example/u","sign":"s1"}}"#
            } else if req.url == "https://up.example/u" {
                r#"{"errno":0,"data":{"url":"http://dl/x.apk","md5":"m5"}}"#
            } else if req.url.ends_with("/app/upd") {
                r#"{"errno":0,"data":{"success":true}}"#
            } else if req.url.ends_with("/task-state") {
                if req.param("access_token") == Some("tok1") {
                    r#"{"errno":10002,"message":"Access Token无效"}"#
                } else {
                    assert_eq!(req.param("access_token"), Some("tok2"));
                    r#"{"errno":0,"data":{"task_state":"2"}}"#
                }
            } else {
                panic!("{}", req.url)
            })
        });
        let mut done = vec![];
        release(&v, &t, "oppo", &info, &input, &mut done).unwrap();
        assert_eq!(done, ["upload_url", "upload", "submit", "wait"]);
    }
}
