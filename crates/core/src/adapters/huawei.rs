//! Huawei AppGallery Connect Publishing API (Android and HarmonyOS share it).
//! Docs: https://developer.huawei.com/consumer/cn/doc/AppGallery-connect-References/agcapi-getstarted-0000001111845114
//!
//! Accounts outside mainland China use the same API on a site-specific
//! domain; the token must come from the same domain as the calls.

use std::sync::Mutex;

use serde_json::{json, Value};

use super::*;
use crate::http::Request;

const API: &str = "https://connect-api.cloud.huawei.com/api";

/// API base for an overseas data site: `dre` (Germany), `dra`
/// (Singapore), `drru` (Russia).
pub fn site_api(site: &str) -> Option<String> {
    let s = site.trim().to_ascii_lowercase();
    let s = s.trim_start_matches("connect-api-");
    ["dre", "dra", "drru"]
        .contains(&s)
        .then(|| format!("https://connect-api-{s}.cloud.huawei.com/api"))
}

pub struct Huawei {
    v: Values,
    api: String,
    headers: Mutex<Option<Vec<(String, String)>>>,
    /// HarmonyOS listings are updated through the v3 calls.
    harmony: bool,
}

/// HarmonyOS sometimes returns `auditOpinion` as a JSON object string like
/// `{"zh_CN":"\n应用审核意见：\n 通过..."}`. Unwrap it and collapse extra newlines.
fn clean_opinion(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let text = if trimmed.starts_with('{') {
        serde_json::from_str::<serde_json::Value>(trimmed)
            .ok()
            .and_then(|v| {
                v.as_object().and_then(|m| {
                    m.get("zh_CN")
                        .or_else(|| m.get("en_US"))
                        .or_else(|| m.values().next())
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string())
                })
            })
            .unwrap_or_else(|| trimmed.to_string())
    } else {
        trimmed.to_string()
    };
    let clean = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if clean.is_empty() { None } else { Some(clean) }
}

/// `releaseState` from app-info.
fn release_state(n: i64) -> (&'static str, Status) {
    use Status::*;
    match n {
        0 => ("已上架", Live),
        1 => ("上架审核不通过", Rejected),
        2 => ("已下架", Withdrawn),
        3 => ("待上架", Pending),
        4 => ("审核中", InReview),
        5 => ("升级审核中", InReview),
        6 => ("申请下架", Unknown),
        7 => ("草稿", Draft),
        8 => ("升级审核不通过", Rejected),
        9 => ("下架审核不通过", Unknown),
        10 => ("应用被开发者下架", Withdrawn),
        11 => ("撤销上架", Withdrawn),
        12 => ("预审中", InReview),
        13 => ("预审不通过", Rejected),
        _ => ("", Unknown),
    }
}

/// Huawei reports business results in `ret.code`; 0 is success.
fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    let code = j["ret"]["code"].as_i64();
    if r.status == 200 && code == Some(0) {
        return Ok(j);
    }
    let msg = j["ret"]["msg"].as_str().unwrap_or("").to_string();
    let e = StoreError::api(
        code.map(|c| c.to_string())
            .unwrap_or_else(|| r.status.to_string()),
        format!("{what}: {msg}"),
    );
    Err(if r.status == 401 || r.status == 403 {
        auth_failed(e)
    } else {
        e
    })
}

impl Huawei {
    pub fn new(v: Values) -> Self {
        Huawei {
            v,
            api: API.to_string(),
            headers: Mutex::new(None),
            harmony: false,
        }
    }

    pub fn harmony(v: Values) -> Self {
        Huawei { harmony: true, ..Self::new(v) }
    }

    /// An overseas AppGallery account; `site` picks the data site.
    pub fn global(v: Values) -> Result<Self> {
        let api = site_api(v.get("site").map(String::as_str).unwrap_or(""))
            .ok_or_else(|| StoreError::new(ErrorKind::Local, "site must be dre, dra or drru"))?;
        Ok(Huawei {
            v,
            api,
            headers: Mutex::new(None),
            harmony: false,
        })
    }

