//! "Listing only" updates: change the text, icon or screenshots of an app
//! that is already on sale and send that for review, with no new version.
//!
//! `metadata` writes into a store's draft and stops there. This goes all the
//! way: [`plan`] reads the store and returns what would change with a
//! confirmation code; [`execute`] checks again, writes everything and submits
//! once. A pending new version is never sent along: the stores' current state
//! is checked first and the update is refused if one is in the way.

use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::adapters::{self, ErrorKind, StoreError};
use crate::apps::App;
use crate::creds::Vault;
use crate::http::Transport;
use crate::metadata::{self, Change, Listing, MediaAssets, MediaFile, Text, FIELDS};
use crate::release::PlannedCall;

/// Stores whose official API can update the listing of a live app and submit
/// it without a package. vivo and RuStore need an APK for every submission;
/// Apple needs a new version.
pub const SUPPORTED: [&str; 11] = [
    "huawei_harmony",
    "huawei_android",
    "appgallery_global",
    "honor",
    "xiaomi",
    "oppo",
    "meizu",
    "google_play",
    "samsung",
    "amazon",
    "microsoft",
];

/// The stores above that only take text here.
const TEXT_ONLY: [&str; 2] = ["amazon", "microsoft"];
/// Stores with one Chinese listing and no language choice.
const CHINESE_ONLY: [&str; 3] = ["xiaomi", "oppo", "meizu"];

pub fn supports(store: &str) -> bool {
    SUPPORTED.contains(&store)
}

pub fn supports_media(store: &str) -> bool {
    supports(store) && !TEXT_ONLY.contains(&store)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Msg {
    pub zh: String,
    pub en: String,
}

impl Msg {
    pub fn new(zh: impl Into<String>, en: impl Into<String>) -> Self {
        Msg { zh: zh.into(), en: en.into() }
    }
}

/// What the developer wants to change. Empty text fields stay as they are.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Request {
    pub lang: String,
    #[serde(default)]
    pub text: Text,
    #[serde(default)]
    pub icon: bool,
    #[serde(default)]
    pub screenshots: bool,
    /// Google Play can only be read by opening a temporary edit.
    #[serde(default)]
    pub allow_google_edit: bool,
}

/// What a store reports before an update.
#[derive(Debug, Default)]
pub(crate) struct Current {
    /// `None` when the store's API can't return the text.
    pub listing: Option<Listing>,
    pub version: Option<String>,
    /// Anything else that must not change between preview and submit.
    pub snapshot: String,
    /// Why an update can't be sent now.
    pub blocked: Option<Msg>,
}

/// What an adapter sends.
#[derive(Debug, Default)]
pub(crate) struct Update {
    /// The language as the store spells it.
    pub lang: String,
    /// The store's text with the changes applied.
    pub full: Text,
    /// Only the changed fields.
    pub changed: Text,
    pub icon: Option<MediaFile>,
    pub screenshots: Vec<MediaFile>,
    pub privacy_url: String,
}

impl Update {
    pub fn has_text(&self) -> bool {
        self.changed != Text::default()
    }
    pub fn has_media(&self) -> bool {
        self.icon.is_some() || !self.screenshots.is_empty()
    }
    pub fn listing(&self) -> Listing {
        Listing::from([(self.lang.clone(), self.full.clone())])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub store: String,
    pub lang: String,
    /// The version on sale, which stays as it is.
    pub version: Option<String>,
    pub changes: Vec<Change>,
    /// False when the store's API can't show its current text.
    pub remote_known: bool,
    pub problems: Vec<Msg>,
    pub notes: Vec<Msg>,
    pub calls: Vec<PlannedCall>,
    pub preview_icon: Option<MediaFile>,
    pub preview_screenshots: Vec<MediaFile>,
    /// Empty when there's nothing to send or something blocks it.
    pub confirm: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    pub store: String,
    pub ok: bool,
    pub done: Vec<String>,
    pub failed_step: Option<String>,
    pub error: Option<StoreError>,
    /// The submission may have arrived even though no answer did.
    pub uncertain: bool,
    pub reference: Option<String>,
}

fn local(e: impl Into<String>) -> StoreError {
    StoreError::new(ErrorKind::Local, e)
}

fn target<'a>(app: &'a App, store: &str) -> Result<&'a str, StoreError> {
    if store == "amazon" {
        return app.store_app_id(store).ok_or_else(|| StoreError::new(ErrorKind::NoPackage, "Amazon App ID"));
    }
    app.package_for(store).ok_or_else(|| StoreError::new(ErrorKind::NoPackage, store.to_string()))
}

/// Google Play has no standalone release notes and OPPO's listing call has no
/// name field.
fn field_supported(store: &str, field: &str) -> bool {
    !matches!((store, field), ("google_play", "release_notes") | ("oppo", "name"))
}

fn field_name(f: &str) -> (&'static str, &'static str) {
    match f {
        "name" => ("应用名称", "app name"),
        "short_description" => ("一句话简介", "short description"),
        "description" => ("应用描述", "description"),
        _ => ("更新说明", "release notes"),
    }
}

/// Documented length limits: (minimum, maximum) characters.
fn limits(store: &str, field: &str) -> Option<(usize, usize)> {
    Some(match (store, field) {
        ("google_play", "name") => (1, 30),
        ("google_play", "description") => (1, 4000),
        ("huawei_harmony", "name") => (1, 64),
        ("huawei_harmony", "description") => (1, 8000),
        ("huawei_harmony", "release_notes") => (1, 1000),
        ("oppo", "description") => (20, usize::MAX),
        ("oppo", "release_notes") => (5, usize::MAX),
        _ => return None,
    })
}

