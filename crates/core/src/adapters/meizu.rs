//! Meizu App Store (魅族应用商店 / Flyme Open Platform) publishing API.
//! Docs: https://open.flyme.cn/docs?id=333

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use super::*;
use crate::http::{Part, Request};
use crate::metadata::{Listing, Text};

const API: &str = "https://developer.meizu.com";
const PAGE_LIMIT: usize = 10;
const MAX_PAGES: usize = 50;

static TRACE_SEQ: AtomicU64 = AtomicU64::new(1);

pub struct Meizu {
    v: Values,
    token: Mutex<Option<String>>,
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn gen_trace_id() -> String {
    let seq = TRACE_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut h = Sha256::new();
    h.update(format!("{}-{seq}", now_millis()).as_bytes());
    let hex = hex::encode(h.finalize());
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Meizu SHA-256 request signature:
/// `sha256("clientId=...&timestamp=...&traceId=...&uri=...:{clientSecret}")`
/// where `uri` is the request path without query string.
pub fn sign(
    client_id: &str,
    client_secret: &str,
    timestamp: &str,
    trace_id: &str,
    uri: &str,
) -> String {
    let raw = format!(
        "clientId={client_id}&timestamp={timestamp}&traceId={trace_id}&uri={uri}:{client_secret}"
    );
    let mut h = Sha256::new();
    h.update(raw.as_bytes());
    hex::encode(h.finalize())
}

/// Meizu response envelope: `{"code": 200, "msg": "", "value": ...}`.
fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    let code = j["code"].as_i64();
    if r.status == 200 && code == Some(200) {
        return Ok(j["value"].clone());
    }
    let msg = j["msg"]
        .as_str()
        .or(j["message"].as_str())
        .unwrap_or("");
    let code_str = code
        .map(|c| c.to_string())
        .unwrap_or_else(|| r.status.to_string());
    let detail = if msg.is_empty() {
        format!("{what}: HTTP {}", r.status)
    } else {
        format!("{what}: {msg}")
    };
    let mut err = StoreError::api(code_str, detail);
    match code {
        Some(113033 | 113036 | 113037 | 113038) => err.kind = ErrorKind::AuthFailed,
        Some(113003 | 120006) => err.kind = ErrorKind::AppNotFound,
        _ if r.status == 401 || r.status == 403 => err.kind = ErrorKind::AuthFailed,
        _ => {}
    }
    Err(err)
}

pub fn map_status(code: i64) -> (&'static str, Status) {
    match code {
        20 => ("待审核", Status::InReview),
        30 => ("审核不通过", Status::Rejected),
        50 => ("已上架", Status::Live),
        70 => ("已下架", Status::Withdrawn),
        100 => ("审核中", Status::InReview),
        _ => ("未知", Status::Unknown),
    }
}

fn mime_for(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/png",
    }
}

fn split_csv_or_array(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => s
            .split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(String::from)
            .collect(),
        Value::Array(arr) => arr
            .iter()
            .filter_map(str_of)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        _ => vec![],
    }
}

fn copy_str(dst: &mut Map<String, Value>, src: &Value, src_key: &str, dst_key: &str) {
    if let Some(s) = str_of(&src[src_key]) {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            dst.insert(dst_key.into(), Value::String(trimmed.to_string()));
        }
    }
}

fn copy_int(dst: &mut Map<String, Value>, src: &Value, src_key: &str, dst_key: &str) {
    if let Some(n) = int_of(&src[src_key]) {
        dst.insert(dst_key.into(), json!(n));
    }
}