    fn auth(&self, t: &dyn Transport) -> Result<Vec<(String, String)>> {
        if let Some(h) = self.headers.lock().unwrap().clone() {
            return Ok(h);
        }
        let req = Request::post(format!("{}/oauth2/v1/token", self.api)).json(json!({
            "grant_type": "client_credentials",
            "client_id": self.v["client_id"],
            "client_secret": self.v["client_secret"],
        }));
        let r = send(t, &req)?;
        let j = json_of(&r, "token").map_err(auth_failed)?;
        let Some(token) = j["access_token"].as_str() else {
            let msg = j["ret"]["msg"].as_str().unwrap_or("no access_token");
            let mut e = StoreError::new(ErrorKind::AuthFailed, format!("token: {msg}"));
            e.code = j["ret"]["code"].as_i64().map(|c| c.to_string());
            return Err(e);
        };
        let h = vec![
            ("client_id".to_string(), self.v["client_id"].clone()),
            ("Authorization".to_string(), format!("Bearer {token}")),
        ];
        *self.headers.lock().unwrap() = Some(h.clone());
        Ok(h)
    }
}

/// Seconds between package-processing checks, and how many to make.
#[cfg(not(test))]
const POLL: (u64, u32) = (20, 30);
#[cfg(test)]
const POLL: (u64, u32) = (0, 3);

impl Huawei {
    fn app_id(&self, t: &dyn Transport, h: &[(String, String)], package: &str) -> Result<String> {
        let req = Request::get(format!("{}/publish/v2/appid-list", self.api)).headers(h).query("packageName", package);
        let j = ok(&send(t, &req)?, "appid-list")?;
        str_of(&j["appids"][0]["value"]).ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, package.to_string()))
    }
}

impl Huawei {
    fn info(&self, t: &dyn Transport, h: &[(String, String)], app_id: &str) -> Result<Value> {
        let v = if self.harmony { "v3" } else { "v2" };
        let req = Request::get(format!("{}/publish/{v}/app-info", self.api)).headers(h).query("appId", app_id);
        ok(&send(t, &req)?, "app-info")
    }

    /// Uploads one image and returns its object id.
    fn upload_media(&self, t: &dyn Transport, h: &[(String, String)], app_id: &str, mf: &crate::metadata::MediaFile) -> Result<String> {
        let req = Request::get(format!("{}/publish/v2/upload-url/for-obs", self.api))
            .headers(h)
            .query("appId", app_id)
            .query("fileName", &mf.name)
            .query("contentLength", &mf.size.to_string())
            .query("sha256", &mf.sha256)
            .query("releaseType", "1");
        let j = ok(&send(t, &req)?, "upload-url")?;
        let u = &j["urlInfo"];
        let (Some(url), Some(object_id)) = (u["url"].as_str(), str_of(&u["objectId"])) else {
            return Err(StoreError::api("no_url", "upload-url: no urlInfo"));
        };
        let mut put = Request::with_method(crate::http::Method::Put, url);
        if let Some(hs) = u["headers"].as_object() {
            for (k, val) in hs {
                put = put.header(k, val.as_str().unwrap_or_default());
            }
        }
        put.body = crate::http::Body::File(mf.path.clone().into());
        let r = send(t, &put)?;
        if r.status != 200 {
            return Err(StoreError::api(r.status, format!("upload {} to OBS failed", mf.name)));
        }
        Ok(object_id)
    }

    /// A v3 write; every one names the full release.
    fn put_v3(&self, t: &dyn Transport, h: &[(String, String)], app_id: &str, path: &str, body: Value) -> Result<()> {
        let req = Request::with_method(crate::http::Method::Put, format!("{}/publish/v3/{path}", self.api))
            .headers(h)
            .query("appId", app_id)
            .query("releaseType", "1")
            .query("releasePhase", "0")
            .json(body);
        ok(&send(t, &req)?, path).map(|_| ())
    }

    /// Icon and screenshots of a HarmonyOS listing.
    fn put_media_v3(&self, t: &dyn Transport, h: &[(String, String)], app_id: &str, up: &Update) -> Result<()> {
        let j = self.info(t, h, app_id)?;
        let mut devices: Vec<i64> = j["appInfo"]["deviceTypes"].as_array().into_iter().flatten().filter_map(|d| int_of(&d["deviceType"])).collect();
        if devices.is_empty() {
            devices.push(4);
        }
        let mut body = json!({});
        if let Some(ic) = &up.icon {
            let id = self.upload_media(t, h, app_id, ic)?;
            let files: Vec<Value> = devices.iter().map(|d| json!({"deviceType": d, "objectIdList": [id]})).collect();
            body["appIconList"] = json!([{"lang": up.lang, "fileInfoList": files}]);
        }
        if let Some(first) = up.screenshots.first() {
            let mut ids = vec![];
            for sc in &up.screenshots {
                ids.push(self.upload_media(t, h, app_id, sc)?);
            }
            // 4 is a phone; 0 is portrait, 1 landscape.
            let device = if devices.contains(&4) { 4 } else { devices[0] };
            let show = i32::from(first.orientation == "landscape");
            body["screenShotList"] = json!([{"lang": up.lang, "fileInfoList": [{"deviceType": device, "objectIdList": ids, "showType": show}]}]);
        }
        self.put_v3(t, h, app_id, "app-file-info", body)
    }
}