fn text_problems(store: &str, full: &Text, changes: &[Change]) -> Vec<Msg> {
    let mut out = vec![];
    for c in changes {
        let v = c.local.as_deref().unwrap_or("");
        let (zh, en) = field_name(&c.field);
        if c.field == "short_description" {
            for r in crate::precheck::check_short_description(v, Some(&[store.to_string()])) {
                if r.level == crate::precheck::Level::Fail {
                    out.push(Msg::new(format!("{zh}：{}", r.message_zh), format!("{en}: {}", r.message_en)));
                }
            }
        }
        if let Some((min, max)) = limits(store, &c.field) {
            let n = v.trim().chars().count();
            if n > max {
                out.push(Msg::new(format!("{zh}：{n} 字，超过 {max} 字"), format!("{en}: {n} characters, over the {max} limit")));
            } else if n < min {
                out.push(Msg::new(format!("{zh}：{n} 字，少于 {min} 字"), format!("{en}: {n} characters, under the {min} minimum")));
            }
        }
    }
    if store == "huawei_harmony" && !changes.is_empty() {
        let v: Vec<&str> = [&full.name, &full.short_description, &full.description].into_iter().flatten().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        if (1..v.len()).any(|i| v[..i].contains(&v[i])) {
            out.push(Msg::new("鸿蒙要求应用名称、简介、描述不能相同", "HarmonyOS needs the name, short description and description to differ"));
        }
    }
    out
}

fn notes(store: &str, media: bool) -> Vec<Msg> {
    let mut n = vec![];
    let mut add = |zh: &str, en: &str| n.push(Msg::new(zh, en));
    match store {
        "huawei_harmony" => {
            add("华为文档没有写明不带安装包能否提交，第一次用请留意提交结果", "Huawei's docs don't say whether a submission without a package is accepted; check the first result");
            if media {
                add("图标要和安装包里的图标一致；截图只更新手机（没有手机时更新第一种设备）", "The icon must match the one in the package; screenshots are set for phones (or the first device type)");
            }
        }
        "xiaomi" => {
            add("小米接口读不到线上文案，无法显示修改前的内容", "Xiaomi's API doesn't return the live text, so the current text can't be shown");
            add("小米文档把图标列为必填，只改文案被拒时请勾选图标再试", "Xiaomi's docs list the icon as required; include it if a text-only update is refused");
        }
        "amazon" => add("亚马逊要先创建编辑才能读到文案，预览不显示修改前的内容", "Amazon only shows its text inside an edit, so the current text isn't shown in the preview"),
        "google_play" => add("Play 管理中心里其他还没送审的改动可能会一起送审", "Other unsent changes in Play Console may be sent for review together"),
        "samsung" => add("三星文档没有写明不带安装包能否提交，第一次用请留意提交结果", "Samsung's docs don't say whether a submission without a binary is accepted; check the first result"),
        "microsoft" => add("沿用上次发布的安装包，新建一次提交", "A new submission is created with the packages of the last one"),
        _ => {}
    }
    n
}

struct Prepared {
    plan: Plan,
    update: Update,
    /// The chosen originals, to record as synced.
    icon: Option<MediaFile>,
    screenshots: Vec<MediaFile>,
}

fn prepare(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, dir: &Path, req: &Request) -> Result<Prepared, StoreError> {
    if !supports(store) {
        return Err(StoreError::new(ErrorKind::Unsupported, format!("{store} can't update its listing without a new version")));
    }
    if !crate::release::valid_locale(&req.lang) {
        return Err(local("Invalid listing language"));
    }
    if store == "google_play" && !req.allow_google_edit {
        return Err(local("Google Play requires a temporary edit that may invalidate an open edit. Confirm with --allow-google-edit."));
    }
    let pkg = target(app, store)?;
    let mut problems = vec![];
    let mut wanted = Text::default();
    let mut notes = notes(store, req.icon || req.screenshots);
    for f in FIELDS {
        let Some(v) = req.text.get(f).map(|s| s.trim()).filter(|s| !s.is_empty()) else { continue };
        if field_supported(store, f) {
            *wanted.slot(f).expect("known field") = Some(v.to_string());
        } else {
            let (zh, en) = field_name(f);
            notes.push(Msg::new(format!("这个商店不能单独修改{zh}，不会发送"), format!("This store can't change the {en} on its own; it won't be sent")));
        }
    }

    let (mut icon, mut shots) = (None, vec![]);
    if req.icon || req.screenshots {
        if supports_media(store) {
            let assets = metadata::load_media(dir, false);
            if req.icon {
                icon = assets.icon;
                if icon.is_none() {
                    problems.push(Msg::new("本地还没有图标", "No local icon yet"));
                }
            }
            if req.screenshots {
                shots = assets.screenshots;
                if shots.is_empty() {
                    problems.push(Msg::new("本地还没有截图", "No local screenshots yet"));
                }
            }
            let chosen = MediaAssets { dir: String::new(), icon: icon.clone(), screenshots: shots.clone() };
            for c in metadata::check_media(&chosen, &[store.to_string()]) {
                problems.extend(c.issues_zh.into_iter().zip(c.issues_en).map(|(z, e)| Msg::new(z, e)));
                notes.extend(c.warnings_zh.into_iter().zip(c.warnings_en).map(|(z, e)| Msg::new(z, e)));
            }
        } else {
            notes.push(Msg::new("这个商店暂时只能改文案，图标和截图不会发送", "Only text can be updated here; the icon and screenshots won't be sent"));
        }
    }

    let cur = adapters::update_state(vault, t, store, pkg)?;
    let mut lang = req.lang.clone();
    let mut remote = Text::default();
    let has_text = wanted != Text::default();
    if CHINESE_ONLY.contains(&store) {
        if has_text && lang != "zh-CN" {
            problems.push(Msg::new("这个商店只有简体中文资料，请把语言选成 zh-CN", "This store only has a Simplified Chinese listing; choose zh-CN"));
        }
        lang = "zh-CN".into();
    }
    if let Some(l) = &cur.listing {
        // Spelling differs between stores (`en-us`, `en-US`).
        match l.iter().find(|(k, _)| k.eq_ignore_ascii_case(&lang)) {
            Some((k, v)) => {
                lang = k.clone();
                remote = v.clone();
            }
            None if has_text || !matches!(store, "samsung" | "oppo" | "meizu") => {
                let have = l.keys().cloned().collect::<Vec<_>>().join(", ");
                problems.push(Msg::new(
                    format!("商店里没有可以修改的 {lang} 资料（现有：{have}）"),
                    format!("The store has no {lang} listing to change (available: {have})"),
                ));
            }
            None => {}
        }
    }
    let changes = metadata::diff(&Listing::from([(lang.clone(), wanted)]), &Listing::from([(lang.clone(), remote.clone())]));
    let (mut full, mut changed) = (remote, Text::default());
    for c in &changes {
        *full.slot(&c.field).expect("known field") = c.local.clone();
        *changed.slot(&c.field).expect("known field") = c.local.clone();
    }
    problems.extend(text_problems(store, &full, &changes));
    let privacy_url = app.privacy_url.trim().to_string();
    if store == "xiaomi" && privacy_url.is_empty() {
        problems.push(Msg::new("小米要求隐私政策链接，请先在应用信息里填写", "Xiaomi needs a privacy policy URL; add it to the app first"));
    }
    problems.extend(cur.blocked.clone());

    let (mut up_icon, mut up_shots) = (None, vec![]);
    if problems.is_empty() {
        (up_icon, up_shots) = metadata::prepare_media_for_store(dir, store, icon.as_ref(), &shots)?;
    }
    let update = Update { lang: lang.clone(), full, changed, icon: up_icon, screenshots: up_shots, privacy_url };
    let sendable = problems.is_empty() && (update.has_text() || update.has_media());
    let (mut calls, mut confirm) = (vec![], String::new());
    if sendable {
        calls = adapters::update_calls(vault, store, &update)?;
        let sha = |m: &MediaFile| m.sha256.clone();
        let mut h = Sha256::new();
        h.update(crate::release::target(vault, app, store).map_err(local)?);
        h.update(
            serde_json::to_vec(&(
                "listing-update",
                &lang,
                &changes,
                &cur.listing,
                &cur.snapshot,
                &update.privacy_url,
                icon.as_ref().map(sha),
                shots.iter().map(sha).collect::<Vec<_>>(),
            ))
            .expect("plain fields"),
        );
        confirm = hex::encode(&h.finalize()[..16]);
    }
    let plan = Plan {
        store: store.into(),
        lang,
        version: cur.version,
        changes,
        remote_known: cur.listing.is_some(),
        problems,
        notes,
        calls,
        preview_icon: update.icon.clone(),
        preview_screenshots: update.screenshots.clone(),
        confirm,
    };
    Ok(Prepared { plan, update, icon, screenshots: shots })
}