/// The `app/publish`, `failapp/update` and `saleapp/update` payload: what the
/// store has now, with `text` and the uploaded images replaced.
fn publish_body(
    cur: &Value,
    item: &Value,
    package: &str,
    package_url: String,
    (icon, shots): (Option<String>, Vec<String>),
    text: &Text,
    privacy_url: Option<&str>,
) -> Map<String, Value> {
    let mut body = Map::new();
    let app_name = str_of(&cur["name"]).or_else(|| str_of(&item["name"])).unwrap_or_else(|| package.to_string());
    body.insert("appName".into(), Value::String(app_name));
    copy_str(&mut body, cur, "appDescription", "appDesc");
    copy_str(&mut body, cur, "verDescription", "verDesc");
    body.insert("catid".into(), json!(int_of(&cur["categoryId"]).unwrap_or(1)));
    copy_int(&mut body, cur, "category2Id", "cat2id");
    copy_int(&mut body, cur, "tagId", "tagId");
    copy_str(&mut body, cur, "authorName", "authorName");
    body.insert("packageUrl".into(), Value::String(package_url));
    if let Some(ic) = icon.or_else(|| str_of(&cur["icon"])) {
        body.insert("icon".into(), Value::String(ic));
    }
    let shots = if shots.is_empty() { split_csv_or_array(&cur["screenShots"]) } else { shots };
    if !shots.is_empty() {
        body.insert("screenShots".into(), json!(shots));
    }
    // `/app/detail` returns `certificates` as a comma-separated String, while
    // the write calls expect `List<String>`.
    let certs = split_csv_or_array(&cur["certificates"]);
    if !certs.is_empty() {
        body.insert("certificates".into(), json!(certs));
    }
    if let Some(url) = str_of(&cur["privacyPolicyUrl"]).or_else(|| privacy_url.map(str::to_string).filter(|s| !s.trim().is_empty())) {
        body.insert("privacyPolicyUrl".into(), Value::String(url));
    }
    for key in [
        "keyword",
        "recommendDesc",
        "softwareAuthorNum",
        "devContact",
        "ageBracket",
        "qualifcation", // exact Meizu API field spelling
        "dwmc",
        "zjlx",
        "zjhm",
        "yyzzjlx",
        "yyzmc",
        "yyzzjhm",
        "yyzlxrlxfs",
        "yylb",
        "zbzShengId",
    ] {
        copy_str(&mut body, cur, key, key);
    }
    for (key, v) in [("appName", &text.name), ("recommendDesc", &text.short_description), ("appDesc", &text.description), ("verDesc", &text.release_notes)] {
        if let Some(v) = v {
            body.insert(key.into(), Value::String(v.clone()));
        }
    }
    body
}

impl Meizu {
    pub fn new(v: Values) -> Self {
        Meizu {
            v,
            token: Mutex::new(None),
        }
    }

    fn token(&self, t: &dyn Transport) -> Result<String> {
        if let Some(tok) = self.token.lock().unwrap().clone() {
            return Ok(tok);
        }
        let req = Request::get(format!("{API}/open/api/v1/token"))
            .header("clientId", &self.v["client_id"])
            .header("clientSecret", &self.v["client_secret"]);
        let val = ok(&send(t, &req)?, "token").map_err(auth_failed)?;
        let Some(tok) = val["accessToken"].as_str().filter(|s| !s.is_empty()) else {
            return Err(StoreError::new(
                ErrorKind::AuthFailed,
                "token: no accessToken",
            ));
        };
        *self.token.lock().unwrap() = Some(tok.to_string());
        Ok(tok.to_string())
    }

    fn signed(&self, t: &dyn Transport, req: Request, uri: &str) -> Result<Request> {
        let tok = self.token(t)?;
        let ts = now_millis().to_string();
        let trace = gen_trace_id();
        let sig = sign(
            &self.v["client_id"],
            &self.v["client_secret"],
            &ts,
            &trace,
            uri,
        );
        Ok(req
            .header("traceId", &trace)
            .header("clientId", &self.v["client_id"])
            .header("timestamp", &ts)
            .header("accessToken", &tok)
            .header("sign", &sig))
    }

    fn list_all(&self, t: &dyn Transport) -> Result<Vec<Value>> {
        let uri = "/open/api/v1/app/list";
        let mut out = vec![];
        for page in 0..MAX_PAGES {
            let start = page * PAGE_LIMIT;
            let req = self.signed(
                t,
                Request::get(format!("{API}{uri}"))
                    .query("start", &start.to_string())
                    .query("limit", &PAGE_LIMIT.to_string()),
                uri,
            )?;
            let val = ok(&send(t, &req)?, "app/list")?;
            let total = int_of(&val["total"]).unwrap_or(0).max(0) as usize;
            let arr = val["data"].as_array().cloned().unwrap_or_default();
            if arr.is_empty() {
                break;
            }
            out.extend(arr);
            if out.len() >= total || start + PAGE_LIMIT >= total {
                break;
            }
        }
        Ok(out)
    }