fn languages(j: &Value) -> crate::metadata::Listing {
    j["languages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| {
            Some((
                str_of(&l["lang"])?,
                crate::metadata::Text {
                    name: str_of(&l["appName"]),
                    short_description: str_of(&l["briefInfo"]),
                    description: str_of(&l["appDesc"]),
                    release_notes: str_of(&l["newFeatures"]),
                },
            ))
        })
        .collect()
}

fn language_body(lang: &str, x: &crate::metadata::Text) -> Value {
    let mut body = json!({"lang": lang});
    for (k, v) in [("appName", &x.name), ("briefInfo", &x.short_description), ("appDesc", &x.description), ("newFeatures", &x.release_notes)] {
        if let Some(v) = v {
            body[k] = json!(v);
        }
    }
    body
}

fn harmony(info: &PackageInfo) -> bool {
    matches!(info.kind, crate::package::Kind::App)
}

impl Huawei {
    fn steps(&self, info: &PackageInfo, input: &ReleaseInput) -> Vec<PlannedCall> {
        let (v, api) = (if harmony(info) { "v3" } else { "v2" }, &self.api);
        let mut c = vec![
            PlannedCall::new("upload_url", "GET", format!("{api}/publish/v2/upload-url/for-obs")).param("fileName", &info.file_name).param("sha256", &info.sha256),
            PlannedCall::new("upload", "PUT", "OBS upload URL from the previous step").file(info),
            if harmony(info) {
                PlannedCall::new("bind", "PUT", format!("{api}/publish/v3/app-package-info")).param("releaseType", "1").param("releasePhase", "0 (full)")
            } else {
                PlannedCall::new("bind", "PUT", format!("{api}/publish/v2/app-file-info")).param("fileType", "5 (package)").param("releaseType", "1")
            },
        ];
        if !input.notes.is_empty() {
            c.push(PlannedCall::new("notes", "PUT", format!("{api}/publish/{v}/app-language-info")).param("lang", input.language()).param("newFeatures", &input.notes));
        }
        c.push(PlannedCall::new("wait", "GET", format!("{api}/publish/{v}/package/compile/status")).param("until", "the package is processed (about 2 minutes)"));
        let mut submit = PlannedCall::new("submit", "POST", format!("{api}/publish/{v}/app-submit")).param("releaseType", "1");
        submit = match input.release_at {
            Some(at) => submit.param("releaseTime", crate::release::china_time(at)),
            None => submit.param("releaseTime", "when approved"),
        };
        if let Some(remark) = input.review_info.combined_text_bounded(10, 300) {
            submit = submit.param("remark", remark);
        }
        c.push(submit);
        c
    }
}

