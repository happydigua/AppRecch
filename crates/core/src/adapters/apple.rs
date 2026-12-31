//! App Store Connect API (App Store and Mac App Store share it).
//! Docs: https://developer.apple.com/documentation/appstoreconnectapi
//!
//! Auth is a team API key: issuer ID, key ID and the `.p8` file, signed
//! into a 20-minute ES256 token. Apple's API has no call that returns
//! rejection reasons; only the state is available.

pub mod availability;
pub mod manual;

use md5::Digest;
use serde_json::{json, Value};

use super::jwt::{es256, read_key_file};
use super::sign::unix_secs;
use super::*;
use crate::http::Request;

const API: &str = "https://api.appstoreconnect.apple.com/v1";

pub struct Apple {
    v: Values,
    /// `IOS` or `MAC_OS`.
    platform: &'static str,
}

/// `appVersionState`, or the older `appStoreState`, to the unified status.
pub fn map_state(s: &str) -> Status {
    use Status::*;
    match s {
        "READY_FOR_DISTRIBUTION" | "READY_FOR_SALE" | "PREORDER_READY_FOR_SALE" => Live,
        "ACCEPTED"
        | "PENDING_APPLE_RELEASE"
        | "PENDING_DEVELOPER_RELEASE"
        | "PROCESSING_FOR_DISTRIBUTION"
        | "PROCESSING_FOR_APP_STORE"
        | "PENDING_CONTRACT" => Pending,
        "WAITING_FOR_REVIEW" | "IN_REVIEW" | "READY_FOR_REVIEW" => InReview,
        "REJECTED" | "METADATA_REJECTED" | "INVALID_BINARY" => Rejected,
        "PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED" | "WAITING_FOR_EXPORT_COMPLIANCE" => Draft,
        "REMOVED_FROM_SALE" | "DEVELOPER_REMOVED_FROM_SALE" => Withdrawn,
        _ => Unknown,
    }
}

/// Apple's error body: `{"errors":[{status, code, title, detail, meta?: {associatedErrors?: {...}}}]}`.
fn ok(r: &Response, what: &str) -> Result<Value> {
    if (200..300).contains(&r.status) && r.text.trim().is_empty() {
        return Ok(Value::Null);
    }
    let j = json_of(r, what)?;
    if (200..300).contains(&r.status) {
        return Ok(j);
    }
    let e0 = &j["errors"][0];
    let code = str_of(&e0["code"]).unwrap_or_else(|| r.status.to_string());
    let mut detail = str_of(&e0["detail"])
        .or_else(|| str_of(&e0["title"]))
        .unwrap_or_default();
    if let Some(assoc_map) = e0["meta"]["associatedErrors"].as_object() {
        let mut reasons: Vec<String> = Vec::new();
        for errs in assoc_map.values() {
            if let Some(arr) = errs.as_array() {
                for ae in arr {
                    if let Some(msg) = str_of(&ae["detail"]).or_else(|| str_of(&ae["title"])) {
                        if !reasons.contains(&msg) {
                            reasons.push(msg);
                        }
                    }
                }
            }
        }
        if !reasons.is_empty() {
            if detail.is_empty() {
                detail = reasons.join("; ");
            } else {
                detail = format!("{detail} ({})", reasons.join("; "));
            }
        }
    }
    let e = StoreError::api(code, format!("{what}: {detail}"));
    Err(if r.status == 401 || r.status == 403 {
        auth_failed(e)
    } else {
        e
    })
}

fn expand_asset_url(asset: &Value, default_w: u64, default_h: u64, fmt: &str) -> Option<String> {
    let tpl = asset["templateUrl"].as_str()?;
    let w = asset["width"].as_u64().filter(|&x| x > 0).unwrap_or(default_w);
    let h = asset["height"].as_u64().filter(|&x| x > 0).unwrap_or(default_h);
    Some(
        tpl.replace("{w}", &w.to_string())
            .replace("{h}", &h.to_string())
            .replace("{f}", fmt),
    )
}

impl Apple {
    pub fn new(v: Values, platform: &'static str) -> Self {
        Apple { v, platform }
    }

    fn token(&self) -> Result<String> {
        let pem = read_key_file(&self.v["key_file"], "API key file")?;
        let now = unix_secs();
        es256(
            json!({"kid": self.v["key_id"]}),
            &json!({
                "iss": self.v["issuer_id"],
                "iat": now,
                "exp": now + 15 * 60,
                "aud": "appstoreconnect-v1",
            }),
            &pem,
        )
    }

    fn get(&self, t: &dyn Transport, req: Request, what: &str) -> Result<Value> {
        let tok = self.token()?;
        let req = req.header("Authorization", &format!("Bearer {tok}"));
        ok(&send(t, &req)?, what)
    }

    fn send_json(&self, t: &dyn Transport, method: crate::http::Method, url: String, body: Value, what: &str) -> Result<Value> {
        let tok = self.token()?;
        let req = Request::with_method(method, url)
            .header("Authorization", &format!("Bearer {tok}"))
            .json(body);
        ok(&send(t, &req)?, what)
    }