/// Reads the store and lists what an update would change. On Google Play this
/// opens and discards a temporary edit; nothing else is written.
pub fn plan(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, dir: &Path, req: &Request) -> Result<Plan, StoreError> {
    let mut plan = prepare(vault, t, app, store, dir, req)?.plan;
    for m in plan.preview_icon.iter_mut().chain(&mut plan.preview_screenshots) {
        metadata::attach_preview(m);
    }
    Ok(plan)
}

/// Writes the update and submits it for review, if `confirm` still matches
/// the store and the local files. Nothing is retried.
pub fn execute(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, dir: &Path, req: &Request, confirm: &str) -> Result<Outcome, StoreError> {
    let _lease = crate::private::lock(&dir.join(format!(".listing-update-{}.lock", if supports(store) { store } else { "none" })), false).map_err(local)?;
    let p = prepare(vault, t, app, store, dir, req)?;
    if confirm.is_empty() || confirm != p.plan.confirm {
        return Err(local("the text, images or the store's state changed since the preview; preview again"));
    }
    let mut done: Vec<String> = vec![];
    let r = adapters::update_listing(vault, t, store, target(app, store)?, &p.update, &mut done);
    Ok(match r {
        Ok(reference) => {
            if p.update.has_media() {
                metadata::record_media_sync(dir, store, &p.plan.lang, p.icon.as_ref(), &p.screenshots);
            }
            Outcome { store: store.into(), ok: true, done, failed_step: None, error: None, uncertain: false, reference }
        }
        Err((step, e)) => Outcome {
            store: store.into(),
            ok: false,
            done,
            uncertain: step == "submit" && (e.kind == ErrorKind::Network || e.detail.contains("(invalid JSON)")),
            failed_step: Some(step),
            error: Some(e),
            reference: None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;
    use crate::http::{Body, Method, MockTransport, Request as Http, Response};
    use serde_json::{json, Value};

    const PKG: &str = "com.example.app";
    const DESC: &str = "这是一段足够长的新应用描述，说明它能做什么，适合什么样的人使用。";

    fn vault() -> MemoryVault {
        let d = std::env::temp_dir().join(format!("apprecch-listing-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let pem = crate::adapters::jwt::tests::test_rsa_pem();
        static KEYS: std::sync::Once = std::sync::Once::new();
        KEYS.call_once(|| {
            std::fs::write(d.join("samsung.pem"), &pem).unwrap();
            std::fs::write(d.join("play.json"), json!({"client_email": "p@example.com", "private_key": pem, "token_uri": "https://oauth2.googleapis.com/token"}).to_string()).unwrap();
        });
        let (sam, play) = (d.join("samsung.pem").display().to_string(), d.join("play.json").display().to_string());
        let cert = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-cert.pem");
        let id = [("client_id", "cid"), ("client_secret", "s3cret-value")];
        let v = MemoryVault::default();
        for (set, pairs) in [
            ("huawei", id.to_vec()),
            ("huawei_global", [&id[..], &[("site", "dre")]].concat()),
            ("honor", id.to_vec()),
            ("oppo", id.to_vec()),
            ("meizu", id.to_vec()),
            ("amazon", id.to_vec()),
            ("microsoft", [&id[..], &[("tenant_id", "tid")]].concat()),
            ("xiaomi", vec![("email", "dev@example.com"), ("private_key", "pk"), ("cert_file", cert)]),
            ("google_play", vec![("key_file", play.as_str())]),
            ("samsung", vec![("service_account_id", "sa"), ("key_file", sam.as_str())]),
        ] {
            v.save(set, &pairs.iter().map(|(k, x)| (k.to_string(), x.to_string())).collect()).unwrap();
        }
        v
    }

    fn app() -> App {
        App {
            id: "app1".into(),
            name: "示例".into(),
            android_package: PKG.into(),
            harmony_bundle: PKG.into(),
            privacy_url: "https://example.com/privacy".into(),
            store_ids: [("amazon".to_string(), "amzn1.app".to_string()), ("microsoft".to_string(), "9NDEMO".to_string())].into(),
            ..Default::default()
        }
    }

    fn folder(shots: u32) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        if shots > 0 {
            let png = |w, h| {
                let mut b = std::io::Cursor::new(vec![]);
                image::DynamicImage::new_rgb8(w, h).write_to(&mut b, image::ImageFormat::Png).unwrap();
                b.into_inner()
            };
            metadata::set_icon_from_bytes(d.path(), &png(512, 512)).unwrap();
            let shot = png(1080, 1920);
            metadata::add_screenshots_from_bytes(d.path(), &(0..shots).map(|i| (format!("s{i}.png"), shot.clone())).collect::<Vec<_>>()).unwrap();
        }
        d
    }

    fn edit(lang: &str, media: bool) -> Request {
        Request {
            lang: lang.into(),
            text: Text { description: Some(DESC.into()), ..Default::default() },
            icon: media,
            screenshots: media,
            allow_google_edit: true,
        }
    }

    fn ok(v: Value) -> Response {
        MockTransport::ok(&v.to_string())
    }

    fn body(r: &Http) -> Value {
        match &r.body {
            Body::Json(v) => v.clone(),
            _ => Value::Null,
        }
    }

    /// Requests that could change something, as `METHOD path`.
    fn writes(t: &MockTransport) -> Vec<String> {
        t.requests.lock().unwrap().iter()
            .filter(|r| r.method != Method::Get)
            .filter(|r| !["token", "accessToken", "dev/query"].iter().any(|s| r.url.ends_with(s)))
            .map(|r| format!("{:?} {}", r.method, r.url.rsplit('/').next().unwrap()).to_uppercase())
            .collect()
    }

    fn find(t: &MockTransport, end: &str) -> Http {
        t.requests.lock().unwrap().iter().rev().find(|r| r.url.ends_with(end) && r.method != Method::Get).unwrap_or_else(|| panic!("{end} not called")).clone()
    }

    /// Previews, then sends; returns what the send wrote.
    fn send(store: &str, req: &Request, dir: &Path, t: &MockTransport) -> (Plan, Outcome, Vec<String>) {
        let v = vault();
        let p = plan(&v, t, &app(), store, dir, req).unwrap();
        assert_eq!(p.problems, [], "{store}");
        assert!(!p.confirm.is_empty());
        if store != "google_play" {
            assert!(writes(t).is_empty(), "{store} preview wrote {:?}", writes(t));
        }
        t.requests.lock().unwrap().clear();
        let o = execute(&v, t, &app(), store, dir, req, &p.confirm).unwrap();
        (p, o, writes(t))
    }

    fn blocked(store: &str, req: &Request, t: &MockTransport) -> Vec<Msg> {
        let d = folder(0);
        let p = plan(&vault(), t, &app(), store, d.path(), req).unwrap();
        assert!(p.confirm.is_empty() && p.calls.is_empty(), "{store}");
        // Even a made-up code sends nothing.
        for code in ["", "0123"] {
            assert!(execute(&vault(), t, &app(), store, d.path(), req, code).is_err());
        }
        assert!(writes(t).iter().all(|w| w.contains("EDITS") || w.contains("DELETE")), "{store}: {:?}", writes(t));
        p.problems
    }

    // ---- Huawei ----

    fn huawei(state: i64, draft: i64) -> MockTransport {
        MockTransport::new(move |r| {
            if r.url.contains("obs.example") {
                return ok(json!({}));
            }
            ok(match r.url.rsplit('/').next().unwrap() {
                "token" => json!({"access_token": "tok"}),
                "appid-list" => json!({"ret": {"code": 0}, "appids": [{"key": "a", "value": "100"}]}),
                "app-info" => json!({"ret": {"code": 0},
                    "appInfo": {"releaseState": state, "versionCode": draft, "versionNumber": "2.0", "onShelfVersionCode": 10, "onShelfVersionNumber": "1.0", "deviceTypes": [{"deviceType": 5}, {"deviceType": 4}]},
                    "languages": [{"lang": "zh-CN", "appName": "示例", "briefInfo": "简介", "appDesc": "旧描述", "newFeatures": "修复"}]}),
                "for-obs" => json!({"ret": {"code": 0}, "urlInfo": {"url": "https://obs.example/put", "objectId": "obj", "headers": {}}}),
                _ => json!({"ret": {"code": 0}}),
            })
        })
    }

    #[test]
    fn huawei_android_writes_then_submits_without_a_package() {
        let (d, t) = (folder(3), huawei(0, 10));
        let (p, o, w) = send("huawei_android", &edit("zh-CN", true), d.path(), &t);
        assert_eq!((p.version.as_deref(), p.changes.len(), p.changes[0].remote.as_deref()), (Some("1.0"), 1, Some("旧描述")));
        assert!(o.ok, "{o:?}");
        assert_eq!(o.done, ["listing", "sync_media", "submit"]);
        assert_eq!(w.last().unwrap(), "POST APP-SUBMIT");
        assert_eq!(w.iter().filter(|x| x.contains("SUBMIT")).count(), 1);
        for r in t.requests.lock().unwrap().iter() {
            assert!(!r.url.contains("/v3/") && body(r)["fileType"] != 5, "no package is bound");
        }
        // The images count as synced for the release page.
        assert!(!metadata::diff_media_sync_for(d.path(), "huawei_android", "zh-CN").changed);
    }

    #[test]
    fn harmony_uses_v3_for_every_write() {
        let (d, t) = (folder(3), huawei(0, 10));
        let (p, o, _) = send("huawei_harmony", &edit("zh-CN", true), d.path(), &t);
        assert!(o.ok, "{o:?}");
        assert!(p.calls.iter().filter(|c| c.endpoint.contains("app-")).all(|c| c.endpoint.contains("/v3/")));
        for end in ["app-language-info", "app-file-info", "app-submit"] {
            assert!(find(&t, end).url.contains("/publish/v3/"), "{end}");
        }
        let text = find(&t, "app-language-info");
        assert_eq!((text.param("releaseType"), text.param("releasePhase")), (Some("1"), Some("0")));
        let files = body(&find(&t, "app-file-info"));
        assert_eq!(files["appIconList"][0]["fileInfoList"].as_array().unwrap().len(), 2);
        let shots = &files["screenShotList"][0]["fileInfoList"];
        assert_eq!((&shots[0]["deviceType"], &shots[0]["showType"]), (&json!(4), &json!(0)));
        assert_eq!(shots[0]["objectIdList"].as_array().unwrap().len(), 3);
        assert_eq!(body(&find(&t, "app-submit"))["releaseType"], 1);
    }

    #[test]
    fn huawei_refuses_reviews_new_versions_and_unlisted_apps() {
        let r = edit("zh-CN", false);
        for (state, draft, why) in [(5, 10, "审核"), (3, 11, "审核"), (7, 11, "新版本草稿"), (8, 11, "新版本草稿"), (10, 10, "没有上架")] {
            let p = blocked("huawei_android", &r, &huawei(state, draft));
            assert!(p.len() == 1 && p[0].zh.contains(why), "{state}: {p:?}");
        }
        // A rejected listing-only update can be corrected and sent again.
        let d = folder(0);
        assert!(!plan(&vault(), &huawei(8, 10), &app(), "huawei_android", d.path(), &r).unwrap().confirm.is_empty());
    }

    #[test]
    fn unchanged_or_missing_content_has_nothing_to_confirm() {
        let d = folder(0);
        let p = |r: &Request| plan(&vault(), &huawei(0, 10), &app(), "huawei_android", d.path(), r).unwrap();
        let mut r = edit("zh-CN", false);
        r.text.description = Some(" 旧描述 ".into());
        r.text.name = Some("  ".into());
        let same = p(&r);
        assert!(same.confirm.is_empty() && same.changes.is_empty() && same.problems.is_empty());
        assert_eq!(p(&edit("zh-CN", true)).problems.len(), 2);
        assert!(p(&edit("fr-FR", false)).problems[0].zh.contains("zh-CN"));
        r.text.name = Some("简介".into());
        assert!(plan(&vault(), &huawei(0, 10), &app(), "huawei_harmony", d.path(), &r).unwrap().problems[0].zh.contains("不能相同"));
    }

    #[test]
    fn a_change_after_the_preview_stops_the_submission() {
        let (d, v, r) = (folder(3), vault(), edit("zh-CN", true));
        let p = plan(&v, &huawei(0, 10), &app(), "huawei_android", d.path(), &r).unwrap();
        let try_it = |t: &MockTransport, r: &Request| {
            assert!(execute(&v, t, &app(), "huawei_android", d.path(), r, &p.confirm).is_err());
            assert!(writes(t).is_empty());
        };
        try_it(&huawei(4, 10), &r);
        let mut other = r.clone();
        other.text.description = Some("别的描述".into());
        try_it(&huawei(0, 10), &other);
        metadata::remove_icon(d.path());
        try_it(&huawei(0, 10), &r);
    }

    #[test]
    fn a_lost_submit_reply_is_uncertain_and_never_retried() {
        let (d, v, r) = (folder(0), vault(), edit("zh-CN", false));
        let good = huawei(0, 10);
        let code = plan(&v, &good, &app(), "huawei_android", d.path(), &r).unwrap().confirm;
        let base = huawei(0, 10);
        let t = MockTransport::new(move |q| {
            if q.url.ends_with("app-submit") {
                return Response { status: 502, text: "bad gateway".into(), headers: vec![] };
            }
            crate::http::Transport::send(&base, q).unwrap()
        });
        let o = execute(&v, &t, &app(), "huawei_android", d.path(), &r, &code).unwrap();
        assert!(!o.ok && o.uncertain);
        assert_eq!((o.done, o.failed_step.as_deref()), (vec!["listing".to_string()], Some("submit")));
        assert_eq!(writes(&t).iter().filter(|w| w.contains("APP-SUBMIT")).count(), 1);
    }

    // ---- Honor ----

    fn honor(audit: i64, code: Value) -> MockTransport {
        MockTransport::new(move |r| {
            ok(match r.url.rsplit('/').next().unwrap() {
                "token" => json!({"access_token": "tok"}),
                "get-app-id" => json!({"code": 0, "data": [{"packageName": PKG, "appId": 7}]}),
                "get-app-detail" => json!({"code": 0, "data": {"releaseInfo": {"versionCode": 10, "versionName": "1.0"}, "languageInfo": [{"languageId": "zh-CN", "appName": "示例", "intro": "旧", "briefIntro": "简介"}]}}),
                "get-app-current-release" => json!({"code": 0, "data": {"auditResult": audit, "versionCode": code}}),
                "submit-audit" => json!({"code": 0, "data": 55}),
                _ => json!({"code": 0, "data": null}),
            })
        })
    }

    #[test]
    fn honor_updates_and_submits() {
        let (d, t) = (folder(0), honor(1, json!(10)));
        let (_, o, w) = send("honor", &edit("zh-CN", false), d.path(), &t);
        assert!(o.ok && o.reference.as_deref() == Some("55"));
        assert_eq!(w, ["POST UPDATE-LANGUAGE-INFO", "POST SUBMIT-AUDIT"]);
        let l = body(&find(&t, "update-language-info"));
        assert_eq!((&l["setAll"], &l["languageInfoList"][0]["intro"], &l["languageInfoList"][0]["appName"]), (&json!(0), &json!(DESC), &json!("示例")));
        for (a, c) in [(0, json!(10)), (4, json!(11)), (2, json!(11))] {
            assert_eq!(blocked("honor", &edit("zh-CN", false), &honor(a, c)).len(), 1);
        }
        // An unsent listing edit has no package.
        assert!(!plan(&vault(), &honor(4, json!("")), &app(), "honor", d.path(), &edit("zh-CN", false)).unwrap().confirm.is_empty());
    }

    // ---- Xiaomi ----

    fn xiaomi(allowed: bool) -> MockTransport {
        MockTransport::new(move |r| {
            ok(if r.url.ends_with("/dev/query") {
                json!({"result": 0, "updateVersion": true, "updateInfo": allowed, "packageInfo": {"appName": "示例", "versionName": "1.0", "versionCode": 10}})
            } else {
                json!({"result": 0})
            })
        })
    }

    #[test]
    fn xiaomi_sends_one_content_update_without_an_apk() {
        let (d, t) = (folder(0), xiaomi(true));
        let (p, o, w) = send("xiaomi", &edit("zh-CN", false), d.path(), &t);
        assert!(o.ok && !p.remote_known);
        assert_eq!(w, ["POST PUSH"]);
        let push = find(&t, "/dev/push");
        let data: Value = serde_json::from_str(push.param("RequestData").unwrap()).unwrap();
        assert_eq!(data["synchroType"], 2);
        assert_eq!(data["appInfo"], json!({"appName": "示例", "packageName": PKG, "privacyUrl": "https://example.com/privacy", "desc": DESC}));
        assert!(push.param("apk").is_none());
        assert!(blocked("xiaomi", &edit("zh-CN", false), &xiaomi(false))[0].zh.contains("updateInfo"));
        assert!(blocked("xiaomi", &edit("en-US", false), &xiaomi(true))[0].zh.contains("zh-CN"));
        let mut a = app();
        a.privacy_url.clear();
        assert!(plan(&vault(), &xiaomi(true), &a, "xiaomi", d.path(), &edit("zh-CN", false)).unwrap().problems[0].zh.contains("隐私"));
    }

    // ---- OPPO ----

    fn oppo(status: &'static str, drop: &'static str) -> MockTransport {
        MockTransport::new(move |r| {
            if r.url.contains("up.example") {
                return ok(json!({"errno": 0, "data": {"url": "https://cdn.example/new.png"}}));
            }
            ok(json!({"errno": 0, "data": match r.url.rsplit('/').next().unwrap() {
                "token" => json!({"access_token": "tok"}),
                "info" => {
                    let mut d = json!({"app_name": "示例", "version_code": "10", "version_name": "1.0", "audit_status_name": status, "summary": "简介",
                        "detail_desc": "旧", "update_desc": "修复若干问题", "privacy_source_url": "https://example.com/p", "icon_url": "https://cdn.example/i.png",
                        "pic_url": "https://cdn.example/1.png,https://cdn.example/2.png,https://cdn.example/3.png", "test_desc": "无需登录", "electronic_cert_url": "https://cdn.example/c.pdf",
                        "business_username": "张", "business_email": "b@example.com", "business_mobile": "1"});
                    d.as_object_mut().unwrap().remove(drop);
                    d
                }
                "get-upload-url" => json!({"upload_url": "https://up.example/x", "sign": "sg"}),
                _ => json!({"success": true}),
            }}))
        })
    }

    #[test]
    fn oppo_uses_the_listing_call_and_resends_the_rest() {
        let (d, t) = (folder(3), oppo("审核通过", ""));
        let mut r = edit("zh-CN", true);
        r.text.name = Some("新名字".into());
        let (p, o, w) = send("oppo", &r, d.path(), &t);
        assert!(o.ok, "{o:?}");
        assert!(p.notes.iter().any(|n| n.zh.contains("应用名称")) && p.changes.len() == 1);
        assert_eq!(w.last().unwrap(), "POST UPDM");
        let f = find(&t, "/app/updm");
        for (k, v) in [("version_code", "10"), ("summary", "简介"), ("detail_desc", DESC), ("copyright_url", "https://cdn.example/c.pdf"), ("icon_url", "https://cdn.example/new.png")] {
            assert_eq!(f.param(k), Some(v), "{k}");
        }
        assert_eq!(f.param("pic_url").unwrap().split(',').count(), 3);
        assert!(f.param("apk_url").is_none() && f.param("app_name").is_none());
        for s in ["审核中", "审核不通过", "已下架"] {
            assert_eq!(blocked("oppo", &edit("zh-CN", false), &oppo(s, "")).len(), 1, "{s}");
        }
        let mut short = edit("zh-CN", false);
        short.text.short_description = Some("带，标点".into());
        short.text.description = Some("太短".into());
        assert_eq!(blocked("oppo", &short, &oppo("审核通过", "")).len(), 2);
        // Required fields OPPO doesn't return stop it before any write.
        let t = oppo("审核通过", "business_email");
        let (_, o, w) = send("oppo", &r, d.path(), &t);
        assert!(!o.ok && o.error.unwrap().detail.contains("business_email") && w.is_empty());
    }

    // ---- Meizu ----

    fn meizu(status: i64, replace: Value) -> MockTransport {
        MockTransport::new(move |r| {
            ok(json!({"code": 200, "value": match r.url.rsplit('/').next().unwrap() {
                "token" => json!({"accessToken": "tok"}),
                "list" => json!({"total": 1, "data": [{"pkgName": PKG, "verId": 9, "status": status, "replaceStatus": replace}]}),
                "detail" => json!({"name": "示例", "status": status, "versionName": "1.0", "appDescription": "旧", "verDescription": "修复", "packageUrl": "/apk/a.apk", "icon": "/i.png", "screenShots": ["/1.png"], "certificates": "/c1,/c2", "categoryId": 1}),
                _ => json!({"verId": 9}),
            }}))
        })
    }

    #[test]
    fn meizu_keeps_the_package_on_sale() {
        let (d, t) = (folder(0), meizu(50, Value::Null));
        let (_, o, w) = send("meizu", &edit("zh-CN", false), d.path(), &t);
        assert!(o.ok);
        assert_eq!(w, ["POST UPDATE"]);
        let r = find(&t, "/app/saleapp/update");
        let b = body(&r);
        assert_eq!((&b["verisonId"], &b["packageUrl"], &b["appDesc"], &b["verDesc"]), (&json!(9), &json!("/apk/a.apk"), &json!(DESC), &json!("修复")));
        assert_eq!(b["certificates"], json!(["/c1", "/c2"]));
        for (s, rep) in [(50, json!(0)), (50, json!(1)), (20, Value::Null), (70, Value::Null)] {
            assert_eq!(blocked("meizu", &edit("zh-CN", false), &meizu(s, rep)).len(), 1);
        }
    }

    // ---- Google Play ----

    fn google(fail: &'static str) -> MockTransport {
        MockTransport::new(move |r| {
            if !fail.is_empty() && r.url.ends_with(fail) && r.method != Method::Get {
                return Response { status: 400, text: json!({"error": {"status": "BAD", "message": "no"}}).to_string(), headers: vec![] };
            }
            ok(if r.url.ends_with("/token") {
                json!({"access_token": "tok"})
            } else if r.url.ends_with("/releases") {
                json!({"releases": [{"releaseName": "1.0", "releaseLifecycleState": "RELEASE_LIFECYCLE_STATE_PUBLISHED", "activeArtifacts": [{"versionCode": 10}]}]})
            } else if r.url.ends_with("/edits") {
                json!({"id": "e1"})
            } else if r.url.ends_with("/listings") {
                json!({"listings": [{"language": "en-US", "title": "Demo", "shortDescription": "s", "fullDescription": "old"}]})
            } else {
                json!({})
            })
        })
    }

    #[test]
    fn google_uses_one_edit_and_drops_it_on_failure() {
        let (d, mut r) = (folder(2), edit("en-US", true));
        r.text.release_notes = Some("n".into());
        let t = google("");
        let (p, o, w) = send("google_play", &r, d.path(), &t);
        assert!(o.ok && p.changes.len() == 1, "{o:?}");
        assert_eq!(o.done, ["edit", "listing", "sync_media", "submit"]);
        // The re-check's own edit is discarded, then one edit carries it all.
        assert_eq!(w, ["POST EDITS", "DELETE E1", "POST EDITS", "PATCH EN-US", "POST ICON", "DELETE PHONESCREENSHOTS", "POST PHONESCREENSHOTS", "POST PHONESCREENSHOTS", "POST E1:COMMIT"]);
        assert_eq!(body(&find(&t, "/listings/en-US")), json!({"language": "en-US", "fullDescription": DESC}));
        let t = google("/icon");
        let (_, o, w) = send("google_play", &r, d.path(), &t);
        assert_eq!((o.failed_step.as_deref(), o.uncertain), (Some("sync_media"), false));
        assert_eq!(w.last().unwrap(), "DELETE E1");
        assert!(!w.iter().any(|x| x.contains("COMMIT")));
        r.allow_google_edit = false;
        let t = google("");
        assert!(plan(&vault(), &t, &app(), "google_play", d.path(), &r).is_err());
        assert!(t.requests.lock().unwrap().is_empty());
    }

    // ---- Samsung ----

    fn samsung(list_status: &'static str, draft: Option<(&'static str, i64)>) -> MockTransport {
        MockTransport::new(move |r| {
            let bin = |c: i64| json!([{"packageName": PKG, "versionCode": c, "versionName": "1.0"}]);
            ok(match r.url.rsplit('/').next().unwrap() {
                "accessToken" => json!({"ok": true, "createdItem": {"accessToken": "tok"}}),
                "contentList" => json!([{"contentId": "1", "contentStatus": list_status}]),
                "contentInfo" => {
                    let mut v = vec![json!({"contentId": "1", "contentStatus": list_status, "defaultLanguageCode": "ENG", "appTitle": "Demo", "longDescription": "old", "binaryList": bin(10)})];
                    if let Some((s, c)) = draft {
                        v.push(json!({"contentId": "1", "contentStatus": s, "binaryList": bin(c)}));
                    }
                    Value::Array(v)
                }
                "contentUpdate" => json!({"resultCode": "0000"}),
                "contentSubmit" => return Response { status: 204, text: String::new(), headers: vec![] },
                x => panic!("{x}"),
            })
        })
    }

    #[test]
    fn samsung_updates_the_default_language_and_accepts_an_empty_reply() {
        let (d, t) = (folder(0), samsung("FOR_SALE", Some(("REGISTERING", 10))));
        let (_, o, w) = send("samsung", &edit("en-US", false), d.path(), &t);
        assert!(o.ok, "{o:?}");
        assert_eq!(w, ["POST CONTENTUPDATE", "POST CONTENTSUBMIT"]);
        let b = body(&find(&t, "contentUpdate"));
        assert_eq!((&b["longDescription"], &b["appTitle"], &b["contentId"]), (&json!(DESC), &json!("Demo"), &json!("1")));
        let r = edit("en-US", false);
        assert!(blocked("samsung", &r, &samsung("FOR_SALE", Some(("REGISTERING", 11))))[0].zh.contains("新版本草稿"));
        assert!(blocked("samsung", &r, &samsung("FOR_SALE", Some(("READY_FOR_REVIEW", 11))))[0].zh.contains("审核"));
        assert_eq!(blocked("samsung", &r, &samsung("SUSPENDED", None)).len(), 1);
        assert!(blocked("samsung", &edit("zh-CN", false), &samsung("FOR_SALE", None))[0].zh.contains("en-US"));
    }

    // ---- Amazon ----

    fn amazon(open: bool, lang: &'static str) -> MockTransport {
        let made = std::sync::atomic::AtomicBool::new(open);
        MockTransport::new(move |r| {
            use std::sync::atomic::Ordering::SeqCst;
            if r.url.ends_with("/token") {
                return ok(json!({"access_token": "tok"}));
            }
            if r.url.ends_with("/edits") {
                if r.method == Method::Post {
                    made.store(true, SeqCst);
                }
                return if made.load(SeqCst) { MockTransport::ok_headers(r#"{"id":"e1"}"#, vec![("ETag", "tag-now")]) } else { MockTransport::ok("") };
            }
            if r.url.ends_with("/listings") {
                return ok(json!({"listings": {lang: {"title": "Demo"}}}));
            }
            if r.method == Method::Get {
                return MockTransport::ok_headers(r#"{"language":"en-US","title":"Demo","keywords":["a"],"fullDescription":"old"}"#, vec![("ETag", "tag-l")]);
            }
            ok(json!({}))
        })
    }

    #[test]
    fn amazon_only_commits_an_edit_it_created() {
        let d = folder(0);
        let t = amazon(false, "en-US");
        let (p, o, w) = send("amazon", &edit("en-US", true), d.path(), &t);
        assert!(o.ok, "{o:?}");
        assert!(p.notes.iter().any(|n| n.zh.contains("只能改文案")));
        assert_eq!(w, ["POST EDITS", "PUT EN-US", "POST COMMIT"]);
        let b = body(&find(&t, "/listings/en-US"));
        assert_eq!((&b["fullDescription"], &b["keywords"]), (&json!(DESC), &json!(["a"])));
        assert!(find(&t, "/commit").headers.contains(&("If-Match".into(), "tag-now".into())));
        assert!(blocked("amazon", &edit("en-US", false), &amazon(true, "en-US"))[0].zh.contains("打开的编辑"));
        let (_, o, w) = send("amazon", &edit("en-US", false), d.path(), &amazon(false, "fr-FR"));
        assert!(!o.ok);
        assert_eq!(w, ["POST EDITS", "DELETE E1"]);
    }

    // ---- Microsoft ----

    fn microsoft(pending: bool, put_ok: bool) -> MockTransport {
        MockTransport::new(move |r| {
            if r.url.ends_with("/token") {
                return ok(json!({"access_token": "tok"}));
            }
            if r.method == Method::Put && !put_ok {
                return Response { status: 400, text: json!({"code": "Bad", "message": "no"}).to_string(), headers: vec![] };
            }
            if r.url.contains("/applications?") {
                let mut a = json!({"id": "9NDEMO", "packageIdentityName": "Demo", "lastPublishedApplicationSubmission": {"id": "1"}});
                if pending {
                    a["pendingApplicationSubmission"] = json!({"id": "2"});
                }
                return ok(json!({"value": [a]}));
            }
            ok(json!({"id": "3", "applicationPackages": [{"fileName": "a.msix", "fileStatus": "Uploaded"}], "listings": {"en-us": {"baseListing": {"title": "Demo", "description": "old", "keywords": ["k"]}}}}))
        })
    }

    #[test]
    fn microsoft_reuses_the_published_package() {
        let (d, t) = (folder(0), microsoft(false, true));
        let (p, o, w) = send("microsoft", &edit("en-US", false), d.path(), &t);
        assert!(o.ok && p.changes[0].remote.as_deref() == Some("old"), "{o:?}");
        assert_eq!(w, ["POST SUBMISSIONS", "PUT 3", "POST COMMIT"]);
        let b = body(&find(&t, "/submissions/3"));
        assert_eq!(b["listings"]["en-us"]["baseListing"], json!({"title": "Demo", "description": DESC, "keywords": ["k"]}));
        assert_eq!(b["applicationPackages"][0]["fileStatus"], "Uploaded");
        assert_eq!(blocked("microsoft", &edit("en-US", false), &microsoft(true, true)).len(), 1);
        let (_, o, w) = send("microsoft", &edit("en-US", false), d.path(), &microsoft(false, false));
        assert_eq!(o.failed_step.as_deref(), Some("listing"));
        assert_eq!(w, ["POST SUBMISSIONS", "PUT 3", "DELETE 3"]);
    }

    #[test]
    fn stores_that_need_a_package_are_refused() {
        let d = folder(0);
        for s in ["vivo", "rustore", "app_store", "mac_app_store", "tencent", "onestore", "../x"] {
            let t = MockTransport::new(|_| MockTransport::ok("{}"));
            assert_eq!(plan(&vault(), &t, &app(), s, d.path(), &edit("zh-CN", false)).unwrap_err().kind, ErrorKind::Unsupported);
            assert!(execute(&vault(), &t, &app(), s, d.path(), &edit("zh-CN", false), "x").is_err());
            assert!(t.requests.lock().unwrap().is_empty());
        }
        assert_eq!(crate::store::all().iter().filter(|s| s.publishing.listing_update).count(), SUPPORTED.len());
    }
}