impl Adapter for Huawei {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let h = self.auth(t)?;
        let app_id = self.app_id(t, &h, package)?;
        let j = self.info(t, &h, &app_id)?;
        let info = &j["appInfo"];
        let state = int_of(&info["releaseState"]);
        let (code, live) = (int_of(&info["versionCode"]), int_of(&info["onShelfVersionCode"]));
        let blocked = match state.map(release_state) {
            Some((_, Status::InReview | Status::Pending)) => in_review(),
            // Live, a draft, or a rejected update of a live app.
            _ if matches!(state, Some(0 | 7 | 8 | 13)) => {
                if state == Some(0) && live.is_none() && str_of(&info["onShelfVersionNumber"]).is_none() {
                    None
                } else if live.is_none() {
                    not_on_sale()
                } else if code.is_some_and(|c| Some(c) != live) {
                    other_version()
                } else {
                    None
                }
            }
            _ => not_on_sale(),
        };
        Ok(Current {
            listing: Some(languages(&j)),
            version: str_of(&info["onShelfVersionNumber"]).or_else(|| str_of(&info["versionNumber"])),
            snapshot: format!("{state:?} {code:?} {live:?} {:?}", str_of(&info["versionId"])),
            blocked,
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let v = if self.harmony { "v3" } else { "v2" };
        let mut c = vec![];
        if up.has_text() {
            c.extend(self.listing_calls(&up.listing())?);
        }
        if up.has_media() {
            c.extend(self.media_calls(&up.lang, up.icon.as_ref(), &up.screenshots)?);
        }
        for call in &mut c {
            for path in ["app-language-info", "app-file-info"] {
                call.endpoint = call.endpoint.replace(&format!("/publish/v2/{path}"), &format!("/publish/{v}/{path}"));
            }
        }
        c.push(PlannedCall::new("submit", "POST", format!("{}/publish/{v}/app-submit", self.api)).param("releaseType", "1"));
        Ok(c)
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let h = self.auth(t).map_err(at("check"))?;
        let app_id = self.app_id(t, &h, package).map_err(at("check"))?;
        if up.has_text() {
            if self.harmony {
                self.put_v3(t, &h, &app_id, "app-language-info", language_body(&up.lang, &up.full))
            } else {
                self.put_listing(t, package, &up.listing())
            }
            .map_err(at("listing"))?;
            done.complete("listing")?;
        }
        if up.has_media() {
            if self.harmony {
                self.put_media_v3(t, &h, &app_id, up)
            } else {
                self.put_media(t, package, &up.lang, up.icon.as_ref(), &up.screenshots)
            }
            .map_err(at("sync_media"))?;
            done.complete("sync_media")?;
        }
        let req = if self.harmony {
            Request::post(format!("{}/publish/v3/app-submit", self.api)).headers(&h).header("appId", &app_id).query("appId", &app_id).json(json!({"releaseType": 1, "releasePhase": 0}))
        } else {
            Request::post(format!("{}/publish/v2/app-submit", self.api)).headers(&h).query("appId", &app_id).query("releaseType", "1")
        };
        ok(&send(t, &req).map_err(at("submit"))?, "app-submit").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(Some(app_id))
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let h = self.auth(t)?;
        let app_id = self.app_id(t, &h, package)?;
        let req = Request::get(format!("{}/publish/v2/app-info", self.api)).headers(&h).query("appId", &app_id);
        let j = ok(&send(t, &req)?, "app-info")?;
        Ok(languages(&j))
    }

    fn listing_calls(&self, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        Ok(listing
            .iter()
            .map(|(lang, x)| {
                let mut c = PlannedCall::new("listing", "PUT", format!("{}/publish/v2/app-language-info", self.api)).param("lang", lang);
                for f in crate::metadata::FIELDS {
                    if let Some(v) = x.get(f) {
                        c = c.param(f, v);
                    }
                }
                c
            })
            .collect())
    }

    fn put_listing(&self, t: &dyn Transport, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
        let h = self.auth(t)?;
        let app_id = self.app_id(t, &h, package)?;
        for (lang, x) in listing {
            let req = Request::with_method(crate::http::Method::Put, format!("{}/publish/v2/app-language-info", self.api))
                .headers(&h)
                .query("appId", &app_id)
                .json(language_body(lang, x));
            ok(&send(t, &req)?, "app-language-info")?;
        }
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
                PlannedCall::new("upload_icon", "PUT", format!("{}/publish/v2/upload-url/for-obs → OBS", self.api))
                    .param("fileName", &ic.name)
                    .param("size", format!("{}×{} · {} B", ic.width, ic.height, ic.size)),
            );
            calls.push(
                PlannedCall::new("bind_icon", "PUT", format!("{}/publish/v2/app-file-info", self.api))
                    .param("lang", lang)
                    .param("fileType", "0 (应用图标)"),
            );
        }
        if !screenshots.is_empty() {
            let landscape = screenshots.first().is_some_and(|s| s.orientation == "landscape");
            for sc in screenshots {
                calls.push(
                    PlannedCall::new("upload_screenshot", "PUT", format!("{}/publish/v2/upload-url/for-obs → OBS", self.api))
                        .param("fileName", &sc.name)
                        .param("size", format!("{}×{} · {} B", sc.width, sc.height, sc.size)),
                );
            }
            calls.push(
                PlannedCall::new("bind_screenshots", "PUT", format!("{}/publish/v2/app-file-info", self.api))
                    .param("lang", lang)
                    .param("fileType", "2 (应用截图)")
                    .param("imgShowType", if landscape { "1 (横屏)" } else { "0 (竖屏)" })
                    .param("count", screenshots.len().to_string()),
            );
        }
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
        if let Some(ic) = icon {
            let oid = self.upload_media(t, &h, &app_id, ic)?;
            let req = Request::with_method(crate::http::Method::Put, format!("{}/publish/v2/app-file-info", self.api))
                .headers(&h)
                .query("appId", &app_id)
                .query("releaseType", "1")
                .json(json!({
                    "lang": lang,
                    "fileType": 0,
                    "files": [{"fileName": ic.name, "fileDestUrl": oid}],
                }));
            ok(&send(t, &req)?, "app-file-info (icon)")?;
        }
        if !screenshots.is_empty() {
            let mut files = vec![];
            for sc in screenshots {
                let oid = self.upload_media(t, &h, &app_id, sc)?;
                files.push(json!({"fileName": sc.name, "fileDestUrl": oid}));
            }
            let img_show_type = if screenshots[0].orientation == "landscape" { 1 } else { 0 };
            let req = Request::with_method(crate::http::Method::Put, format!("{}/publish/v2/app-file-info", self.api))
                .headers(&h)
                .query("appId", &app_id)
                .query("releaseType", "1")
                .json(json!({
                    "lang": lang,
                    "fileType": 2,
                    "imgShowType": img_show_type,
                    "files": files,
                }));
            ok(&send(t, &req)?, "app-file-info (screenshots)")?;
        }
        Ok(())
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let max = if harmony(info) { 1000 } else { 500 };
        if input.notes.chars().count() > max {
            return Err(StoreError::new(ErrorKind::Local, format!("release notes are longer than Huawei's {max} characters")));
        }
        if harmony(info) && input.notes.trim().is_empty() {
            return Err(StoreError::new(ErrorKind::Local, "HarmonyOS updates need release notes (newFeatures)"));
        }
        Ok(self.steps(info, input))
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let api = self.api.clone();
        let hm = harmony(info);
        let v = if hm { "v3" } else { "v2" };
        let h = self.auth(t).map_err(at("auth"))?;
        let app_id = self.app_id(t, &h, &info.package).map_err(at("app_id"))?;