    fn find_app(&self, t: &dyn Transport, package: &str) -> Result<(String, Option<String>)> {
        let req = Request::get(format!("{API}/apps"))
            .query("filter[bundleId]", package)
            .query("fields[apps]", "bundleId,name");
        let j = self.get(t, req, "apps")?;
        let app = j["data"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["attributes"]["bundleId"].as_str() == Some(package)))
            .ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, package))?;
        Ok((str_of(&app["id"]).unwrap_or_default(), str_of(&app["attributes"]["name"])))
    }

    fn find_valid_build(&self, t: &dyn Transport, app_id: &str, info: &PackageInfo) -> Result<Option<String>> {
        let version = info
            .build_version
            .clone()
            .or_else(|| info.version_code.map(|x| x.to_string()))
            .filter(|x| !x.is_empty())
            .ok_or_else(|| StoreError::new(ErrorKind::Local, "Missing build identifier"))?;
        let short = info
            .version_name
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| StoreError::new(ErrorKind::Local, "Missing marketing version"))?;
        let req = Request::get(format!("{API}/builds"))
            .query("filter[app]", app_id)
            .query("filter[processingState]", "VALID")
            .query("filter[version]", &version)
            .query("include", "preReleaseVersion")
            .query("fields[preReleaseVersions]", "version,platform")
            .query("limit", "200");
        let response = self.get(t, req, "builds")?;
        let mut matches = vec![];
        for b in response["data"]
            .as_array()
            .ok_or_else(|| StoreError::api("builds", "Invalid build list"))?
        {
            if b["attributes"]["version"].as_str() != Some(&version) || b["attributes"]["processingState"] != "VALID" {
                continue;
            }
            let id = b["relationships"]["preReleaseVersion"]["data"]["id"]
                .as_str()
                .ok_or_else(|| StoreError::api("builds", "Cannot confirm build platform"))?;
            let pre = response["included"]
                .as_array()
                .and_then(|a| a.iter().find(|p| p["type"] == "preReleaseVersions" && p["id"] == id))
                .ok_or_else(|| StoreError::api("builds", "Cannot confirm build version"))?;
            if pre["attributes"]["platform"] == self.platform && pre["attributes"]["version"] == short {
                matches.push(str_of(&b["id"]).ok_or_else(|| StoreError::api("builds", "Missing build id"))?);
            }
        }
        if matches.len() > 1 || response["links"]["next"].is_string() {
            return Err(StoreError::api("builds", "Ambiguous build selection"));
        }
        Ok(matches.pop())
    }

    /// Uploads an `.ipa` or `.pkg` directly via Apple's WWDC25 Build Uploads REST API
    /// (`POST /v1/buildUploads` -> `POST /v1/buildUploadFiles` -> chunked PUTs ->
    /// `PATCH /v1/buildUploadFiles/{id}` -> poll `GET /v1/buildUploads/{id}`).
    /// Works on macOS, Windows and Linux with zero Transporter / Xcode dependency.
    fn upload_build(
        &self,
        t: &dyn Transport,
        app_id: &str,
        info: &PackageInfo,
    ) -> Result<Option<String>> {
        use std::io::{Read, Seek, SeekFrom};
        let path = std::path::Path::new(&info.path);
        let mut file = std::fs::File::open(path).map_err(|e| {
            StoreError::new(ErrorKind::Local, format!("无法打开安装包 {}: {e}", path.display()))
        })?;
        let file_size = file
            .metadata()
            .map_err(|e| StoreError::new(ErrorKind::Local, e.to_string()))?
            .len();
        if file_size == 0 {
            return Err(StoreError::new(ErrorKind::Local, "安装包文件为空，无法上传"));
        }
        let file_name = if !info.file_name.is_empty() {
            info.file_name.clone()
        } else {
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| if self.platform == "MAC_OS" { "app.pkg".into() } else { "app.ipa".into() })
        };
        let uti = if file_name.to_ascii_lowercase().ends_with(".pkg") {
            "com.apple.pkg"
        } else {
            "com.apple.ipa"
        };
        let short_ver = info.version_name.as_deref().filter(|s| !s.is_empty()).unwrap_or("1.0.0");
        let bundle_ver = info
            .build_version
            .clone()
            .or_else(|| info.version_code.map(|v| v.to_string()))
            .ok_or_else(|| StoreError::new(ErrorKind::Local, "Missing build identifier"))?;

        // 1. Reserve buildUpload
        let bu = self.send_json(
            t,
            crate::http::Method::Post,
            format!("{API}/buildUploads"),
            json!({
                "data": {
                    "type": "buildUploads",
                    "attributes": {
                        "cfBundleShortVersionString": short_ver,
                        "cfBundleVersion": bundle_ver,
                        "platform": self.platform,
                    },
                    "relationships": {
                        "app": { "data": { "type": "apps", "id": app_id } }
                    }
                }
            }),
            "create buildUpload",
        )?;
        let upload_id = str_of(&bu["data"]["id"])
            .ok_or_else(|| StoreError::api("no_build_upload_id", "create buildUpload: missing id"))?;

        // 2. Reserve buildUploadFile & get chunked uploadOperations
        let bf = self.send_json(
            t,
            crate::http::Method::Post,
            format!("{API}/buildUploadFiles"),
            json!({
                "data": {
                    "type": "buildUploadFiles",
                    "attributes": {
                        "assetType": "ASSET",
                        "fileName": file_name,
                        "fileSize": file_size,
                        "uti": uti,
                    },
                    "relationships": {
                        "buildUpload": { "data": { "type": "buildUploads", "id": upload_id } }
                    }
                }
            }),
            "create buildUploadFile",
        )?;
        let file_id = str_of(&bf["data"]["id"]).ok_or_else(|| {
            StoreError::api("no_build_upload_file_id", "create buildUploadFile: missing id")
        })?;
        let ops = bf["data"]["attributes"]["uploadOperations"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| {
                StoreError::api("no_upload_ops", "create buildUploadFile: missing uploadOperations")
            })?;

        // 3. Stream each byte range to its presigned upload URL (no Bearer token)
        for (idx, op) in ops.iter().enumerate() {
            let url = op["url"].as_str().unwrap_or_default();
            let offset = op["offset"].as_u64().unwrap_or(0);
            let length = op["length"].as_u64().unwrap_or(file_size.saturating_sub(offset));
            let method = match op["method"].as_str().unwrap_or("PUT").to_ascii_uppercase().as_str() {
                "POST" => crate::http::Method::Post,
                "PATCH" => crate::http::Method::Patch,
                _ => crate::http::Method::Put,
            };
            file.seek(SeekFrom::Start(offset))
                .map_err(|e| StoreError::new(ErrorKind::Local, e.to_string()))?;
            let mut chunk = Vec::with_capacity(length as usize);
            (&file)
                .take(length)
                .read_to_end(&mut chunk)
                .map_err(|e| StoreError::new(ErrorKind::Local, e.to_string()))?;
            let mut req = Request::with_method(method, url);
            for h in op["requestHeaders"].as_array().into_iter().flatten() {
                if let (Some(k), Some(v)) = (h["name"].as_str(), h["value"].as_str()) {
                    req = req.header(k, v);
                }
            }
            req.body = crate::http::Body::Bytes(chunk);
            let r = send(t, &req)?;
            if !(200..300).contains(&r.status) {
                return Err(StoreError::api(
                    r.status,
                    format!("upload {file_name} part {} failed", idx + 1),
                ));
            }
        }

        // 4. Compute streaming MD5 checksum and commit the upload
        file.seek(SeekFrom::Start(0))
            .map_err(|e| StoreError::new(ErrorKind::Local, e.to_string()))?;
        let mut hasher = md5::Md5::new();
        std::io::copy(&mut file, &mut hasher)
            .map_err(|e| StoreError::new(ErrorKind::Local, e.to_string()))?;
        let md5_hex = hex::encode(hasher.finalize());

        self.send_json(
            t,
            crate::http::Method::Patch,
            format!("{API}/buildUploadFiles/{file_id}"),
            json!({
                "data": {
                    "type": "buildUploadFiles",
                    "id": file_id,
                    "attributes": {
                        "uploaded": true,
                        "sourceFileChecksums": {
                            "file": {
                                "hash": md5_hex,
                                "algorithm": "MD5"
                            }
                        }
                    }
                }
            }),
            "commit buildUploadFile",
        )?;

        // 5. Poll buildUpload status until COMPLETE (or FAILED), then check for VALID build
        let max_polls: usize = if cfg!(test) { 3 } else { 48 };
        for attempt in 0..max_polls {
            let uj = self.get(
                t,
                Request::get(format!("{API}/buildUploads/{upload_id}")),
                "poll buildUpload",
            )?;
            let st = uj["data"]["attributes"]["state"]["state"]
                .as_str()
                .unwrap_or("");
            if st == "FAILED" {
                let detail = uj["data"]["attributes"]["state"]["errors"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|e| str_of(&e["description"]).or_else(|| str_of(&e["code"])))
                    .unwrap_or_else(|| "Apple 构建校验失败".into());
                return Err(StoreError::api("BUILD_UPLOAD_FAILED", detail));
            }
            if st == "COMPLETE" {
                if let Some(bid) = self.find_valid_build(t, app_id, info)? {
                    return Ok(Some(bid));
                }
            }
            #[cfg(not(test))]
            if attempt + 1 < max_polls {
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
            #[cfg(test)]
            let _ = attempt;
        }
        Ok(None)
    }
}

fn apple_locale(lang: &str) -> &str {
    match lang {
        "zh-CN" | "zh_CN" => "zh-Hans",
        "zh-TW" | "zh_TW" => "zh-Hant",
        "it-IT" => "it",
        "ja-JP" => "ja",
        "ko-KR" => "ko",
        "ru-RU" => "ru",
        "tr-TR" => "tr",
        "id-ID" => "id",
        "vi-VN" => "vi",
        "pl-PL" => "pl",
        "cs-CZ" => "cs",
        other => other,
    }
}

fn canonical_locale(loc: &str) -> String {
    match loc {
        "zh-Hans" | "zh-Hans-CN" => "zh-CN".into(),
        "zh-Hant" | "zh-Hant-TW" => "zh-TW".into(),
        "it" => "it-IT".into(),
        "ja" => "ja-JP".into(),
        "ko" => "ko-KR".into(),
        "ru" => "ru-RU".into(),
        "tr" => "tr-TR".into(),
        "id" => "id-ID".into(),
        "vi" => "vi-VN".into(),
        "pl" => "pl-PL".into(),
        "cs" => "cs-CZ".into(),
        other => other.into(),
    }
}

// Never use the first language as a substitute when changing store data.
fn localization_id<'a>(locs: &'a [Value], lang: &str) -> Result<&'a str> {
    let want = canonical_locale(apple_locale(lang));
    let mut ids = locs.iter().filter(|l| l["attributes"]["locale"].as_str()
        .is_some_and(|raw| canonical_locale(raw) == want));
    let id = ids.next().and_then(|l| l["id"].as_str()).filter(|id| !id.is_empty());
    id.filter(|_| ids.next().is_none()).ok_or_else(||
        StoreError::new(ErrorKind::Local, format!("App Store: missing or ambiguous localization {want}")))
}