    fn find_app(&self, t: &dyn Transport, package: &str) -> Result<Value> {
        let apps = self.list_all(t)?;
        apps.into_iter()
            .find(|item| {
                str_of(&item["pkgName"])
                    .or_else(|| str_of(&item["packageName"]))
                    .as_deref()
                    == Some(package)
            })
            .ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, package))
    }

    fn fetch_detail(&self, t: &dyn Transport, ver_id: i64) -> Result<Value> {
        let uri = "/open/api/v1/app/detail";
        let req = self.signed(
            t,
            Request::get(format!("{API}{uri}")).query("verId", &ver_id.to_string()),
            uri,
        )?;
        ok(&send(t, &req)?, "app/detail")
    }

    fn upload_file(
        &self,
        t: &dyn Transport,
        uri: &str,
        path: &Path,
        mime: &str,
        what: &str,
    ) -> Result<String> {
        let req = self.signed(
            t,
            Request::post(format!("{API}{uri}")).multipart(vec![Part::file("file", path, mime)]),
            uri,
        )?;
        let val = ok(&send(t, &req)?, what)?;
        str_of(&val["destFileName"])
            .ok_or_else(|| StoreError::api("no_file", format!("{what}: no destFileName")))
    }

    fn detail_of(d: &Value) -> StoreDetail {
        let contact = str_of(&d["devContact"]);
        let (support_email, support_phone) = match contact {
            Some(c) if c.contains('@') => (Some(c), None),
            other => (None, other),
        };
        StoreDetail {
            icon_url: str_of(&d["icon"]),
            screenshots: split_csv_or_array(&d["screenShots"]),
            short_description: str_of(&d["recommendDesc"]),
            description: str_of(&d["appDescription"]),
            release_notes: str_of(&d["verDescription"]),
            privacy_url: str_of(&d["privacyPolicyUrl"]),
            icp_number: str_of(&d["softwareAuthorNum"]),
            icp_entity: str_of(&d["dwmc"]),
            developer_name: str_of(&d["authorName"]),
            support_email,
            support_phone,
            age_rating: str_of(&d["ageBracket"]),
            category: str_of(&d["categoryId"]),
            ..Default::default()
        }
    }
}