        let req = Request::get(format!("{api}/publish/v2/upload-url/for-obs"))
            .headers(&h)
            .query("appId", &app_id)
            .query("fileName", &info.file_name)
            .query("contentLength", &info.size.to_string())
            .query("sha256", &info.sha256)
            .query("releaseType", "1");
        let j = ok(&send(t, &req).map_err(at("upload_url"))?, "upload-url").map_err(at("upload_url"))?;
        let u = &j["urlInfo"];
        let (Some(url), Some(object_id)) = (u["url"].as_str(), str_of(&u["objectId"])) else {
            return Err(("upload_url".into(), StoreError::api("no_url", "upload-url: no urlInfo")));
        };
        done.complete("upload_url")?;

        let mut put = Request::with_method(crate::http::Method::Put, url);
        if let Some(hs) = u["headers"].as_object() {
            for (k, val) in hs {
                put = put.header(k, val.as_str().unwrap_or_default());
            }
        }
        put.body = crate::http::Body::File(info.path.clone().into());
        let r = send(t, &put).map_err(at("upload"))?;
        if r.status != 200 {
            return Err(("upload".into(), StoreError::api(r.status, "upload to OBS failed")));
        }
        done.complete("upload")?;

        let pkg_id = if hm {
            let req = Request::with_method(crate::http::Method::Put, format!("{api}/publish/v3/app-package-info"))
                .headers(&h)
                .query("appId", &app_id)
                .query("releaseType", "1")
                .query("releasePhase", "0")
                .json(json!({"fileName": info.file_name, "objectId": object_id}));
            let j = ok(&send(t, &req).map_err(at("bind"))?, "app-package-info").map_err(at("bind"))?;
            str_of(&j["packageId"])
        } else {
            let req = Request::with_method(crate::http::Method::Put, format!("{api}/publish/v2/app-file-info"))
                .headers(&h)
                .query("appId", &app_id)
                .query("releaseType", "1")
                .json(json!({"fileType": 5, "files": [{"fileName": info.file_name, "fileDestUrl": object_id}]}));
            let j = ok(&send(t, &req).map_err(at("bind"))?, "app-file-info").map_err(at("bind"))?;
            str_of(&j["pkgVersion"][0])
        };
        done.complete("bind")?;

        if !input.notes.is_empty() {
            let mut req = Request::with_method(crate::http::Method::Put, format!("{api}/publish/{v}/app-language-info"))
                .headers(&h)
                .query("appId", &app_id)
                .query("releaseType", "1")
                .json(json!({"lang": input.language(), "newFeatures": input.notes}));
            if hm {
                req = req.query("releasePhase", "0");
            }
            ok(&send(t, &req).map_err(at("notes"))?, "app-language-info").map_err(at("notes"))?;
            done.complete("notes")?;
        }