impl Adapter for Apple {
    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        let req = Request::get(format!("{API}/apps"))
            .query("limit", "1")
            .query("fields[apps]", "bundleId");
        self.get(t, req, "apps").map_err(|e| match e.kind {
            ErrorKind::Local => e,
            _ if e
                .code
                .as_deref()
                .is_some_and(|c| c.starts_with("NOT_AUTHORIZED")) =>
            {
                auth_failed(e)
            }
            _ => e,
        })?;
        Ok(Verified::Online)
    }

    fn list_apps(&self, t: &dyn Transport) -> Result<Vec<super::ListedApp>> {
        let mut out = vec![];
        let mut req = Request::get(format!("{API}/apps"))
            .query("fields[apps]", "bundleId,name")
            .query("limit", "200");
        // Follow links.next, with a hard stop.
        for _ in 0..20 {
            let j = self.get(t, req, "apps")?;
            for a in j["data"].as_array().into_iter().flatten() {
                out.push(super::ListedApp {
                    store: String::new(),
                    package: str_of(&a["attributes"]["bundleId"]).unwrap_or_default(),
                    name: str_of(&a["attributes"]["name"]),
                    app_id: str_of(&a["id"]),
                });
            }
            match j["links"]["next"].as_str() {
                Some(next) if next.starts_with(API) => req = Request::get(next.to_string()),
                _ => break,
            }
        }
        Ok(out)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let req = Request::get(format!("{API}/apps"))
            .query("filter[bundleId]", package)
            .query("fields[apps]", "bundleId,name");
        let j = self.get(t, req, "apps")?;
        // The filter is not documented as exact; compare ourselves.
        let app = j["data"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|x| x["attributes"]["bundleId"].as_str() == Some(package))
            })
            .ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, package))?;
        let app_id = str_of(&app["id"]).unwrap_or_default();
        let app_name = str_of(&app["attributes"]["name"]);

        let req = Request::get(format!("{API}/apps/{app_id}/appStoreVersions"))
            .query("filter[platform]", self.platform)
            .query("include", "build")
            .query("fields[builds]", "version,iconAssetToken")
            .query("limit", "20");
        let j = self.get(t, req, "appStoreVersions")?;
        let versions = j["data"].as_array().cloned().unwrap_or_default();
        // No sort parameter on this endpoint: newest by createdDate.
        let Some(v) = versions
            .iter()
            .max_by_key(|v| v["attributes"]["createdDate"].as_str().unwrap_or(""))
        else {
            return Ok(RemoteState {
                app_id: Some(app_id),
                app_name,
                raw_status: "no versions".into(),
                ..Default::default()
            });
        };
        let a = &v["attributes"];
        let raw = str_of(&a["appVersionState"])
            .or_else(|| str_of(&a["appStoreState"]))
            .unwrap_or_default();
        let build_id = v["relationships"]["build"]["data"]["id"].as_str();
        let build_inc = build_id.and_then(|id| {
            j["included"]
                .as_array()?
                .iter()
                .find(|inc| inc["type"] == "builds" && inc["id"].as_str() == Some(id))
        });
        let version_code = build_inc.and_then(|inc| int_of(&inc["attributes"]["version"]));
        let icon_url = build_inc
            .and_then(|inc| expand_asset_url(&inc["attributes"]["iconAssetToken"], 512, 512, "png"));

        // Best-effort fetch of version localization + screenshots for visual comparison.
        let mut detail = StoreDetail {
            icon_url,
            ..Default::default()
        };
        if let Some(vid) = v["id"].as_str() {
            let loc_req = Request::get(format!("{API}/appStoreVersions/{vid}/appStoreVersionLocalizations"))
                .query("limit", "10");
            if let Ok(lj) = self.get(t, loc_req, "appStoreVersionLocalizations") {
                if let Some(locs) = lj["data"].as_array() {
                    let chosen = ["zh-Hans", "zh-Hans-CN", "en-US"]
                        .iter()
                        .find_map(|want| locs.iter().find(|l| l["attributes"]["locale"].as_str() == Some(*want)))
                        .or_else(|| locs.first());
                    if let Some(loc) = chosen {
                        let la = &loc["attributes"];
                        detail.description = str_of(&la["description"]);
                        detail.release_notes = str_of(&la["whatsNew"]);
                        detail.short_description = str_of(&la["promotionalText"]);
                        detail.website = str_of(&la["supportUrl"]);
                        if let Some(loc_id) = loc["id"].as_str() {
                            let set_req = Request::get(format!(
                                "{API}/appStoreVersionLocalizations/{loc_id}/appScreenshotSets"
                            ))
                            .query("include", "appScreenshots")
                            .query("limit", "20");
                            if let Ok(sj) = self.get(t, set_req, "appScreenshotSets") {
                                let shot_map: std::collections::HashMap<&str, String> = sj["included"]
                                    .as_array()
                                    .into_iter()
                                    .flatten()
                                    .filter(|inc| inc["type"] == "appScreenshots")
                                    .filter_map(|inc| {
                                        let id = inc["id"].as_str()?;
                                        let url = expand_asset_url(
                                            &inc["attributes"]["imageAsset"],
                                            600,
                                            1300,
                                            "jpg",
                                        )?;
                                        Some((id, url))
                                    })
                                    .collect();
                                let preferred: &[&str] = if self.platform == "MAC_OS" {
                                    &["APP_DESKTOP"]
                                } else {
                                    &[
                                        "APP_IPHONE_67",
                                        "APP_IPHONE_65",
                                        "APP_IPHONE_61",
                                        "APP_IPHONE_58",
                                        "APP_IPHONE_55",
                                    ]
                                };
                                let sets = sj["data"].as_array().cloned().unwrap_or_default();
                                let extract_set = |set: &Value| -> Vec<String> {
                                    set["relationships"]["appScreenshots"]["data"]
                                        .as_array()
                                        .into_iter()
                                        .flatten()
                                        .filter_map(|ref_item| {
                                            ref_item["id"].as_str().and_then(|id| shot_map.get(id).cloned())
                                        })
                                        .collect()
                                };
                                let picked = preferred
                                    .iter()
                                    .find_map(|dt| {
                                        sets.iter()
                                            .find(|s| s["attributes"]["screenshotDisplayType"].as_str() == Some(*dt))
                                            .map(extract_set)
                                            .filter(|v| !v.is_empty())
                                    })
                                    .or_else(|| {
                                        sets.iter().map(extract_set).find(|v| !v.is_empty())
                                    });
                                if let Some(urls) = picked {
                                    detail.screenshots = urls;
                                }
                            }
                        }
                    }
                }
            }
        }
        let has_detail = detail.icon_url.is_some()
            || !detail.screenshots.is_empty()
            || detail.description.is_some()
            || detail.release_notes.is_some();

        // Best-effort check for newer uploaded builds not yet attached to this App Store version.
        let mut build_note: Option<String> = None;
        let breq = Request::get(format!("{API}/builds"))
            .query("filter[app]", &app_id)
            .query("sort", "-uploadedDate")
            .query("limit", "1")
            .query("include", "preReleaseVersion")
            .query("fields[builds]", "version,processingState")
            .query("fields[preReleaseVersions]", "version");
        if let Ok(bj) = self.get(t, breq, "latest build") {
            if let Some(b0) = bj["data"].as_array().and_then(|arr| arr.first()) {
                let b_code = int_of(&b0["attributes"]["version"]);
                let b_state = b0["attributes"]["processingState"].as_str().unwrap_or("");
                let pre_id = b0["relationships"]["preReleaseVersion"]["data"]["id"].as_str();
                let b_ver = pre_id.and_then(|pid| {
                    bj["included"]
                        .as_array()?
                        .iter()
                        .find(|inc| inc["type"] == "preReleaseVersions" && inc["id"].as_str() == Some(pid))
                        .and_then(|inc| str_of(&inc["attributes"]["version"]))
                });
                let is_newer = match (b_code, version_code) {
                    (Some(nb), Some(ob)) => nb > ob,
                    (Some(_), None) => true,
                    _ => false,
                };
                if is_newer {
                    let label = match (&b_ver, b_code) {
                        (Some(vn), Some(vc)) => format!("{vn} ({vc})"),
                        (None, Some(vc)) => format!("Build {vc}"),
                        _ => String::new(),
                    };
                    if !label.is_empty() {
                        build_note = Some(match b_state {
                            "VALID" => format!("已上传构建 {label}（处理完成，待绑定提审）"),
                            "PROCESSING" => format!("已上传构建 {label}（Apple 云端处理中）"),
                            "INVALID" | "FAILED" => format!("构建 {label} 校验未通过（{b_state}）"),
                            _ => format!("已上传构建 {label}"),
                        });
                    }
                }
            }
        }

        Ok(RemoteState {
            app_id: Some(app_id),
            app_name,
            version_name: str_of(&a["versionString"]),
            version_code,
            build_number: build_inc.and_then(|inc| str_of(&inc["attributes"]["version"])),
            status: (!raw.is_empty()).then(|| map_state(&raw)),
            raw_status: raw,
            reason: build_note,
            detail: has_detail.then_some(detail),
            ..Default::default()
        })
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let (app_id, app_name) = self.find_app(t, package)?;
        let req = Request::get(format!("{API}/apps/{app_id}/appStoreVersions"))
            .query("filter[platform]", self.platform)
            .query("limit", "20");
        let j = self.get(t, req, "appStoreVersions")?;
        let versions = j["data"].as_array().cloned().unwrap_or_default();
        let Some(v) = versions
            .iter()
            .max_by_key(|v| v["attributes"]["createdDate"].as_str().unwrap_or(""))
        else {
            return Ok(crate::metadata::Listing::new());
        };
        let vid = v["id"].as_str().unwrap_or_default();
        let lj = self.get(
            t,
            Request::get(format!("{API}/appStoreVersions/{vid}/appStoreVersionLocalizations")).query("limit", "50"),
            "appStoreVersionLocalizations",
        )?;
        let mut out = crate::metadata::Listing::new();
        for loc in lj["data"].as_array().into_iter().flatten() {
            let la = &loc["attributes"];
            let Some(raw_loc) = la["locale"].as_str() else { continue };
            let lang = canonical_locale(raw_loc);
            out.insert(
                lang,
                crate::metadata::Text {
                    name: app_name.clone(),
                    short_description: str_of(&la["promotionalText"]),
                    description: str_of(&la["description"]),
                    release_notes: str_of(&la["whatsNew"]),
                },
            );
        }
        Ok(out)
    }

    fn listing_calls(&self, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        let mut out = vec![];
        for (lang, text) in listing {
            let mut c = PlannedCall::new(
                "listing",
                "PATCH",
                format!("{API}/appStoreVersionLocalizations/{{id}} ({})", apple_locale(lang)),
            );
            if let Some(v) = &text.short_description {
                c = c.param("promotionalText", v);
            }
            if let Some(v) = &text.description {
                c = c.param("description", v);
            }
            if let Some(v) = &text.release_notes {
                c = c.param("whatsNew", v);
            }
            out.push(c);
        }
        Ok(out)
    }

    fn put_listing(&self, t: &dyn Transport, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
        let (app_id, _) = self.find_app(t, package)?;
        let j = self.get(
            t,
            Request::get(format!("{API}/apps/{app_id}/appStoreVersions"))
                .query("filter[platform]", self.platform)
                .query("limit", "20"),
            "appStoreVersions",
        )?;
        let versions = j["data"].as_array().cloned().unwrap_or_default();
        let v = versions
            .iter()
            .find(|v| matches!(v["attributes"]["appVersionState"].as_str(), Some("PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED" | "METADATA_REJECTED")))
            .ok_or_else(|| StoreError::new(ErrorKind::Local, "App Store 上没有可编辑的版本"))?;
        let vid = v["id"].as_str().unwrap_or_default();
        let lj = self.get(
            t,
            Request::get(format!("{API}/appStoreVersions/{vid}/appStoreVersionLocalizations")).query("limit", "50"),
            "appStoreVersionLocalizations",
        )?;
        let locs = lj["data"].as_array().cloned().unwrap_or_default();
        // Validate the entire set before issuing the first PATCH.
        let targets = listing.iter().map(|(lang, text)| {
            localization_id(&locs, lang).map(|id| (id, text))
        }).collect::<Result<Vec<_>>>()?;
        for (loc_id, text) in targets {
            let mut attrs = serde_json::Map::new();
            if let Some(v) = &text.short_description {
                attrs.insert("promotionalText".into(), json!(v));
            }
            if let Some(v) = &text.description {
                attrs.insert("description".into(), json!(v));
            }
            if let Some(v) = &text.release_notes {
                attrs.insert("whatsNew".into(), json!(v));
            }
            if attrs.is_empty() {
                continue;
            }
            let body = json!({
                "data": {
                    "type": "appStoreVersionLocalizations",
                    "id": loc_id,
                    "attributes": Value::Object(attrs),
                }
            });
            self.send_json(
                t,
                crate::http::Method::Patch,
                format!("{API}/appStoreVersionLocalizations/{loc_id}"),
                body,
                "patch localization",
            )?;
        }
        Ok(())
    }

    fn media_calls(
        &self,
        lang: &str,
        _icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<Vec<PlannedCall>> {
        let mut out = vec![];
        let loc = apple_locale(lang);
        let display_type = if self.platform == "MAC_OS" { "APP_DESKTOP" } else { "APP_IPHONE_67" };
        for sc in screenshots {
            out.push(
                PlannedCall::new("sync_media", "POST", format!("{API}/appScreenshots"))
                    .param("locale", loc)
                    .param("displayType", display_type)
                    .param("file", format!("{} ({}×{})", sc.name, sc.width, sc.height)),
            );
        }
        Ok(out)
    }

    fn put_media(
        &self,
        t: &dyn Transport,
        package: &str,
        lang: &str,
        _icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        if screenshots.is_empty() {
            return Err(StoreError::new(
                ErrorKind::Local,
                "App Store 图标随 .ipa 包提审，请勾选同步截图以更新商店主图",
            ));
        }
        let (app_id, _) = self.find_app(t, package)?;
        let j = self.get(
            t,
            Request::get(format!("{API}/apps/{app_id}/appStoreVersions"))
                .query("filter[platform]", self.platform)
                .query("limit", "20"),
            "appStoreVersions",
        )?;
        let versions = j["data"].as_array().cloned().unwrap_or_default();
        let v = versions
            .iter()
            .find(|v| matches!(v["attributes"]["appVersionState"].as_str(), Some("PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED" | "METADATA_REJECTED")))
            .ok_or_else(|| StoreError::new(ErrorKind::Local, "App Store 需要存在「准备提交（PREPARE_FOR_SUBMISSION）」状态的草稿版本才能上传截图"))?;
        let vid = v["id"].as_str().unwrap_or_default();
        let lj = self.get(
            t,
            Request::get(format!("{API}/appStoreVersions/{vid}/appStoreVersionLocalizations")).query("limit", "50"),
            "appStoreVersionLocalizations",
        )?;
        let locs = lj["data"].as_array().cloned().unwrap_or_default();
        let loc_id = localization_id(&locs, lang)?;

        let display_type = if self.platform == "MAC_OS" { "APP_DESKTOP" } else { "APP_IPHONE_67" };
        let sj = self.get(
            t,
            Request::get(format!("{API}/appStoreVersionLocalizations/{loc_id}/appScreenshotSets")).query("limit", "20"),
            "appScreenshotSets",
        )?;
        let set_id = if let Some(existing) = sj["data"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|s| s["attributes"]["screenshotDisplayType"].as_str() == Some(display_type))
            .and_then(|s| s["id"].as_str())
        {
            existing.to_string()
        } else {
            let created = self.send_json(
                t,
                crate::http::Method::Post,
                format!("{API}/appScreenshotSets"),
                json!({
                    "data": {
                        "type": "appScreenshotSets",
                        "attributes": { "screenshotDisplayType": display_type },
                        "relationships": {
                            "appStoreVersionLocalization": {
                                "data": { "type": "appStoreVersionLocalizations", "id": loc_id }
                            }
                        }
                    }
                }),
                "create appScreenshotSet",
            )?;
            created["data"]["id"]
                .as_str()
                .ok_or_else(|| StoreError::api("no_set_id", "create appScreenshotSet: no id"))?
                .to_string()
        };

        // Clear existing screenshots in this display set before uploading replacements
        // so stale/cropped screenshots do not accumulate alongside the new ones.
        let existing_shots = self.get(
            t,
            Request::get(format!("{API}/appScreenshotSets/{set_id}/appScreenshots")).query("limit", "50"),
            "list appScreenshots",
        )?;
        let old_ids = existing_shots["data"].as_array()
            .and_then(|rows| rows.iter().map(|old| old["id"].as_str()).collect::<Option<Vec<_>>>())
            .ok_or_else(|| StoreError::api("invalid_screenshots", "Cannot verify existing Apple screenshots"))?;
        for old_id in old_ids {
            let tok = self.token()?;
            let dreq = Request::with_method(
                crate::http::Method::Delete,
                format!("{API}/appScreenshots/{old_id}"),
            )
            .header("Authorization", &format!("Bearer {tok}"));
            ok(&send(t, &dreq)?, "delete appScreenshot")?;
        }

        for sc in screenshots {
            let bytes = std::fs::read(&sc.path).map_err(|e| StoreError::new(ErrorKind::Local, e.to_string()))?;
            let md5 = hex::encode(md5::Md5::digest(&bytes));
            let res = self.send_json(
                t,
                crate::http::Method::Post,
                format!("{API}/appScreenshots"),
                json!({
                    "data": {
                        "type": "appScreenshots",
                        "attributes": {
                            "fileSize": bytes.len(),
                            "fileName": sc.name,
                        },
                        "relationships": {
                            "appScreenshotSet": {
                                "data": { "type": "appScreenshotSets", "id": set_id }
                            }
                        }
                    }
                }),
                "reserve appScreenshot",
            )?;
            let shot_id = res["data"]["id"]
                .as_str()
                .ok_or_else(|| StoreError::api("no_shot_id", "reserve appScreenshot: no id"))?;
            for op in res["data"]["attributes"]["uploadOperations"].as_array().into_iter().flatten() {
                let url = op["url"].as_str().unwrap_or_default();
                let offset = op["offset"].as_u64().unwrap_or(0) as usize;
                let length = op["length"].as_u64().unwrap_or(bytes.len() as u64) as usize;
                let end = (offset + length).min(bytes.len());
                let mut put = Request::with_method(crate::http::Method::Put, url);
                for h in op["requestHeaders"].as_array().into_iter().flatten() {
                    if let (Some(k), Some(v)) = (h["name"].as_str(), h["value"].as_str()) {
                        put = put.header(k, v);
                    }
                }
                put.body = crate::http::Body::Bytes(bytes[offset..end].to_vec());
                let r = send(t, &put)?;
                if !(200..300).contains(&r.status) {
                    return Err(StoreError::api(r.status, format!("upload {} chunk failed", sc.name)));
                }
            }
            self.send_json(
                t,
                crate::http::Method::Patch,
                format!("{API}/appScreenshots/{shot_id}"),
                json!({
                    "data": {
                        "type": "appScreenshots",
                        "id": shot_id,
                        "attributes": {
                            "uploaded": true,
                            "sourceFileChecksum": md5,
                        }
                    }
                }),
                "commit appScreenshot",
            )?;
        }
        Ok(())
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let mut calls = vec![
            PlannedCall::new("check", "GET", format!("{API}/builds"))
                .param("bundleId", &info.package)
                .param(
                    "version",
                    info.build_version
                        .clone()
                        .or_else(|| info.version_code.map(|v| v.to_string()))
                        .unwrap_or_default(),
                ),
            PlannedCall::new("upload", "POST", format!("{API}/buildUploads"))
                .param("platform", self.platform)
                .param("file", &info.file_name),
            PlannedCall::new("compliance", "GET", format!("{API}/builds/{{buildId}}")),
            PlannedCall::new("draft", "POST", format!("{API}/appStoreVersions"))
                .param("platform", self.platform)
                .param("versionString", info.version_name.as_deref().unwrap_or("")),
            PlannedCall::new("bind", "PATCH", format!("{API}/appStoreVersions/{{versionId}}/relationships/build")),
        ];
        if !input.notes.is_empty() {
            calls.push(
                PlannedCall::new("notes", "PATCH", format!("{API}/appStoreVersionLocalizations/{{locId}}"))
                    .param("whatsNew", &input.notes),
            );
        }
        let ri = input.review_info.normalized();
        if !ri.is_empty() {
            let mut rc = PlannedCall::new("review_info", "PATCH", format!("{API}/appStoreReviewDetails/{{id}}"));
            if ri.has_account() {
                rc = rc.param("demoAccountRequired", "true").param("demoAccountName", &ri.account);
            }
            if let Some(n) = ri.notes_text(4000) {
                rc = rc.param("notes", n);
            }
            calls.push(rc);
        }
        calls.push(PlannedCall::new("submit", "POST", format!("{API}/reviewSubmissions")));
        Ok(calls)
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let (app_id, _) = self.find_app(t, &info.package).map_err(|e| ("app_id".into(), e))?;
        done.complete("app_id")?;

        let existing_build = self.find_valid_build(t, &app_id, info).map_err(|e| ("check".into(), e))?;
        done.complete("check")?;

        let build_id = if let Some(bid) = existing_build {
            bid
        } else if !info.path.is_empty() && std::path::Path::new(&info.path).exists() {
            let uploaded = self
                .upload_build(t, &app_id, info)
                .map_err(|e| ("upload".into(), e))?;
            done.complete("upload")?;
            match uploaded {
                Some(bid) => bid,
                None => {
                    let name = if info.file_name.is_empty() { &info.path } else { &info.file_name };
                    return Err((
                        "process".into(),
                        StoreError::new(
                            ErrorKind::Local,
                            format!(
                                "已通过 Apple Build Uploads API 上传 {name} 成功，Apple 正在云端处理构建（通常需 2–5 分钟）。请稍后再次点击发布，系统将自动识别已处理完成的构建并绑定提审，无需重复上传。"
                            ),
                        ),
                    ));
                }
            }
        } else {
            let ver_hint = info
                .version_code
                .map(|v| format!(" (Build {v})"))
                .unwrap_or_default();
            return Err((
                "upload".into(),
                StoreError::new(
                    ErrorKind::Local,
                    format!("App Store Connect 上未找到已处理完成的构建{ver_hint}，且本地未找到可上传的 .ipa/.pkg 文件。"),
                ),
            ));
        };

        // This declaration belongs to the publisher. Never guess or write it.
        let bj = self
            .get(
                t,
                Request::get(format!("{API}/builds/{build_id}")).query("fields[builds]", "usesNonExemptEncryption"),
                "check build encryption",
            )
            .map_err(|e| ("compliance".into(), e))?;
        if !bj["data"]["attributes"]["usesNonExemptEncryption"].is_boolean() {
            return Err((
                "compliance".into(),
                StoreError::new(
                    ErrorKind::Local,
                    "Confirm export compliance in App Store Connect before submitting.",
                ),
            ));
        }
        done.complete("compliance")?;

        let vj = self
            .get(
                t,
                Request::get(format!("{API}/apps/{app_id}/appStoreVersions"))
                    .query("filter[platform]", self.platform)
                    .query("limit", "10"),
                "appStoreVersions",
            )
            .map_err(|e| ("draft".into(), e))?;
        let existing_v = vj["data"].as_array().and_then(|a| {
            a.iter().find(|v| {
                matches!(
                    v["attributes"]["appVersionState"].as_str(),
                    Some("PREPARE_FOR_SUBMISSION" | "DEVELOPER_REJECTED" | "METADATA_REJECTED")
                )
            })
        });
        let version_id = if let Some(v) = existing_v {
            let vid = str_of(&v["id"]).ok_or_else(|| {
                ("draft".into(), StoreError::api("no_version", "existing appStoreVersion: missing id"))
            })?;
            let cur_ver = v["attributes"]["versionString"].as_str().unwrap_or("");
            if let Some(want_ver) = info.version_name.as_deref().filter(|s| !s.is_empty() && *s != cur_ver) {
                self.send_json(
                    t,
                    crate::http::Method::Patch,
                    format!("{API}/appStoreVersions/{vid}"),
                    json!({
                        "data": {
                            "type": "appStoreVersions",
                            "id": vid,
                            "attributes": { "versionString": want_ver }
                        }
                    }),
                    "update versionString",
                ).map_err(|e| ("draft".into(), e))?;
            }
            vid
        } else {
            let ver_str = info.version_name.clone().unwrap_or_else(|| "1.0.0".to_string());
            let body = json!({
                "data": {
                    "type": "appStoreVersions",
                    "attributes": {
                        "platform": self.platform,
                        "versionString": ver_str,
                    },
                    "relationships": {
                        "app": { "data": { "type": "apps", "id": app_id } }
                    }
                }
            });
            let cj = self
                .send_json(t, crate::http::Method::Post, format!("{API}/appStoreVersions"), body, "create version")
                .map_err(|e| ("draft".into(), e))?;
            str_of(&cj["data"]["id"]).ok_or_else(|| {
                ("draft".into(), StoreError::api("no_version", "create appStoreVersion: missing id"))
            })?
        };
        done.complete("draft")?;

        let bind_body = json!({
            "data": { "type": "builds", "id": build_id }
        });
        self.send_json(
            t,
            crate::http::Method::Patch,
            format!("{API}/appStoreVersions/{version_id}/relationships/build"),
            bind_body,
            "bind build",
        )
        .map_err(|e| ("bind".into(), e))?;
        done.complete("bind")?;

        if !input.notes.is_empty() {
            let lj = self.get(
                t,
                Request::get(format!("{API}/appStoreVersions/{version_id}/appStoreVersionLocalizations"))
                    .query("limit", "50"),
                "localizations",
            ).map_err(|e| ("notes".into(), e))?;
            let locs = lj["data"].as_array().cloned().unwrap_or_default();
            let loc_id = locs.iter()
                .find(|l| l["attributes"]["locale"].as_str().is_some_and(|v|canonical_locale(v)==canonical_locale(apple_locale(input.language()))))
                .and_then(|l| str_of(&l["id"]))
                .ok_or_else(|| ("notes".into(), StoreError::api("missing_locale", "No Apple locale for release notes")))?;
            let nbody = json!({
                "data": {
                    "type": "appStoreVersionLocalizations",
                    "id": loc_id,
                    "attributes": { "whatsNew": input.notes }
                }
            });
            self.send_json(
                t,
                crate::http::Method::Patch,
                format!("{API}/appStoreVersionLocalizations/{loc_id}"),
                nbody,
                "whatsNew",
            )
            .map_err(|e| ("notes".into(), e))?;
            done.complete("notes")?;
        }

        let ri = input.review_info.normalized();
        if !ri.is_empty() {
            let mut attrs = serde_json::Map::new();
            if ri.has_account() {
                attrs.insert("demoAccountRequired".into(), json!(true));
                attrs.insert("demoAccountName".into(), json!(ri.account));
                let pw = if ri.is_sms() && ri.password.is_empty() {
                    ri.access_code.clone()
                } else {
                    ri.password.clone()
                };
                if !pw.is_empty() {
                    attrs.insert("demoAccountPassword".into(), json!(pw));
                }
            }
            let mut note_parts: Vec<String> = vec![];
            if ri.is_sms() && !ri.access_code.is_empty() {
                note_parts.push(format!("短信验证码：{}（登录方式：短信验证码）", ri.access_code));
            } else if !ri.access_code.is_empty() {
                note_parts.push(format!("附加口令/邀请码：{}", ri.access_code));
            }
            if !ri.notes.is_empty() {
                note_parts.push(ri.notes.clone());
            }
            if !note_parts.is_empty() {
                attrs.insert("notes".into(), json!(note_parts.join("\n")));
            }
            let existing_rd = self
                .get(
                    t,
                    Request::get(format!("{API}/appStoreVersions/{version_id}/appStoreReviewDetail")),
                    "get appStoreReviewDetail",
                )
                .ok()
                .and_then(|j| str_of(&j["data"]["id"]));
            if let Some(rd_id) = existing_rd {
                self.send_json(
                    t,
                    crate::http::Method::Patch,
                    format!("{API}/appStoreReviewDetails/{rd_id}"),
                    json!({
                        "data": {
                            "type": "appStoreReviewDetails",
                            "id": rd_id,
                            "attributes": Value::Object(attrs)
                        }
                    }),
                    "update appStoreReviewDetail",
                )
                .map_err(|e| ("review_info".into(), e))?;
            } else {
                self.send_json(
                    t,
                    crate::http::Method::Post,
                    format!("{API}/appStoreReviewDetails"),
                    json!({
                        "data": {
                            "type": "appStoreReviewDetails",
                            "attributes": Value::Object(attrs),
                            "relationships": {
                                "appStoreVersion": {
                                    "data": { "type": "appStoreVersions", "id": version_id }
                                }
                            }
                        }
                    }),
                    "create appStoreReviewDetail",
                )
                .map_err(|e| ("review_info".into(), e))?;
            }
            done.complete("review_info")?;
        }

        let rsub = self
            .send_json(
                t,
                crate::http::Method::Post,
                format!("{API}/reviewSubmissions"),
                json!({
                    "data": {
                        "type": "reviewSubmissions",
                        "attributes": { "platform": self.platform },
                        "relationships": {
                            "app": { "data": { "type": "apps", "id": app_id } }
                        }
                    }
                }),
                "create reviewSubmission",
            )
            .map_err(|e| ("submit".into(), e))?;
        let rsub_id = str_of(&rsub["data"]["id"]).ok_or_else(|| {
            ("submit".into(), StoreError::api("no_review_sub", "create reviewSubmission: missing id"))
        })?;
        self.send_json(
            t,
            crate::http::Method::Post,
            format!("{API}/reviewSubmissionItems"),
            json!({
                "data": {
                    "type": "reviewSubmissionItems",
                    "relationships": {
                        "reviewSubmission": { "data": { "type": "reviewSubmissions", "id": rsub_id } },
                        "appStoreVersion": { "data": { "type": "appStoreVersions", "id": version_id } }
                    }
                }
            }),
            "attach version to reviewSubmission",
        )
        .map_err(|e| ("submit".into(), e))?;
        self.send_json(
            t,
            crate::http::Method::Patch,
            format!("{API}/reviewSubmissions/{rsub_id}"),
            json!({
                "data": {
                    "type": "reviewSubmissions",
                    "id": rsub_id,
                    "attributes": { "submitted": true }
                }
            }),
            "submit reviewSubmission",
        )
        .map_err(|e| ("submit".into(), e))?;
        done.complete("submit")?;
        Ok(Some(rsub_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn creds(dir: &std::path::Path) -> crate::creds::MemoryVault {
        let path = dir.join("AuthKey_TEST.p8");
        std::fs::write(&path, super::super::jwt::tests::test_p8()).unwrap();
        testutil::vault(
            "apple",
            &[
                ("issuer_id", "69a6de7e-0000-47e3-e053-5b8c7c11a4d1"),
                ("key_id", "2X9R4HXF34"),
                ("key_file", path.to_str().unwrap()),
            ],
        )
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("apprecch-apple-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn latest_version_with_build() {
        let d = tmp("latest");
        let t = MockTransport::new(|req| {
            assert!(req
                .headers
                .iter()
                .any(|(k, v)| k == "Authorization" && v.starts_with("Bearer ey")));
            MockTransport::ok(if req.url.ends_with("/apps") {
                assert_eq!(req.param("filter[bundleId]"), Some("com.example.app"));
                r#"{"data":[{"type":"apps","id":"1234567890","attributes":{"bundleId":"com.example.app.widget","name":"W"}},{"type":"apps","id":"987","attributes":{"bundleId":"com.example.app","name":"轻记账"}}]}"#
            } else if req.url.ends_with("/apps/987/appStoreVersions") {
                assert_eq!(req.param("filter[platform]"), Some("MAC_OS"));
                r#"{"data":[
                  {"type":"appStoreVersions","id":"v1","attributes":{"versionString":"1.7.2","appVersionState":"READY_FOR_DISTRIBUTION","createdDate":"2026-10-01T00:00:00Z"},"relationships":{"build":{"data":{"type":"builds","id":"b1"}}}},
                  {"type":"appStoreVersions","id":"v2","attributes":{"versionString":"1.8.0","appStoreState":"METADATA_REJECTED","createdDate":"2026-12-10T00:00:00Z"},"relationships":{"build":{"data":{"type":"builds","id":"b2"}}}}],
                  "included":[{"type":"builds","id":"b1","attributes":{"version":"172"}},{"type":"builds","id":"b2","attributes":{"version":"180"}}]}"#
            } else {
                r#"{"data":[]}"#
            })
        });
        let s = query(&creds(&d), &t, "mac_app_store", "com.example.app").unwrap();
        assert_eq!(s.app_id.as_deref(), Some("987"));
        assert_eq!(s.version_name.as_deref(), Some("1.8.0"));
        assert_eq!(s.version_code, Some(180));
        assert_eq!(s.status, Some(Status::Rejected));
        assert_eq!(s.raw_status, "METADATA_REJECTED");
    }

    #[test]
    fn not_authorized() {
        let d = tmp("auth");
        let t = MockTransport::new(|_| Response {
            status: 401,
            text: r#"{"errors":[{"status":"401","code":"NOT_AUTHORIZED","title":"Authentication credentials are missing or invalid.","detail":"Provide a properly configured and signed bearer token."}]}"#.into(),
            headers: vec![],
        });
        let e = verify(&creds(&d), &t, "apple").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AuthFailed);
        assert_eq!(e.code.as_deref(), Some("NOT_AUTHORIZED"));
    }

    #[test]
    fn missing_key_file_is_local() {
        let vault = testutil::vault(
            "apple",
            &[
                ("issuer_id", "iss"),
                ("key_id", "kid"),
                ("key_file", "/nonexistent/AuthKey.p8"),
            ],
        );
        let t = MockTransport::new(|_| MockTransport::ok("{}"));
        let e = verify(&vault, &t, "apple").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Local);
        assert!(t.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn states_map() {
        assert_eq!(map_state("WAITING_FOR_REVIEW"), Status::InReview);
        assert_eq!(map_state("PENDING_DEVELOPER_RELEASE"), Status::Pending);
        assert_eq!(map_state("SOMETHING_NEW"), Status::Unknown);
    }

    #[test]
    fn lists_apps_across_pages() {
        let d = tmp("list");
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/apps") {
                assert_eq!(req.param("limit"), Some("200"));
                r#"{"data":[{"type":"apps","id":"1","attributes":{"bundleId":"com.example.a","name":"A"}}],"links":{"next":"https://api.appstoreconnect.apple.com/v1/apps?cursor=Mg"}}"#
            } else {
                assert!(req.url.contains("cursor=Mg"));
                r#"{"data":[{"type":"apps","id":"2","attributes":{"bundleId":"com.example.b","name":"B"}}],"links":{}}"#
            })
        });
        let list = super::super::list_apps(&creds(&d), &t, "app_store").unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(
            (
                list[1].package.as_str(),
                list[1].app_id.as_deref(),
                list[1].store.as_str()
            ),
            ("com.example.b", Some("2"), "app_store")
        );
    }

    #[test]
    fn query_fetches_icon_and_screenshots() {
        let d = tmp("media");
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/apps") {
                r#"{"data":[{"type":"apps","id":"987","attributes":{"bundleId":"com.example.app","name":"轻记账"}}]}"#
            } else if req.url.ends_with("/appStoreVersions") {
                r#"{"data":[{"type":"appStoreVersions","id":"v1","attributes":{"versionString":"1.2.0","appVersionState":"READY_FOR_DISTRIBUTION","createdDate":"2026-12-01T00:00:00Z"},"relationships":{"build":{"data":{"type":"builds","id":"b1"}}}}],"included":[{"type":"builds","id":"b1","attributes":{"version":"12","iconAssetToken":{"templateUrl":"https://example.invalid/icon/{w}x{h}bb.{f}","width":1024,"height":1024}}}]}"#
            } else if req.url.ends_with("/appStoreVersionLocalizations") {
                r#"{"data":[{"type":"appStoreVersionLocalizations","id":"loc1","attributes":{"locale":"zh-Hans","description":"应用介绍","whatsNew":"修复问题"}}]}"#
            } else if req.url.ends_with("/appScreenshotSets") {
                r#"{"data":[{"type":"appScreenshotSets","id":"set1","attributes":{"screenshotDisplayType":"APP_IPHONE_67"},"relationships":{"appScreenshots":{"data":[{"type":"appScreenshots","id":"s1"},{"type":"appScreenshots","id":"s2"}]}}}],"included":[{"type":"appScreenshots","id":"s1","attributes":{"imageAsset":{"templateUrl":"https://example.invalid/shot1/{w}x{h}.{f}","width":1290,"height":2796}}},{"type":"appScreenshots","id":"s2","attributes":{"imageAsset":{"templateUrl":"https://example.invalid/shot2/{w}x{h}.{f}","width":1290,"height":2796}}}]}"#
            } else {
                r#"{"data":[]}"#
            })
        });
        let st = query(&creds(&d), &t, "app_store", "com.example.app").unwrap();
        let detail = st.detail.expect("detail should be populated");
        assert_eq!(detail.icon_url.as_deref(), Some("https://example.invalid/icon/1024x1024bb.png"));
        assert_eq!(detail.screenshots.len(), 2);
        assert_eq!(detail.screenshots[0], "https://example.invalid/shot1/1290x2796.jpg");
        assert_eq!(detail.description.as_deref(), Some("应用介绍"));
        assert_eq!(detail.release_notes.as_deref(), Some("修复问题"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn release_uploads_ipa_via_build_uploads_api() {
        upload_with_compliance(true, None)
    }

    #[test]
    fn unknown_compliance_does_not_declare_or_submit() {
        upload_with_compliance(false, None)
    }

    #[test]
    fn failed_version_change_or_missing_locale_prevents_submission() {
        upload_with_compliance(true, Some("draft"));
        upload_with_compliance(true, Some("notes"));
    }

    fn upload_with_compliance(known: bool, fail: Option<&'static str>) {
        upload_for_platform(known, fail, "IOS");
    }

    #[test]
    fn writes_use_only_the_requested_localization() {
        let locs = [
            json!({"id":"en","attributes":{"locale":"en-US"}}),
            json!({"id":"jp","attributes":{"locale":"ja"}}),
            json!({"id":"tw","attributes":{"locale":"zh-Hant-TW"}}),
        ];
        assert_eq!(localization_id(&locs, "ja-JP").unwrap(), "jp");
        assert_eq!(localization_id(&locs, "zh-TW").unwrap(), "tw");
        assert!(localization_id(&locs, "en-GB").is_err());
        assert!(localization_id(&[locs[0].clone(), locs[0].clone()], "en-US").is_err());
        let d = tmp("target-locale");
        let adapter = Apple::new(creds(&d).load("apple").unwrap().unwrap(), "IOS");
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/apps") {
                MockTransport::ok(r#"{"data":[{"id":"987","attributes":{"bundleId":"com.example.app"}}]}"#)
            } else if req.url.ends_with("/appStoreVersions") {
                MockTransport::ok(r#"{"data":[{"id":"draft","attributes":{"appVersionState":"PREPARE_FOR_SUBMISSION"}}]}"#)
            } else if req.url.ends_with("/appStoreVersionLocalizations") {
                MockTransport::ok(r#"{"data":[{"id":"en","attributes":{"locale":"en-US"}}]}"#)
            } else {
                panic!("must not edit any language or touch screenshots")
            }
        });
        let text = crate::metadata::Text { description: Some("sample".into()), ..Default::default() };
        let listing = [("en-US".into(), text.clone()), ("ja-JP".into(), text)].into_iter().collect();
        assert!(adapter.put_listing(&t, "com.example.app", &listing).is_err());
        let shot = serde_json::from_value(json!({"name":"test","path":"test","size":8,
            "width":100,"height":100,"orientation":"square","format":"png","sha256":"test"})).unwrap();
        assert!(adapter.put_media(&t, "com.example.app", "ja-JP", None, &[shot]).is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn mac_app_store_submission_and_lost_reply() {
        upload_for_platform(true, None, "MAC_OS");
    }

    fn upload_for_platform(known: bool, fail: Option<&'static str>, platform: &'static str) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let mac = platform == "MAC_OS";
        let d = tmp(if mac { "mac-upload" } else { fail.unwrap_or(if known { "upload" } else { "compliance" }) });
        let name = if mac { "demo.pkg" } else { "demo.ipa" };
        let ipa_path = d.join(name);
        let payload = b"0123456789ABCDEF";
        std::fs::write(&ipa_path, payload).unwrap();
        let expected_md5 = hex::encode(md5::Md5::digest(payload));
        let builds_calls = AtomicUsize::new(0);

        let t = MockTransport::new(move |req| {
            if fail.is_some() {
                assert!(!req.url.contains("/reviewSubmission"), "must stop before review");
            }
            if fail == Some("draft") && req.url.ends_with("/apps/987/appStoreVersions") {
                return MockTransport::ok(r#"{"data":[{"id":"old","attributes":{"versionString":"1.0","appVersionState":"PREPARE_FOR_SUBMISSION"}}]}"#);
            }
            if fail == Some("draft") && req.url.ends_with("/appStoreVersions/old") {
                return crate::http::Response { status: 409, text: "{}".into(), headers: vec![] };
            }
            if fail == Some("notes") && req.url.ends_with("/appStoreVersionLocalizations") {
                return MockTransport::ok(r#"{"data":[]}"#);
            }
            if req.url.ends_with("/apps") {
                MockTransport::ok(r#"{"data":[{"type":"apps","id":"987","attributes":{"bundleId":"com.example.app","name":"Demo"}}]}"#)
            } else if req.url.ends_with("/builds") {
                if builds_calls.fetch_add(1, Ordering::SeqCst) == 0 {
                    MockTransport::ok(r#"{"data":[]}"#)
                } else {
                    MockTransport::ok(
                        &r#"{"data":[{"type":"builds","id":"b-new","attributes":{"version":"42","processingState":"VALID"},"relationships":{"preReleaseVersion":{"data":{"id":"pre"}}}}],"included":[{"type":"preReleaseVersions","id":"pre","attributes":{"version":"1.2.15","platform":"IOS"}}]}"#.replace("IOS", platform),
                    )
                }
            } else if req.url.ends_with("/buildUploads") && req.method == crate::http::Method::Post {
                MockTransport::ok(r#"{"data":{"type":"buildUploads","id":"bu-1"}}"#)
            } else if req.url.ends_with("/buildUploadFiles") && req.method == crate::http::Method::Post {
                MockTransport::ok(r#"{"data":{"type":"buildUploadFiles","id":"bf-1","attributes":{"uploadOperations":[{"method":"PUT","url":"https://upload.example.invalid/part1","offset":0,"length":8,"requestHeaders":[{"name":"Content-Type","value":"application/octet-stream"}]},{"method":"PUT","url":"https://upload.example.invalid/part2","offset":8,"length":8,"requestHeaders":[{"name":"Content-Type","value":"application/octet-stream"}]}]}}}"#)
            } else if req.url.starts_with("https://upload.example.invalid/") {
                assert!(!req.headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("Authorization")));
                MockTransport::ok("")
            } else if req.url.ends_with("/buildUploadFiles/bf-1") && req.method == crate::http::Method::Patch {
                if let crate::http::Body::Json(v) = &req.body {
                    assert_eq!(v["data"]["attributes"]["uploaded"], true);
                    assert_eq!(v["data"]["attributes"]["sourceFileChecksums"]["file"]["algorithm"], "MD5");
                } else {
                    panic!("expected JSON body on PATCH buildUploadFiles");
                }
                MockTransport::ok(r#"{"data":{"type":"buildUploadFiles","id":"bf-1"}}"#)
            } else if req.url.ends_with("/buildUploads/bu-1") && req.method == crate::http::Method::Get {
                MockTransport::ok(r#"{"data":{"type":"buildUploads","id":"bu-1","attributes":{"state":{"state":"COMPLETE"}}}}"#)
            } else if req.url.ends_with("/apps/987/appStoreVersions") {
                MockTransport::ok(r#"{"data":[]}"#)
            } else if req.url.ends_with("/appStoreVersions") && req.method == crate::http::Method::Post {
                MockTransport::ok(r#"{"data":{"type":"appStoreVersions","id":"v-1"}}"#)
            } else if req.url.ends_with("/builds/b-new") && req.method == crate::http::Method::Get {
                if !known {
                    return MockTransport::ok(r#"{"data":{"attributes":{"usesNonExemptEncryption":null}}}"#);
                }
                MockTransport::ok(
                    r#"{"data":{"type":"builds","id":"b-new","attributes":{"usesNonExemptEncryption":false}}}"#,
                )
            } else if req.url.ends_with("/appStoreVersions/v-1/relationships/build") {
                MockTransport::ok("")
            } else if req.url.ends_with("/appStoreVersions/v-1/appStoreVersionLocalizations") {
                MockTransport::ok(r#"{"data":[{"type":"appStoreVersionLocalizations","id":"loc-1","attributes":{"locale":"zh-Hans"}}]}"#)
            } else if req.url.ends_with("/appStoreVersionLocalizations/loc-1") {
                MockTransport::ok(r#"{"data":{"type":"appStoreVersionLocalizations","id":"loc-1"}}"#)
            } else if req.url.ends_with("/reviewSubmissions") && req.method == crate::http::Method::Post {
                MockTransport::ok(r#"{"data":{"type":"reviewSubmissions","id":"rs-1"}}"#)
            } else if req.url.ends_with("/reviewSubmissionItems") {
                MockTransport::ok(r#"{"data":{"type":"reviewSubmissionItems","id":"rsi-1"}}"#)
            } else if req.url.ends_with("/reviewSubmissions/rs-1") {
                MockTransport::ok(r#"{"data":{"type":"reviewSubmissions","id":"rs-1"}}"#)
            } else {
                panic!("unexpected request: {:?} {}", req.method, req.url);
            }
        });

        let info = PackageInfo {
            path: ipa_path.display().to_string(),
            file_name: name.into(),
            kind: if mac { crate::package::Kind::Pkg } else { crate::package::Kind::Ipa },
            platform: if mac { "macos" } else { "ios" }.into(),
            size: payload.len() as u64,
            package: "com.example.app".into(),
            version_name: Some("1.2.15".into()),
            version_code: Some(42),
            ..Default::default()
        };
        let input = ReleaseInput {
            notes: "修复已知问题".into(),
            ..Default::default()
        };
        let mut done = vec![];
        let adapter = Apple::new(creds(&d).load("apple").unwrap().unwrap(), platform);
        let result = adapter.release(&t, &info, &input, &mut done);
        if let Some(stage) = fail {
            assert_eq!(result.unwrap_err().0, stage);
            assert!(!done.iter().any(|step| step == "submit"));
            let _ = std::fs::remove_dir_all(d);
            return;
        }
        if !known {
            assert_eq!(result.unwrap_err().0, "compliance");
            assert!(t.requests.lock().unwrap().last().unwrap().url.ends_with("/builds/b-new"));
            let _ = std::fs::remove_dir_all(d);
            return;
        }
        let sub_id = result.unwrap();
        t.lose_final_reply(|wire,progress|adapter.release(wire,&info,&input,progress));
        assert_eq!(sub_id.as_deref(), Some("rs-1"));
        assert!(done.contains(&"upload".to_string()));
        assert!(done.contains(&"submit".to_string()));

        let reqs = t.requests.lock().unwrap();
        let patch = reqs.iter().find(|r| r.url.ends_with("/buildUploadFiles/bf-1")).unwrap();
        if let crate::http::Body::Json(v) = &patch.body {
            assert_eq!(v["data"]["attributes"]["sourceFileChecksums"]["file"]["hash"].as_str(), Some(expected_md5.as_str()));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn builds_require_exact_platform_version_and_build() {
        let d = tmp("match");
        let adapter = Apple::new(creds(&d).load("apple").unwrap().unwrap(), "IOS");
        let mut info = PackageInfo {
            version_name: Some("2.3".into()),
            build_version: Some("2.3.42".into()),
            ..Default::default()
        };
        let mock = |n: usize| {
            MockTransport::new(move |_| {
                let entry = json!({"id":"correct","attributes":{"version":"2.3.42","processingState":"VALID"},"relationships":{"preReleaseVersion":{"data":{"id":"pre"}}}});
                let data = json!({"data":vec![entry;n],"included":[{"id":"pre","type":"preReleaseVersions","attributes":{"version":"2.3","platform":"IOS"}}]});
                MockTransport::ok(&data.to_string())
            })
        };
        assert_eq!(
            adapter.find_valid_build(&mock(1), "app", &info).unwrap().as_deref(),
            Some("correct")
        );
        assert!(adapter.find_valid_build(&mock(2), "app", &info).is_err());
        let mac = Apple::new(creds(&d).load("apple").unwrap().unwrap(), "MAC_OS");
        assert!(mac.find_valid_build(&mock(1), "app", &info).unwrap().is_none());
        info.build_version = Some("42".into());
        assert!(adapter.find_valid_build(&mock(1), "app", &info).unwrap().is_none());
        info.build_version = Some("2.3.42".into());
        info.version_name = Some("3".into());
        assert!(adapter.find_valid_build(&mock(1), "app", &info).unwrap().is_none());
        info.build_version = None;
        assert!(adapter.find_valid_build(&mock(1), "app", &info).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