impl Adapter for Meizu {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let item = self.find_app(t, package)?;
        let ver_id = int_of(&item["verId"]).ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, package))?;
        let d = self.fetch_detail(t, ver_id)?;
        let status = int_of(&item["status"]).or_else(|| int_of(&d["status"]));
        // Set while an earlier change of the live app waits for review.
        let pending = int_of(&item["replaceStatus"]);
        let blocked = if pending.is_some() || matches!(status, Some(20 | 100)) {
            in_review()
        } else if status == Some(50) {
            None
        } else {
            not_on_sale()
        };
        Ok(Current {
            listing: Some([("zh-CN".to_string(), Text {
                name: str_of(&d["name"]),
                short_description: str_of(&d["recommendDesc"]),
                description: str_of(&d["appDescription"]),
                release_notes: str_of(&d["verDescription"]),
            })].into()),
            version: str_of(&d["versionName"]),
            snapshot: format!("{ver_id} {status:?} {pending:?}"),
            blocked,
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let mut c = vec![];
        if up.has_media() {
            c.push(PlannedCall::new("sync_media", "POST", format!("{API}/open/api/v1/app/image/upload")).param("count", usize::from(up.icon.is_some()) + up.screenshots.len()));
        }
        let mut s = PlannedCall::new("submit", "POST", format!("{API}/open/api/v1/app/saleapp/update"));
        for (k, v) in [("appName", &up.changed.name), ("recommendDesc", &up.changed.short_description), ("appDesc", &up.changed.description), ("verDesc", &up.changed.release_notes)] {
            if let Some(v) = v {
                s = s.param(k, v);
            }
        }
        c.push(s.param("packageUrl", "unchanged"));
        Ok(c)
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let item = self.find_app(t, package).map_err(at("check"))?;
        let ver_id = int_of(&item["verId"]).ok_or_else(|| ("check".to_string(), StoreError::new(ErrorKind::AppNotFound, package)))?;
        let cur = self.fetch_detail(t, ver_id).map_err(at("check"))?;
        let pkg_url = str_of(&cur["packageUrl"]).ok_or_else(|| ("check".to_string(), StoreError::api("no_package_url", "app/detail: no packageUrl")))?;
        let image = |mf: &crate::metadata::MediaFile| {
            let p = Path::new(&mf.path);
            self.upload_file(t, "/open/api/v1/app/image/upload", p, mime_for(p), "image/upload").map_err(at("sync_media"))
        };
        let icon = up.icon.as_ref().map(image).transpose()?;
        let shots = up.screenshots.iter().take(5).map(image).collect::<std::result::Result<Vec<_>, _>>()?;
        if up.has_media() {
            done.complete("sync_media")?;
        }
        let mut body = publish_body(&cur, &item, package, pkg_url, (icon, shots), &up.changed, Some(&up.privacy_url));
        // Exact Meizu API field spelling (`verisonId`, not `versionId`).
        body.insert("verisonId".into(), json!(ver_id));
        let uri = "/open/api/v1/app/saleapp/update";
        let req = self.signed(t, Request::post(format!("{API}{uri}")).json(Value::Object(body)), uri).map_err(at("submit"))?;
        let res = ok(&send(t, &req).map_err(at("submit"))?, "saleapp/update").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(str_of(&res["verId"]))
    }

    fn verify(&self, t: &dyn Transport) -> Result<Verified> {
        self.token(t)?;
        Ok(Verified::Online)
    }

    fn list_apps(&self, t: &dyn Transport) -> Result<Vec<ListedApp>> {
        let items = self.list_all(t)?;
        Ok(items
            .into_iter()
            .filter_map(|item| {
                let package = str_of(&item["pkgName"])
                    .or_else(|| str_of(&item["packageName"]))?;
                Some(ListedApp {
                    package,
                    name: str_of(&item["name"]),
                    app_id: str_of(&item["id"]),
                    ..Default::default()
                })
            })
            .collect())
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let item = self.find_app(t, package)?;
        let ver_id = int_of(&item["verId"]);
        let detail_val = match ver_id {
            Some(vid) => self.fetch_detail(t, vid).ok(),
            None => None,
        };
        let src = detail_val.as_ref().unwrap_or(&item);
        let status_code = int_of(&src["status"]).or_else(|| int_of(&item["status"]));
        let (raw_status, status) = match status_code {
            Some(code) => {
                let (zh, st) = map_status(code);
                (zh.to_string(), Some(st))
            }
            None => (String::new(), None),
        };
        let detail = detail_val.as_ref().map(Self::detail_of).filter(|d| !d.is_empty());
        Ok(RemoteState {
            app_id: str_of(&src["id"]).or_else(|| str_of(&item["id"])),
            app_name: str_of(&src["name"]).or_else(|| str_of(&item["name"])),
            version_name: str_of(&src["versionName"]).or_else(|| str_of(&item["versionName"])),
            version_code: None,
            status,
            raw_status,
            reason: None,
            detail,
            ..Default::default()
        })
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<Listing> {
        let item = self.find_app(t, package)?;
        let ver_id = int_of(&item["verId"])
            .ok_or_else(|| StoreError::new(ErrorKind::AppNotFound, package))?;
        let d = self.fetch_detail(t, ver_id)?;
        let mut out = Listing::new();
        out.insert(
            "zh-CN".into(),
            Text {
                name: str_of(&d["name"]),
                short_description: str_of(&d["recommendDesc"]),
                description: str_of(&d["appDescription"]),
                release_notes: str_of(&d["verDescription"]),
            },
        );
        Ok(out)
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let mut calls = vec![];
        if input.icon.is_some() || !input.screenshots.is_empty() {
            let mut media = PlannedCall::new(
                "sync_media",
                "POST",
                format!("{API}/open/api/v1/app/image/upload"),
            );
            if let Some(ic) = &input.icon {
                media = media.param("icon", ic.display().to_string());
            }
            if !input.screenshots.is_empty() {
                media = media.param(
                    "screenShots",
                    format!("upload {} screenshot(s)", input.screenshots.len().min(5)),
                );
            }
            calls.push(media);
        }
        calls.push(
            PlannedCall::new("upload", "POST", format!("{API}/open/api/v1/app/apk/upload"))
                .file(info),
        );
        let mut submit = PlannedCall::new(
            "submit",
            "POST",
            format!("{API}/open/api/v1/app/publish"),
        )
        .param("package", &info.package)
        .param("verDesc", &input.notes)
        .param(
            "note",
            "rejected versions automatically resubmit via /open/api/v1/app/failapp/update",
        );
        if let Some(vn) = &info.version_name {
            submit = submit.param("versionName", vn);
        }
        calls.push(submit);
        Ok(calls)
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let item = self.find_app(t, &info.package).map_err(at("check"))?;
        let ver_id = int_of(&item["verId"]).ok_or_else(|| {
            (
                "check".into(),
                StoreError::new(ErrorKind::AppNotFound, info.package.clone()),
            )
        })?;
        let cur = self.fetch_detail(t, ver_id).map_err(at("check"))?;

        // Upload updated icon / screenshots when requested.
        let mut new_icon: Option<String> = None;
        let mut new_shots: Vec<String> = vec![];
        if input.icon.is_some() || !input.screenshots.is_empty() {
            if let Some(ic) = &input.icon {
                new_icon = Some(
                    self.upload_file(
                        t,
                        "/open/api/v1/app/image/upload",
                        ic,
                        mime_for(ic),
                        "image/upload",
                    )
                    .map_err(at("sync_media"))?,
                );
            }
            for sc in input.screenshots.iter().take(5) {
                new_shots.push(
                    self.upload_file(
                        t,
                        "/open/api/v1/app/image/upload",
                        sc,
                        mime_for(sc),
                        "image/upload",
                    )
                    .map_err(at("sync_media"))?,
                );
            }
            if new_icon.is_some() || !new_shots.is_empty() {
                done.complete("sync_media")?;
            }
        }

        // Upload APK.
        let pkg_url = self
            .upload_file(
                t,
                "/open/api/v1/app/apk/upload",
                Path::new(&info.path),
                "application/vnd.android.package-archive",
                "apk/upload",
            )
            .map_err(at("upload"))?;
        done.complete("upload")?;

        let media = (new_icon, new_shots);
        let notes = Some(input.notes.trim().to_string()).filter(|s| !s.is_empty());
        let text = Text { release_notes: notes, ..Default::default() };
        let mut body = publish_body(&cur, &item, &info.package, pkg_url, media, &text, input.privacy_url.as_deref());

        let is_rejected =
            int_of(&cur["status"]).or_else(|| int_of(&item["status"])) == Some(30);
        let uri = if is_rejected {
            // Exact Meizu API field spelling (`verisonId`, not `versionId`).
            body.insert("verisonId".into(), json!(ver_id));
            "/open/api/v1/app/failapp/update"
        } else {
            "/open/api/v1/app/publish"
        };
        let req = self
            .signed(
                t,
                Request::post(format!("{API}{uri}")).json(Value::Object(body)),
                uri,
            )
            .map_err(at("submit"))?;
        let res = ok(&send(t, &req).map_err(at("submit"))?, "submit").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(str_of(&res["verId"]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Body, MockTransport};

    fn header<'a>(req: &'a Request, name: &str) -> Option<&'a str> {
        req.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn sign_matches_spec() {
        let got = sign("cid1", "sec1", "1700000000000", "trace-1", "/open/api/v1/app/list");
        let mut h = Sha256::new();
        h.update(b"clientId=cid1&timestamp=1700000000000&traceId=trace-1&uri=/open/api/v1/app/list:sec1");
        assert_eq!(got, hex::encode(h.finalize()));
    }

    #[test]
    fn status_codes_map() {
        assert_eq!(map_status(20), ("待审核", Status::InReview));
        assert_eq!(map_status(30), ("审核不通过", Status::Rejected));
        assert_eq!(map_status(50), ("已上架", Status::Live));
        assert_eq!(map_status(70), ("已下架", Status::Withdrawn));
        assert_eq!(map_status(100), ("审核中", Status::InReview));
    }

    #[test]
    fn list_apps_paginates() {
        let v = testutil::vault("meizu", &[("client_id", "cid"), ("client_secret", "msecret-1")]);
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/open/api/v1/token") {
                assert_eq!(header(req, "clientId"), Some("cid"));
                assert_eq!(header(req, "clientSecret"), Some("msecret-1"));
                r#"{"code":200,"msg":"","value":{"accessToken":"tok1","exprireTime":7200}}"#
            } else if req.url.ends_with("/open/api/v1/app/list") {
                let ts = header(req, "timestamp").unwrap();
                let tr = header(req, "traceId").unwrap();
                let sig = header(req, "sign").unwrap();
                assert_eq!(header(req, "accessToken"), Some("tok1"));
                assert_eq!(sign("cid", "msecret-1", ts, tr, "/open/api/v1/app/list"), sig);
                if req.param("start") == Some("0") {
                    let page1: Vec<Value> = (0..10)
                        .map(|i| json!({"id": 100 + i, "verId": 200 + i, "pkgName": format!("com.ex.a{i}"), "name": format!("App {i}"), "status": 50}))
                        .collect();
                    return MockTransport::ok(&json!({"code":200,"msg":"","value":{"total":11,"data":page1}}).to_string());
                }
                r#"{"code":200,"msg":"","value":{"total":11,"data":[{"id":110,"verId":210,"pkgName":"com.ex.a10","name":"App 10","status":50}]}}"#
            } else {
                panic!("{}", req.url)
            })
        });
        let apps = list_apps(&v, &t, "meizu").unwrap();
        assert_eq!(apps.len(), 11);
        assert_eq!(apps[0].package, "com.ex.a0");
        assert_eq!(apps[10].package, "com.ex.a10");
        assert_eq!(apps[10].app_id.as_deref(), Some("110"));
    }

    #[test]
    fn query_and_get_listing() {
        let v = testutil::vault("meizu", &[("client_id", "cid"), ("client_secret", "msecret-2")]);
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/token") {
                r#"{"code":200,"msg":"","value":{"accessToken":"tok2"}}"#
            } else if req.url.ends_with("/app/list") {
                r#"{"code":200,"msg":"","value":{"total":1,"data":[{"id":88,"verId":999,"pkgName":"com.ex.demo","name":"示例","versionName":"2.1.0","status":50}]}}"#
            } else if req.url.ends_with("/app/detail") {
                assert_eq!(req.param("verId"), Some("999"));
                r#"{"code":200,"msg":"","value":{"id":88,"verId":999,"status":50,"name":"示例","versionName":"2.1.0","packageName":"com.ex.demo","recommendDesc":"一句话","appDescription":"长介绍","verDescription":"修复问题","privacyPolicyUrl":"https://developer.meizu.com","icon":"icon_1.png","screenShots":["shot_1.png"],"softwareAuthorNum":"京ICP备1号","dwmc":"示例公司","authorName":"示例开发","devContact":"dev@example.com"}}"#
            } else {
                panic!("{}", req.url)
            })
        });
        let st = query(&v, &t, "meizu", "com.ex.demo").unwrap();
        assert_eq!(st.status, Some(Status::Live));
        assert_eq!(st.raw_status, "已上架");
        assert_eq!(st.version_name.as_deref(), Some("2.1.0"));
        let d = st.detail.unwrap();
        assert_eq!(d.support_email.as_deref(), Some("dev@example.com"));
        assert_eq!(d.icp_number.as_deref(), Some("京ICP备1号"));

        let listing = get_listing(&v, &t, "meizu", "com.ex.demo").unwrap();
        assert_eq!(listing["zh-CN"].short_description.as_deref(), Some("一句话"));
        assert_eq!(listing["zh-CN"].description.as_deref(), Some("长介绍"));
    }

    #[test]
    fn release_publishes_new_version_with_media() {
        let v = testutil::vault("meizu", &[("client_id", "cid"), ("client_secret", "msecret-3")]);
        let info = testutil::package("m.apk", "com.ex.demo", 210);
        let mut input = testutil::input("meizu", "新版特性");
        input.icon = Some(std::path::PathBuf::from(&info.path));
        input.screenshots = vec![std::path::PathBuf::from(&info.path)];
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/token") {
                r#"{"code":200,"msg":"","value":{"accessToken":"tok3"}}"#
            } else if req.url.ends_with("/app/list") {
                r#"{"code":200,"msg":"","value":{"total":1,"data":[{"id":88,"verId":999,"pkgName":"com.ex.demo","name":"示例","status":50}]}}"#
            } else if req.url.ends_with("/app/detail") {
                r#"{"code":200,"msg":"","value":{"id":88,"verId":999,"status":50,"name":"示例","appDescription":"长介绍","categoryId":12,"certificates":"c1.png,c2.png","qualifcation":"q1.png"}}"#
            } else if req.url.ends_with("/app/image/upload") {
                r#"{"code":200,"msg":"","value":{"destFileName":"img_dest.png"}}"#
            } else if req.url.ends_with("/app/apk/upload") {
                r#"{"code":200,"msg":"","value":{"destFileName":"apk_dest.apk"}}"#
            } else if req.url.ends_with("/app/publish") {
                let Body::Json(j) = &req.body else { panic!("expected json") };
                assert_eq!(j["packageUrl"], "apk_dest.apk");
                assert_eq!(j["icon"], "img_dest.png");
                assert_eq!(j["screenShots"], json!(["img_dest.png"]));
                assert_eq!(j["certificates"], json!(["c1.png", "c2.png"]));
                assert_eq!(j["qualifcation"], "q1.png");
                assert_eq!(j["catid"], 12);
                assert_eq!(j["verDesc"], "新版特性");
                assert!(j.get("verisonId").is_none());
                r#"{"code":200,"msg":"","value":{"verId":1001}}"#
            } else {
                panic!("{}", req.url)
            })
        });
        let mut done = vec![];
        let reference = release(&v, &t, "meizu", &info, &input, &mut done).unwrap();
        t.lose_final_reply(|wire,progress|release(&v, wire, "meizu", &info, &input, progress));
        assert_eq!(done, ["sync_media", "upload", "submit"]);
        assert_eq!(reference.as_deref(), Some("1001"));
    }

    #[test]
    fn release_resubmits_rejected_version_via_failapp_update() {
        let v = testutil::vault("meizu", &[("client_id", "cid"), ("client_secret", "msecret-4")]);
        let info = testutil::package("m2.apk", "com.ex.demo", 211);
        let input = testutil::input("meizu", "修复拒审问题");
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.ends_with("/token") {
                r#"{"code":200,"msg":"","value":{"accessToken":"tok4"}}"#
            } else if req.url.ends_with("/app/list") {
                r#"{"code":200,"msg":"","value":{"total":1,"data":[{"id":88,"verId":777,"pkgName":"com.ex.demo","name":"示例","status":30}]}}"#
            } else if req.url.ends_with("/app/detail") {
                r#"{"code":200,"msg":"","value":{"id":88,"verId":777,"status":30,"name":"示例","appDescription":"长介绍","categoryId":5,"certificates":"cert_a.png"}}"#
            } else if req.url.ends_with("/app/apk/upload") {
                r#"{"code":200,"msg":"","value":{"destFileName":"apk_fix.apk"}}"#
            } else if req.url.ends_with("/app/failapp/update") {
                let Body::Json(j) = &req.body else { panic!("expected json") };
                assert_eq!(j["verisonId"], 777);
                assert_eq!(j["packageUrl"], "apk_fix.apk");
                assert_eq!(j["certificates"], json!(["cert_a.png"]));
                r#"{"code":200,"msg":"","value":{"verId":777}}"#
            } else {
                panic!("{}", req.url)
            })
        });
        let mut done = vec![];
        let reference = release(&v, &t, "meizu", &info, &input, &mut done).unwrap();
        assert_eq!(done, ["upload", "submit"]);
        assert_eq!(reference.as_deref(), Some("777"));
    }
}