        // Wait for Huawei to finish processing the package (read-only).
        if let Some(pkg) = &pkg_id {
            let mut ready = false;
            for i in 0..POLL.1 {
                if i > 0 {
                    std::thread::sleep(std::time::Duration::from_secs(POLL.0));
                }
                let req = Request::get(format!("{api}/publish/{v}/package/compile/status")).headers(&h).query("appId", &app_id).query("pkgIds", pkg);
                let j = ok(&send(t, &req).map_err(at("wait"))?, "compile/status").map_err(at("wait"))?;
                let st = &j["pkgStateList"][0];
                match st["successStatus"].as_i64() {
                    Some(0) => {
                        ready = true;
                        break;
                    }
                    Some(2) => {
                        let why = str_of(&st["failReason"]).unwrap_or_default();
                        return Err(("wait".into(), StoreError::api("compile_failed", format!("Huawei couldn't process the package {why}"))));
                    }
                    _ => {}
                }
            }
            if !ready {
                return Err(("wait".into(), StoreError::api("still_processing", "Huawei is still processing the package; submit it from AppGallery Connect, or preview and submit again later")));
            }
            done.complete("wait")?;
        }

        let remark = input.review_info.combined_text_bounded(10, 300);
        let req = if hm {
            let mut body = json!({"releaseType": 1, "releasePhase": 0});
            if let Some(at) = input.release_at {
                body["releaseTime"] = json!(crate::release::china_time(at));
            }
            if let Some(ref rm) = remark {
                body["remark"] = json!(rm);
            }
            Request::post(format!("{api}/publish/v3/app-submit")).headers(&h).header("appId", &app_id).query("appId", &app_id).json(body)
        } else {
            let mut r = Request::post(format!("{api}/publish/v2/app-submit")).headers(&h).query("appId", &app_id).query("releaseType", "1");
            if let Some(at) = input.release_at {
                r = r.query("releaseTime", &crate::release::china_time(at));
            }
            if let Some(ref rm) = remark {
                r = r.query("remark", rm);
            }
            r
        };
        ok(&send(t, &req).map_err(at("submit"))?, "app-submit").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(pkg_id)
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
        let h = self.auth(t)?;
        let req = Request::get(format!("{}/publish/v2/appid-list", self.api))
            .headers(&h)
            .query("packageName", package);
        let j = ok(&send(t, &req)?, "appid-list")?;
        let Some(app_id) = str_of(&j["appids"][0]["value"]) else {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        };

        let req = Request::get(format!("{}/publish/v2/app-info", self.api))
            .headers(&h)
            .query("appId", &app_id);
        let j = ok(&send(t, &req)?, "app-info")?;
        let info = &j["appInfo"];
        let (raw, status) = match int_of(&info["releaseState"]) {
            Some(n) => {
                let (text, s) = release_state(n);
                let raw = if text.is_empty() {
                    format!("releaseState={n}")
                } else {
                    text.to_string()
                };
                (raw, Some(s))
            }
            None => (String::new(), None),
        };
        let mut reason = str_of(&j["auditInfo"]["auditOpinion"]).and_then(|s| clean_opinion(&s));
        let cur_name = str_of(&info["versionNumber"]);
        let cur_code = int_of(&info["versionCode"]);
        let shelf_name = str_of(&info["onShelfVersionNumber"]);
        let shelf_code = int_of(&info["onShelfVersionCode"]);
        let (version_name, version_code) = if status == Some(Status::Live) {
            (shelf_name.clone().or(cur_name.clone()), shelf_code.or(cur_code))
        } else {
            (cur_name.clone().or(shelf_name.clone()), cur_code.or(shelf_code))
        };
        if status != Some(Status::Live) && reason.is_none() {
            let diff = (shelf_name.is_some() && shelf_name != version_name)
                || (shelf_code.is_some() && shelf_code != version_code);
            if diff {
                let shelf = match (&shelf_name, shelf_code) {
                    (Some(n), Some(c)) => format!("{n} ({c})"),
                    (Some(n), None) => n.clone(),
                    (None, Some(c)) => format!("({c})"),
                    (None, None) => String::new(),
                };
                if !shelf.is_empty() {
                    reason = Some(format!("当前线上版本 {shelf}"));
                }
            }
        }

        // Pick default language (or zh-CN / first) for app name, descriptions & media
        let default_lang = str_of(&info["defaultLang"]).unwrap_or_else(|| "zh-CN".into());
        let langs = j["languages"].as_array().cloned().unwrap_or_default();
        let lang = langs
            .iter()
            .find(|l| l["lang"].as_str() == Some(default_lang.as_str()))
            .or_else(|| langs.iter().find(|l| l["lang"].as_str() == Some("zh-CN")))
            .or_else(|| langs.first());
        let app_name = lang.and_then(|l| str_of(&l["appName"]));

        let mut screenshots: Vec<String> = vec![];
        if let Some(l) = lang {
            for key in ["introPic", "screenShots", "screenshots"] {
                if let Some(arr) = l[key].as_array() {
                    for item in arr {
                        if let Some(u) = str_of(item).or_else(|| str_of(&item["url"])).or_else(|| str_of(&item["fileDestUrl"])) {
                            if u.starts_with("http") {
                                screenshots.push(u);
                            }
                        }
                    }
                } else if let Some(s) = str_of(&l[key]) {
                    for u in s.split(',').map(str::trim).filter(|u| u.starts_with("http")) {
                        screenshots.push(u.to_string());
                    }
                }
                if !screenshots.is_empty() {
                    break;
                }
            }
            if screenshots.is_empty() {
                if let Some(dm) = l["deviceMaterials"].as_array() {
                    for dev in dm {
                        if let Some(arr) = dev["screenShots"].as_array() {
                            for u in arr.iter().filter_map(str_of).filter(|u| u.starts_with("http")) {
                                screenshots.push(u);
                            }
                        }
                    }
                }
            }
        }
        let icon_url = lang
            .and_then(|l| str_of(&l["icon"]).or_else(|| str_of(&l["appIcon"])))
            .or_else(|| str_of(&info["icon"]).or_else(|| str_of(&info["appIcon"])));
        let detail = StoreDetail {
            icon_url,
            screenshots,
            short_description: lang.and_then(|l| str_of(&l["briefInfo"])),
            description: lang.and_then(|l| str_of(&l["appDesc"])),
            release_notes: lang.and_then(|l| str_of(&l["newFeatures"])),
            privacy_url: str_of(&info["privacyPolicy"]).or_else(|| str_of(&info["privacyUrl"])),
            icp_number: str_of(&info["icpNumber"])
                .or_else(|| str_of(&info["recordNumber"]))
                .or_else(|| str_of(&info["filingNumber"])),
            icp_entity: str_of(&info["registeredEntityName"]),
            developer_name: str_of(&info["developerName"]).or_else(|| str_of(&info["devName"])),
            support_email: str_of(&info["developerEmail"]),
            support_phone: str_of(&info["developerPhone"]),
            website: str_of(&info["developerWebsite"]),
            ..Default::default()
        };
        Ok(RemoteState {
            app_id: Some(app_id),
            app_name,
            version_name,
            version_code,
            shelf_version_name: shelf_name,
            shelf_version_code: shelf_code,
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

    fn creds() -> crate::creds::MemoryVault {
        testutil::vault(
            "huawei",
            &[("client_id", "cid-1"), ("client_secret", "secret-123")],
        )
    }

    #[test]
    fn rejected_with_opinion() {
        let t = MockTransport::new(|req| {
            let body = if req.url.ends_with("/oauth2/v1/token") {
                r#"{"access_token":"tok","expires_in":172799}"#
            } else if req.url.ends_with("/appid-list") {
                assert_eq!(req.param("packageName"), Some("com.example.app"));
                r#"{"ret":{"code":0,"msg":"success"},"appids":[{"key":"com.example.app","value":"100000001"}]}"#
            } else {
                assert_eq!(req.param("appId"), Some("100000001"));
                assert!(req
                    .headers
                    .iter()
                    .any(|(k, v)| k == "Authorization" && v == "Bearer tok"));
                r#"{"ret":{"code":0,"msg":"success"},"appInfo":{"releaseState":8,"versionNumber":"1.8.0","versionCode":"180"},"auditInfo":{"auditOpinion":"隐私政策缺少权限说明"}}"#
            };
            MockTransport::ok(body)
        });
        let s = query(&creds(), &t, "huawei_harmony", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::Rejected));
        assert_eq!(s.raw_status, "升级审核不通过");
        assert_eq!(s.reason.as_deref(), Some("隐私政策缺少权限说明"));
        assert_eq!(s.version_code, Some(180));
        assert_eq!(s.app_id.as_deref(), Some("100000001"));
    }

    #[test]
    fn upgrade_in_review_prefers_new_version_over_on_shelf() {
        let t = MockTransport::new(|req| {
            let body = if req.url.ends_with("/oauth2/v1/token") {
                r#"{"access_token":"tok","expires_in":172799}"#
            } else if req.url.ends_with("/appid-list") {
                r#"{"ret":{"code":0,"msg":"success"},"appids":[{"key":"com.example.app","value":"100000001"}]}"#
            } else {
                r#"{"ret":{"code":0,"msg":"success"},"appInfo":{"releaseState":5,"versionNumber":"1.2.39","versionCode":"13525","onShelfVersionNumber":"1.2.38","onShelfVersionCode":"13524"}}"#
            };
            MockTransport::ok(body)
        });
        let s = query(&creds(), &t, "huawei_android", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::InReview));
        assert_eq!(s.version_name.as_deref(), Some("1.2.39"));
        assert_eq!(s.version_code, Some(13525));
        assert_eq!(s.reason.as_deref(), Some("当前线上版本 1.2.38 (13524)"));
    }

    #[test]
    fn bad_secret_is_auth_failed_and_redacted() {
        let t = MockTransport::new(|_| Response {
            status: 401,
            text: r#"{"ret":{"code":205524993,"msg":"client secret secret-123 invalid"}}"#.into(),
            headers: vec![],
        });
        let e = verify(&creds(), &t, "huawei").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AuthFailed);
        assert!(!e.detail.contains("secret-123"));
    }

    #[test]
    fn global_site_domain() {
        let vault = testutil::vault(
            "huawei_global",
            &[
                ("client_id", "cid-1"),
                ("client_secret", "secret-123"),
                ("site", "DRA"),
            ],
        );
        let t = MockTransport::new(|req| {
            assert!(
                req.url
                    .starts_with("https://connect-api-dra.cloud.huawei.com/api/"),
                "{}",
                req.url
            );
            MockTransport::ok(r#"{"access_token":"tok"}"#)
        });
        assert_eq!(
            verify(&vault, &t, "huawei_global").unwrap(),
            Verified::Online
        );
        assert!(site_api("cn").is_none());
    }

    #[test]
    fn unknown_package() {
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/token") {
                r#"{"access_token":"tok"}"#
            } else {
                r#"{"ret":{"code":0,"msg":"success"},"appids":[]}"#
            })
        });
        let e = query(&creds(), &t, "huawei_android", "com.nope").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AppNotFound);
    }

    #[test]
    fn each_region_and_platform_stops_after_lost_submit_reply() {
        for id in ["huawei_android","appgallery_global","huawei_harmony"] {
            let t=MockTransport::new(|r|{
                if r.url.ends_with("/token"){return MockTransport::ok(r#"{"access_token":"demo","expires_in":7200}"#)}
                if r.url.ends_with("/appid-list"){return MockTransport::ok(r#"{"ret":{"code":0},"appids":[{"key":"org.example.app","value":"100"}]}"#)}
                if r.url.ends_with("/for-obs"){return MockTransport::ok(r#"{"ret":{"code":0},"urlInfo":{"url":"https://upload.example.invalid/file","objectId":"obj"}}"#)}
                if r.url.ends_with("/app-language-info"){
                    let crate::http::Body::Json(body)=&r.body else{panic!("expected listing data")};
                    assert_eq!(body["lang"],"fr-FR");
                }
                MockTransport::ok(r#"{"ret":{"code":0},"pkgStateList":[{"successStatus":0}]}"#)
            });
            let v=testutil::vault("huawei",&[("client_id","demo"),("client_secret","test"),("site","dre")]);
            let mut info=testutil::package("example.apk","org.example.app",22);
            if id=="huawei_harmony" {info.kind=crate::package::Kind::App;}
            let input=ReleaseInput{notes_locale:"fr-FR".into(),..testutil::input(id,"Bonjour")};
            let adapter=if id=="appgallery_global" { Huawei::global(v.load("huawei").unwrap().unwrap()).unwrap() }
                else {Huawei::new(v.load("huawei").unwrap().unwrap())};
            adapter.release(&t,&info,&input,&mut vec![]).unwrap();
            assert!(t.requests.lock().unwrap().last().unwrap().url.ends_with("/app-submit"));
            t.lose_final_reply(|wire,progress|adapter.release(wire,&info,&input,progress));
        }
    }

}
