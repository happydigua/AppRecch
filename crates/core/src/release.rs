//! Uploading a new version to a store and submitting it for review.
//!
//! Every release is two calls: [`plan`] reads the package, checks it
//! against the app and the store's current version (read-only queries
//! only), and lists every write call that would be made. [`execute`] makes
//! those calls, and only for the plan it is given back: the plan carries a
//! `confirm` code that changes if the package, notes or account change.
//!
//! A submission is never retried automatically: duplicate submissions can
//! trigger store risk controls. A failed step is reported with what was
//! already sent, and the same package can't be submitted again to the same
//! store within an hour unless the caller says so.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::adapters::{self, ErrorKind, StoreError};
use crate::apps::{App, ReviewInfo};
use crate::creds::Vault;
use crate::http::Transport;
use crate::package::{self, PackageInfo};

/// What a release sends to one store.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReleaseInput {
    pub store: String,
    pub package_path: PathBuf,
    #[serde(default)]
    pub store_app_id: Option<String>,
    /// What's new in this version (shown in the store).
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub notes_locale: String,
    #[serde(default)]
    pub media_locale: String,
    #[serde(default)]
    pub google_track: String,
    /// Unix time to go live after approval; `None` = as soon as approved.
    #[serde(default)]
    pub release_at: Option<u64>,
    /// Privacy policy URL (Xiaomi sends it with every version).
    #[serde(default)]
    pub privacy_url: Option<String>,
    /// App icon image (Xiaomi's docs list it for every push).
    #[serde(default)]
    pub icon: Option<PathBuf>,
    /// App screenshots (Xiaomi supports screenshot_1..screenshot_5 alongside APK in /dev/push).
    #[serde(default)]
    pub screenshots: Vec<PathBuf>,
    /// Auto-sync changed local icon/screenshots before submitting (Huawei/Honor) or attach with APK (Xiaomi).
    #[serde(default)]
    pub sync_media: bool,
    /// Optional test account & reviewer notes submitted to stores that support them.
    #[serde(default, skip_serializing)]
    pub review_info: ReviewInfo,
    /// Optional MIIT APP ICP filing number (auto-populated from App; written through to Honor & Samsung).
    #[serde(default)]
    pub icp_number: Option<String>,
    /// Optional MIIT ICP filing entity name (auto-populated from App; written through to Samsung).
    #[serde(default)]
    pub icp_entity: Option<String>,
}

impl PlannedCall {
    pub fn new(step: &str, method: &str, endpoint: impl Into<String>) -> Self {
        PlannedCall { step: step.into(), method: method.into(), endpoint: endpoint.into(), params: vec![], file: None }
    }
    pub fn param(mut self, k: &str, v: impl ToString) -> Self {
        self.params.push((k.into(), v.to_string()));
        self
    }
    pub fn file(mut self, info: &PackageInfo) -> Self {
        self.file = Some((info.file_name.clone(), info.size));
        self
    }
}

/// `2024-01-01T01:01:01+0800` in China time.
pub fn china_time(unix: u64) -> String {
    let t = unix as i64 + 8 * 3600;
    let (days, secs) = (t.div_euclid(86_400), t.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}+0800", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// Minute precision with a fixed offset. Preserve UTC+08:00 for legacy callers.
pub fn parse_time(s: &str) -> Option<u64> {
    let s = s.trim();
    if !s.is_ascii() || !matches!(s.len(), 10 | 16 | 17 | 22) {
        return None;
    }
    let date = s.get(..10)?;
    let valid_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if &date[4..5] != "-" || &date[7..8] != "-" || !valid_digits(&date[..4])
        || !valid_digits(&date[5..7]) || !valid_digits(&date[8..]) {
        return None;
    }
    let hhmm = |x: &str| -> Option<(i64, i64)> {
        if x.len() != 5 || &x[2..3] != ":" || !valid_digits(&x[..2]) || !valid_digits(&x[3..]) {
            return None;
        }
        Some((x[..2].parse().ok()?, x[3..].parse().ok()?))
    };
    let (h, mi) = if s.len() == 10 { (0, 0) } else {
        if !matches!(&s[10..11], "T" | " ") { return None; }
        hhmm(&s[11..16])?
    };
    let offset = match s.get(16..).unwrap_or("") {
        "" => 8 * 60,
        "Z" => 0,
        zone if zone.starts_with(['+', '-']) => {
            let (hours, minutes) = hhmm(&zone[1..])?;
            if minutes >= 60 || hours * 60 + minutes > 14 * 60 { return None; }
            (hours * 60 + minutes) * if zone.starts_with('-') { -1 } else { 1 }
        }
        _ => return None,
    };
    let d = date;
    let mut dp = d.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (dp.next()??, dp.next()??, dp.next()??);
    if dp.next().is_some()
        || !(1970..=9999).contains(&y) || !(0..24).contains(&h) || !(0..60).contains(&mi)
    {
        return None;
    }
    let last_day = match m {
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return None,
    };
    if !(1..=last_day).contains(&dd) {
        return None;
    }
    // Days from civil (Howard Hinnant).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let secs = days * 86400 + h * 3600 + (mi - offset) * 60;
    u64::try_from(secs).ok()
}

/// One write call a release would make. Secrets never appear here.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlannedCall {
    /// Short step id: `upload_url`, `upload`, `bind`, `notes`, `submit`, …
    pub step: String,
    pub method: String,
    /// Host and path, without query parameters.
    pub endpoint: String,
    /// Parameters that matter to the developer (package, version, notes…).
    pub params: Vec<(String, String)>,
    /// The file sent in this call, if any: name and size.
    pub file: Option<(String, u64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Check {
    pub severity: Severity,
    /// Stable id for translations: `package_mismatch`, `version_not_higher`, …
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub account_id: String,
    pub track: String,
    pub notes_locale: String,
    pub media_locale: String,
    pub store: String,
    pub app: String,
    pub package: Option<PackageInfo>,
    pub notes: String,
    pub release_at: Option<u64>,
    /// The store's current version, when the read-only query worked.
    pub live_version: Option<String>,
    pub live_version_code: Option<i64>,
    #[serde(default)]
    pub remote_status: Option<crate::Status>,
    pub checks: Vec<Check>,
    pub calls: Vec<PlannedCall>,
    /// Local media vs. last-synced state for this store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_diff: Option<crate::metadata::MediaDiff>,
    /// Pass this back to `execute`; empty when there are errors.
    pub confirm: String,
}

impl Plan {
    pub fn ok(&self) -> bool {
        !self.checks.iter().any(|c| c.severity == Severity::Error)
    }
}

/// What happened when a plan was executed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Outcome {
    pub store: String,
    pub ok: bool,
    /// Steps that completed, in order.
    pub done: Vec<String>,
    /// The step that failed and why.
    pub failed_step: Option<String>,
    pub error: Option<StoreError>,
    /// The store's own id for the submission, when it returns one.
    pub reference: Option<String>,
    pub at: u64,
}

impl ReleaseInput {
    pub fn track(&self)->&str{
        if self.store!="google_play" {""} else if self.google_track.is_empty() {"production"} else {&self.google_track}
    }
    pub fn language(&self)->&str{
        if self.notes_locale.is_empty() {
            if matches!(self.store.as_str(),"amazon"|"google_play") {"en-US"} else {"zh-CN"}
        }else{&self.notes_locale}
    }
    pub fn media_language(&self)->&str{
        if self.media_locale.is_empty(){"zh-CN"}else{&self.media_locale}
    }
    fn valid_target(&self)->bool{
        (self.google_track.is_empty() || (self.store=="google_play" && matches!(self.track(),"production"|"qa"|"beta"|"alpha")))
            && valid_locale(self.language()) && valid_locale(self.media_language())
    }
}

pub(crate) fn valid_locale(tag:&str)->bool {
    let mut parts=tag.split('-');
    let first=parts.next().unwrap_or_default();
    tag.len()<=35 && (2..=3).contains(&first.len()) && first.bytes().all(|b|b.is_ascii_alphabetic())
        && parts.all(|p| (1..=8).contains(&p.len()) && p.bytes().all(|b|b.is_ascii_alphanumeric()))
}

/// Stores that can take a new version through their API here.
pub const RELEASABLE: [&str; 15] = ["huawei_android", "huawei_harmony", "appgallery_global", "honor", "xiaomi", "oppo", "vivo", "meizu", "google_play", "rustore", "app_store", "mac_app_store", "samsung", "amazon", "microsoft"];

pub fn supports_schedule(store: &str) -> bool {
    matches!(
        store,
        "huawei_android" | "huawei_harmony" | "appgallery_global" | "honor" | "xiaomi" | "oppo" | "vivo"
    )
}

fn check(sev: Severity, code: &str, msg: impl Into<String>) -> Check {
    Check { severity: sev, code: code.into(), message: msg.into() }
}

/// Reads the package and the store's current state, and lists the calls a
/// release would make. Sends nothing that changes anything.
pub fn plan(vault: &dyn Vault, t: &dyn Transport, app: &App, input: &ReleaseInput) -> Plan {
    let input = &ReleaseInput {
        store_app_id: app.store_app_id(&input.store).map(str::to_owned),
        ..input.clone()
    };
    let mut p = Plan {
        account_id: account_id(app,&input.store),
        track:input.track().into(),
        notes_locale:input.language().into(),
        media_locale:input.media_language().into(),
        store: input.store.clone(),
        app: app.name.clone(),
        package: None,
        notes: input.notes.trim().to_string(),
        release_at: input.release_at,
        live_version: None,
        live_version_code: None,
        remote_status: None,
        checks: vec![],
        calls: vec![],
        media_diff: None,
        confirm: String::new(),
    };
    if !RELEASABLE.contains(&input.store.as_str()) {
        p.checks.push(check(Severity::Error, "unsupported", format!("{} can't take a new version through its API here yet", input.store)));
        return p;
    }
    if !input.valid_target(){
        p.checks.push(check(Severity::Error,"invalid_target","Invalid release language or Google Play track"));
        return p;
    }
    if let Some(at) = input.release_at {
        if !supports_schedule(&input.store) || at <= crate::cache::now() {
            p.checks.push(check(
                Severity::Error,
                "invalid_schedule",
                "Schedule unavailable for this channel or in the past",
            ));
            return p;
        }
    }
    let info = match package::parse(&input.package_path) {
        Ok(i) => i,
        Err(e) => {
            p.checks.push(check(Severity::Error, "unreadable", e));
            return p;
        }
    };
    local_checks(app, &input.store, &info, &mut p.checks);
    // A malformed, foreign or unbound package must never trigger a store lookup.
    if !p.ok() {
        p.package = Some(info);
        return p;
    }
    if p.notes.is_empty() {
        p.checks.push(check(Severity::Warning, "no_notes", "no release notes: the store will show none, or reject versions that need them"));
    }
    if !input.review_info.is_empty() && matches!(input.store.as_str(), "meizu" | "google_play" | "amazon") {
        p.checks.push(check(
            Severity::Warning,
            "review_info_console_only",
            "该商店的开放接口不支持提交测试账号或审核备注，请在商店网页后台手动填写",
        ));
    }
    // Compare local media (icon + screenshots) against last-synced state for this store.
    let app_meta_dir = crate::metadata::app_dir(&app.id);
    let mdiff = crate::metadata::diff_media_sync_for(&app_meta_dir, &input.store,input.media_language());
    let mut media_calls: Vec<PlannedCall> = vec![];
    if mdiff.has_local && mdiff.changed {
        match mdiff.sync_mode.as_str() {
            "auto" => {
                if input.sync_media {
                    let assets = crate::metadata::load_media(&app_meta_dir, false);
                    let ic = if mdiff.icon_changed { assets.icon.as_ref() } else { None };
                    let sc = if mdiff.screenshots_changed { assets.screenshots.as_slice() } else { &[] };
                    if ic.is_some() || !sc.is_empty() {
                        let filtered = crate::metadata::MediaAssets {
                            dir: assets.dir.clone(),
                            icon: ic.cloned(),
                            screenshots: sc.to_vec(),
                        };
                        for c in crate::metadata::check_media(&filtered, &[input.store.clone()]) {
                            for msg in c.issues_zh {
                                p.checks.push(check(Severity::Error, "media_spec", msg));
                            }
                        }
                        if p.ok() && input.store != "xiaomi" && input.store != "oppo" && input.store != "meizu" {
                            match adapters::media_calls(vault, &input.store, input.media_language(), ic, sc) {
                                Ok(mc) => media_calls = mc,
                                Err(e) => p.checks.push(check(Severity::Error, "media_plan_failed", e.to_string())),
                            }
                        }
                    }
                } else {
                    p.checks.push(check(
                        Severity::Warning,
                        "media_unsynced",
                        "本地图标或截图有更新，尚未同步到该商店（建议勾选「发版前自动同步最新素材」，避免因旧图被拒）",
                    ));
                }
            }
            "icon_only" => {
                if mdiff.icon_changed && input.icon.is_none() {
                    p.checks.push(check(
                        Severity::Warning,
                        "media_unsynced",
                        "本地图标有更新，勾选「发版前自动同步最新素材」将随本次小米发版一并提交",
                    ));
                }
                if mdiff.screenshots_changed {
                    p.checks.push(check(
                        Severity::Warning,
                        "media_console_only",
                        "本地截图有更新，小米接口暂不支持自动更新截图，请在提交后前往小米后台核对截图",
                    ));
                }
            }
            _ => {
                p.checks.push(check(
                    Severity::Warning,
                    "media_console_only",
                    "本地图标或截图有更新，该商店暂不支持接口同步素材，请前往商店后台同步最新图片，避免因旧图被拒",
                ));
            }
        }
    }
    if mdiff.has_local {
        p.media_diff = Some(mdiff);
    }
    // Store's current version (read-only).
    let expected = app.package_for(&input.store).unwrap_or(&info.package).to_string();
    let mut remote = String::new();
    match adapters::query_target(vault, t, &input.store, &expected, app.store_app_id(&input.store),input.track()) {
        Ok(s) => {
            remote = snapshot(&s);
            p.remote_status = s.status;
            if input.store == "xiaomi" && s.status == Some(crate::Status::Unknown) {
                p.checks.push(check(Severity::Error, "update_blocked", "Xiaomi does not allow updates now. Check the store console."));
            }
            if input.store == "microsoft" && s.package != info.package {
                p.checks.push(check(
                    Severity::Error,
                    "package_mismatch",
                    "Check the Windows package identity against the selected Store ID",
                ));
            }
            (p.live_version, p.live_version_code) = version_to_beat(&s);
            if let (Some(live), Some(new)) = (p.live_version_code, info.version_code) {
                if new <= live {
                    p.checks.push(check(Severity::Error, "version_not_higher", format!("version code {new} is not higher than the store's {live}")));
                }
            }
            if input.store == "samsung" {
                let in_service = s.status == Some(crate::Status::Live) || s.shelf_version_code.is_some();
                let dir = crate::clients::active_dir();
                if in_service {
                    set_not_in_service(&dir, &expected, false);
                } else if crate::adapters::samsung::first_release_status(&s.raw_status) || not_in_service(&dir).contains(&expected) {
                    p.checks.push(check(
                        Severity::Error,
                        "samsung_not_in_service",
                        "Samsung's Developer API can't publish an app for the first time; make the first release in Seller Portal, then update it with AppRecch",
                    ));
                }
                if in_service && matches!(s.status, Some(crate::Status::InReview | crate::Status::Pending)) {
                    p.checks.push(check(
                        Severity::Error,
                        "samsung_in_review_locked",
                        format!("三星应用商店当前已有版本处于审核或待发布状态（{}），三星开放接口在此期间禁止修改素材或提交新版本。请等待当前版本审核完成，或先前往 Samsung Seller Portal 取消/撤回当前审核后再提交。", s.raw_status),
                    ));
                }
            }
            if matches!(s.status, Some(crate::Status::InReview)) {
                p.checks.push(check(Severity::Warning, "in_review", "a version is in review at this store now; submitting may be refused or replace it"));
            }
        }
        Err(e) if e.kind == ErrorKind::AppNotFound => {
            p.checks.push(check(Severity::Error, "app_not_found", "the app isn't in this store account yet; create it in the store console first (first releases need console-only details)"));
        }
        Err(e) => {
            if matches!(e.kind, ErrorKind::NotConfigured | ErrorKind::AuthFailed) {
                p.checks.push(check(Severity::Error, "account_missing", format!("the store account isn't set up or was refused: {e}")));
            } else {
                p.checks.push(check(
                    Severity::Error,
                    "query_failed",
                    format!("couldn't read the store's current version: {e}"),
                ));
            }
        }
    }
    match adapters::release_calls(vault, &input.store, &info, input) {
        Ok(mut calls) => {
            if !media_calls.is_empty() {
                media_calls.append(&mut calls);
                p.calls = media_calls;
            } else {
                p.calls = calls;
            }
        }
        Err(e) => p.checks.push(check(Severity::Error, "plan_failed", e.to_string())),
    }
    if p.ok() {
        match confirmation(vault, app, &info, input, &remote) {
            Ok(code) => p.confirm = format!("{code}.{remote}"),
            Err(e) => p.checks.push(check(Severity::Error, "confirmation_failed", e)),
        }
    }
    p.package = Some(info);
    p
}

/// The version a new package must be higher than. A rejected version or a
/// draft never reached users, so the same package may be sent again; then only
/// the version on the shelf counts, and nothing when the store doesn't say.
pub fn version_to_beat(s: &adapters::RemoteState) -> (Option<String>, Option<i64>) {
    use crate::Status::*;
    match s.status {
        Some(Rejected | Draft) => (s.shelf_version_name.clone(), s.shelf_version_code),
        _ => (s.version_name.clone(), s.version_code),
    }
}

fn local_checks(app: &App, store: &str, info: &PackageInfo, out: &mut Vec<Check>) {
    let harmony = store == "huawei_harmony";
    let apple = matches!(store, "app_store" | "mac_app_store");
    let kinds = crate::precheck::accepted_kinds(store);
    let ok_kind = kinds.contains(&info.kind);
    let want = kinds.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(" / ");
    if apple
        && (info.build_version.as_deref().unwrap_or("").is_empty() || info.version_name.as_deref().unwrap_or("").is_empty())
    {
        out.push(check(
            Severity::Error,
            "missing_build",
            "Missing Apple bundle version or build identifier",
        ));
    }
    if store == "amazon" && app.store_app_id(store).is_none() {
        out.push(check(Severity::Error, "no_package", "Amazon App ID is required"));
    }
    if !ok_kind {
        out.push(check(Severity::Error, "wrong_kind", format!("{store} takes {want}, not {}", info.file_name)));
    }
    match app.package_for(store) {
        Some(p) if p != info.package && store != "microsoft" => out.push(check(
            Severity::Error,
            "package_mismatch",
            format!("the package is {}, but this app is {p} at {store}", info.package),
        )),
        None => out.push(check(
            Severity::Error,
            "no_package",
            format!("this app has no package name for {store}"),
        )),
        _ => {}
    }
    if info.version_code.is_none() && info.build_version.is_none() {
        out.push(check(Severity::Warning, "no_version_code", "couldn't read the version code"));
    }
    if info
        .cert_sha256
        .as_deref()
        .is_some_and(crate::signing::public_test_certificate)
    {
        out.push(check(
            Severity::Error,
            "signature_mismatch",
            "Public test signing certificates cannot be used for submission",
        ));
    }
    let platform_fp = app.signing.get(info.kind.platform());
    match (platform_fp, &info.cert_sha256) {
        (Some(want), Some(got)) if !package::same_fingerprint(want, got) => {
            out.push(check(Severity::Error, "signature_mismatch", "the package is signed with a different certificate than this app's saved fingerprint; the store will refuse it as an update"))
        }
        (_, None) if !harmony => out.push(check(Severity::Warning, "unsigned", "no signing certificate found in the package")),
        _ => {}
    }
    for w in &info.warnings {
        out.push(check(Severity::Warning, "package", w.clone()));
    }
}

/// Changes whenever anything that would be sent changes.
pub(crate) fn target(vault: &dyn Vault, app: &App, store: &str) -> Result<Vec<u8>, String> {
    let set = crate::creds::set_for_store(store).ok_or("Unknown store")?;
    let values = vault.load(set)?.unwrap_or_default();
    let mut files = vec![];
    for (name, path) in &values {
        if name.ends_with("_file") && Path::new(path).is_file() {
            files.push((name, adapters::sha256_file(Path::new(path))?));
        }
    }
    serde_json::to_vec(&(
        crate::clients::active(),
        &app.id,
        store,
        app.package_for(store),
        &app.store_ids,
        &app.accounts,
        values.clone(),
        files,
    ))
    .map_err(|_| "Cannot identify submission target".to_string())
}

fn snapshot(s: &adapters::RemoteState) -> String {
    let state = (
        &s.app_id,
        &s.package,
        &s.version_name,
        s.version_code,
        &s.shelf_version_name,
        s.shelf_version_code,
        &s.status,
        &s.raw_status,
    );
    hex::encode(&Sha256::digest(serde_json::to_vec(&state).expect("store fields"))[..16])
}

fn confirmation(
    vault: &dyn Vault,
    app: &App,
    info: &PackageInfo,
    input: &ReleaseInput,
    remote: &str,
) -> Result<String, String> {
    use hmac::{Hmac, Mac};
    let mut h = Hmac::<Sha256>::new_from_slice(&target(vault, app, &input.store)?).expect("HMAC accepts all key sizes");
    h.update(
        &serde_json::to_vec(&(&info.sha256, input, &input.review_info, &app.icp_number, remote))
            .map_err(|_| "Invalid release input")?,
    );
    for path in input.icon.iter().chain(&input.screenshots) {
        h.update(adapters::sha256_file(path)?.as_bytes());
    }
    if input.sync_media {
        let dir = crate::metadata::app_dir(&app.id);
        let assets = crate::metadata::load_media(&dir, false);
        let changes = crate::metadata::diff_media_sync_for(&dir, &input.store,input.media_language());
        h.update(&[
            assets.icon.is_some() as u8,
            changes.icon_changed as u8,
            changes.screenshots_changed as u8,
        ]);
        for f in assets.icon.iter().chain(&assets.screenshots) {
            h.update(f.sha256.as_bytes());
        }
    }
    Ok(hex::encode(&h.finalize().into_bytes()[..16]))
}

// ---- journal: what was submitted, to refuse accidental duplicates ----

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct JournalEntry {
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub track: String,
    #[serde(default)]
    pub build_version: Option<String>,
    #[serde(default)]
    pub needs_check: bool,
    pub store: String,
    pub app: String,
    #[serde(default)]
    pub package: Option<String>,
    pub file_sha256: String,
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    pub at: u64,
    pub ok: bool,
    pub failed_step: Option<String>,
    pub done: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

fn account_id(app:&App,store:&str)->String{
    crate::creds::set_for_store(store).and_then(|set|app.accounts.get(set))
        .filter(|id|!id.is_empty()).cloned().unwrap_or_else(||crate::clients::DEFAULT.into())
}

impl JournalEntry {
    fn same_target(&self,app:&App,input:&ReleaseInput)->bool{
        self.store==input.store && (self.account_id.is_empty() || self.account_id==account_id(app,&input.store))
            && (self.track.is_empty() || self.track==input.track())
    }
    fn uncertain(&self)->bool {
        if self.ok {return false;}
        matches!(self.failed_step.as_deref(),Some("in_progress"|"journal"|"upload"|"bind"|"submit"|"wait"|"track"|"commit"|"notes"|"draft"|"sync_media"|"review_info"|"compliance"))
            || self.done.iter().any(|s|matches!(s.as_str(),"upload"|"bind"|"submit"|"edit"|"draft"|"sync_media"))
    }
}

/// Persist each completed step before the adapter may perform another write.
pub(crate) trait Progress {
    fn complete(&mut self, step:&str) -> Result<(),(String,StoreError)>;
}
impl Progress for Vec<String> {
    fn complete(&mut self,step:&str)->Result<(),(String,StoreError)>{self.push(step.to_owned()); Ok(())}
}
struct Checkpoints<'a>{path:&'a Path, entry:&'a mut JournalEntry}
impl Progress for Checkpoints<'_>{
    fn complete(&mut self,step:&str)->Result<(),(String,StoreError)> {
        self.entry.done.push(step.to_owned());
        record(self.path,self.entry.clone()).map_err(|e|("journal".into(),StoreError::new(ErrorKind::Local,e)))
    }
}

/// Packages Samsung said are not in service yet (first release must be
/// made in Seller Portal). Kept per client; cleared once Samsung shows the
/// app on sale.
fn not_in_service_path(dir: &Path) -> PathBuf {
    dir.join("samsung-not-in-service.json")
}

fn not_in_service(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(not_in_service_path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn set_not_in_service(dir: &Path, package: &str, on: bool) {
    let mut v = not_in_service(dir);
    let had = v.iter().any(|p| p == package);
    if on == had {
        return;
    }
    if on {
        v.push(package.to_string());
    } else {
        v.retain(|p| p != package);
    }
    let _ = std::fs::write(not_in_service_path(dir), serde_json::to_string_pretty(&v).unwrap_or_default());
}

fn is_not_in_service(e: &StoreError) -> bool {
    e.code.as_deref() == Some(crate::adapters::samsung::NOT_IN_SERVICE)
}

pub fn journal_path() -> PathBuf {
    crate::clients::active_dir().join("releases.json")
}

pub fn journal(path: &Path) -> Vec<JournalEntry> {
    let mut entries=read_journal(path).unwrap_or_default();
    for e in &mut entries {e.needs_check=e.uncertain();}
    entries
}

/// Most recent successful submission for `(store, app_name / package)` with a known `version_code`.
pub fn last_submission<'a>(
    entries: &'a [JournalEntry],
    store: &str,
    app_name: Option<&str>,
    package: &str,
) -> Option<&'a JournalEntry> {
    entries.iter().rev().find(|e| {
        e.ok
            && e.store == store
            && e.version_code.is_some()
            && match e.package.as_deref().filter(|p| !p.is_empty()) {
                Some(id) => id == package,
                // Only legacy journal entries lack a package identifier.
                None => app_name.is_some_and(|n| !n.is_empty() && e.app == n),
            }
    })
}

/// Infer Xiaomi's review outcome from local release history and `/dev/query`.
pub fn infer_xiaomi_status(
    state: &mut crate::adapters::RemoteState,
    entries: &[JournalEntry],
    app_name: Option<&str>,
) {
    if state.store != "xiaomi" {
        return;
    }
    let last = last_submission(entries, "xiaomi", app_name, &state.package);

    if state.status.is_some() {
        return;
    }

    if let Some(last) = last {
        if let (Some(sub_code), Some(live_code)) = (last.version_code, state.version_code) {
            // A newer submission missing from the shelf may still be processing,
            // scheduled, withdrawn or rejected. Only the shelf is observable.
            if live_code >= sub_code {
                state.status = Some(crate::status::Status::Live);
            } else {
                state.shelf_version_code = state.version_code;
                state.shelf_version_name = state.version_name.clone();
                state.status = Some(crate::Status::Unknown);
                state.raw_status = "REVIEW_OUTCOME_UNCONFIRMED".into();
            }
            return;
        }
    }

    // No pending submission in local history, but Xiaomi reports an existing
    // online package with updateVersion=true → treat as Live.
    if state.version_code.is_some() || state.version_name.is_some() {
        state.status = Some(crate::status::Status::Live);
    }
}

static JOURNAL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn read_journal(path: &Path) -> Result<Vec<JournalEntry>, String> {
    match std::fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| "Invalid submission log. Check the store and repair the log before submitting".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

fn record(path: &Path, mut e: JournalEntry) -> Result<(), String> {
    e.needs_check=e.uncertain();
    let _guard = JOURNAL_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let _file = crate::private::lock(&path.with_extension("journal.lock"), true)?;
    let mut list = read_journal(path)?;
    {
        if let Some(i) = list.iter().rposition(|x| {
            x.store == e.store && x.account_id==e.account_id && x.track==e.track && x.app_id==e.app_id
                && x.file_sha256 == e.file_sha256
                && x.at == e.at
                && x.failed_step.as_deref() == Some("in_progress")
        }) {
            list.remove(i);
        }
    }
    list.push(e);
    let bytes = serde_json::to_vec(&list).map_err(|_| "Cannot encode submission log")?;
    crate::private::write(path, &bytes)
        .map_err(|_| "Unable to save submission status. Check the store before retrying".into())
}

/// Makes the calls of a plan. `confirm` must be the plan's code; the
/// package is read again and must be unchanged. Never retries.
pub fn execute(
    vault: &dyn Vault,
    t: &dyn Transport,
    app: &App,
    input: &ReleaseInput,
    confirm: &str,
    journal_file: &Path,
    allow_repeat: bool,
) -> Result<Outcome, String> {
    let input = &ReleaseInput {
        store_app_id: app.store_app_id(&input.store).map(str::to_owned),
        ..input.clone()
    };
    if !input.valid_target() || !RELEASABLE.contains(&input.store.as_str()) || (input.release_at.is_some() && !supports_schedule(&input.store)) {
        return Err("Unsupported channel or schedule".into());
    }
    let _lease = crate::private::lock(&journal_file.with_extension(format!("{}.lock", input.store)), false)?;
    let info = package::parse(&input.package_path)?;
    let mut checks = vec![];
    local_checks(app, &input.store, &info, &mut checks);
    if let Some(c) = checks.iter().find(|c| c.severity == Severity::Error) {
        return Err(c.message.clone());
    }

    if let Some(at) = input.release_at {
        if at <= crate::cache::now() {
            return Err("the scheduled release time has passed; preview again".into());
        }
    }
    let (code, remote) = confirm.split_once('.').ok_or("Invalid code. Please preview again")?;
    if remote.is_empty() || code != confirmation(vault, app, &info, input, remote)? {
        return Err("the package, notes or schedule changed since the preview; preview again".into());
    }
    let now = crate::cache::now();
    if !allow_repeat {
        // A timeout or interrupted submission is never cleared just by waiting.
        if let Some(prev) = read_journal(journal_file)?.iter().rev().find(|e| {
            e.same_target(app,input) && e.file_sha256 == info.sha256
                && (e.ok || e.needs_check || e.uncertain())
        }) {
            return Err(format!(
                "this package was already sent to {} {} minutes ago; check the store console before sending it again",
                input.store,
                now.saturating_sub(prev.at) / 60
            ));
        }
    }
    let expected = app.package_for(&input.store).unwrap_or(&info.package);
    let current = adapters::query_target(vault, t, &input.store, expected, app.store_app_id(&input.store),input.track())
        .map_err(|_| "Unable to verify current store state. Please preview again")?;
    if remote != snapshot(&current) || code != confirmation(vault, app, &info, input, remote)? {
        return Err("Store or local state changed. Please preview again".into());
    }
    let mut entry=JournalEntry {
        store: input.store.clone(), app: app.name.clone(), app_id: app.id.clone(),
        account_id:account_id(app,&input.store), track:input.track().into(),
        package: Some(info.package.clone()),file_sha256: info.sha256.clone(),
        version_name: info.version_name.clone(), version_code: info.version_code,
        build_version:info.build_version.clone(), at:now, failed_step:Some("in_progress".into()),
        ..Default::default()
    };
    record(journal_file,entry.clone())?;
    let app_meta_dir = crate::metadata::app_dir(&app.id);
    // Auto-sync changed local media before submitting (Xiaomi & OPPO upload adapted media inside release()).
    if input.sync_media
        && input.store != "xiaomi"
        && input.store != "oppo"
        && input.store != "meizu"
        && crate::metadata::MEDIA_SUPPORTED.contains(&input.store.as_str())
    {
        let mdiff = crate::metadata::diff_media_sync_for(&app_meta_dir, &input.store,input.media_language());
        if mdiff.changed {
            let assets = crate::metadata::load_media(&app_meta_dir, false);
            let ic = if mdiff.icon_changed { assets.icon.as_ref() } else { None };
            let sc = if mdiff.screenshots_changed { assets.screenshots.as_slice() } else { &[] };
            if ic.is_some() || !sc.is_empty() {
                let pkg = app.package_for(&input.store).unwrap_or(&info.package);
                let sync_res = crate::metadata::prepare_media_for_store(&app_meta_dir, &input.store, ic, sc)
                    .and_then(|(ad_ic, ad_sc)| {
                        adapters::put_media(vault, t, &input.store, pkg, input.media_language(), ad_ic.as_ref(), &ad_sc)
                    });
                match sync_res {
                    Ok(()) => {
                        entry.done.push("sync_media".into());
                        record(journal_file,entry.clone())?;
                        crate::metadata::record_media_sync(&app_meta_dir, &input.store, input.media_language(), ic, sc);
                    }
                    Err(e) => {
                        if is_not_in_service(&e) {
                            set_not_in_service(journal_file.parent().unwrap_or(Path::new(".")), pkg, true);
                        }
                        let out = Outcome {
                            store: input.store.clone(),
                            ok: false,
                            failed_step: Some("sync_media".into()),
                            error: Some(e),
                            reference: None,
                            at: now,
                            done: entry.done.clone(),
                        };
                        entry.failed_step=out.failed_step.clone();
                        record(journal_file,entry)?;
                        return Ok(out);
                    }
                }
            }
        }
    }
    let r = adapters::release(
        vault,
        t,
        &input.store,
        &info,
        &ReleaseInput {
            notes: input.notes.trim().to_string(),
            ..input.clone()
        },
        &mut Checkpoints{path:journal_file,entry:&mut entry},
    );
    let done=entry.done.clone();
    let out = match r {
        Ok(reference) => {
            if (input.store == "xiaomi" || input.store == "oppo" || input.store == "meizu")
                && (input.icon.is_some() || !input.screenshots.is_empty())
            {
                let assets = crate::metadata::load_media(&app_meta_dir, false);
                let ic = if input.icon.is_some() { assets.icon.as_ref() } else { None };
                let sc = if !input.screenshots.is_empty() { assets.screenshots.as_slice() } else { &[] };
                crate::metadata::record_media_sync(&app_meta_dir, &input.store, input.media_language(), ic, sc);
            }
            Outcome { store: input.store.clone(), ok: true, failed_step: None, error: None, reference, at: now, done }
        }
        Err((step, e)) => {
            if is_not_in_service(&e) {
                set_not_in_service(journal_file.parent().unwrap_or(Path::new(".")), app.package_for(&input.store).unwrap_or(&info.package), true);
            }
            Outcome { store: input.store.clone(), ok: false, failed_step: Some(step), error: Some(e), reference: None, at: now, done }
        }
    };
    entry.ok=out.ok;
    entry.failed_step=out.failed_step.clone();
    entry.reference=out.reference.clone();
    record(journal_file,entry)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_time_parses() {
        assert_eq!(parse_time("2024-01-01 09:01"), Some(1_704_070_860));
        assert_eq!(parse_time("2024-01-01T09:01"), Some(1_704_070_860));
        for timestamp in ["2024-01-01T01:01Z", "2024-01-01T06:31+05:30", "2023-12-31 20:01-05:00"] {
            assert_eq!(parse_time(timestamp), Some(1_704_070_860));
        }
        assert_eq!(parse_time("明天"), None);
        assert!(parse_time("2028-02-29 23:59").is_some());
        for invalid in [
            "2027-12-01T11:00+14:01", "2027-12-01T11:00-00:60", "2027-12-01T11:00+2",
            "2027-12-01T11:00+99:30", "2027-01-01T00:00x", "2027-01-01T+1:00",
            "2027-02-29", "2027-00-01", "2027-04-31", "2027-12-01 24:00",
            "2027-01-01 12:60", "2027-01-01 10:xx", "2027-03-01 10:05:09",
            "2027-01-01-02", "9223372036854775807-01-01",
        ] {
            assert_eq!(parse_time(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn china_time_format() {
        assert_eq!(china_time(0), "1970-01-01T08:00:00+0800");
        assert_eq!(china_time(1_704_070_861), "2024-01-01T09:01:01+0800");
    }

    fn apk(dir: &str, code: u32) -> PathBuf {
        use std::io::Write;
        let d = std::env::temp_dir().join(format!("apprecch-rel-{dir}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("a.apk");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file("AndroidManifest.xml", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(&crate::package::tests::axml("com.acme.ledger", code, "1.0")).unwrap();
        z.finish().unwrap();
        p
    }

    fn app() -> App {
        App { name: "Ledger".into(), android_package: "com.acme.ledger".into(), stores: vec!["honor".into()], ..Default::default() }
    }

    fn input(p: PathBuf) -> ReleaseInput {
        ReleaseInput { store: "honor".into(), package_path: p, notes: "修复问题".into(), ..Default::default() }
    }

    #[test]
    fn samsung_not_in_service_is_remembered_until_on_sale() {
        let dir = std::env::temp_dir().join(format!("apprecch-nis-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(not_in_service(&dir).is_empty());
        set_not_in_service(&dir, "com.a", true);
        set_not_in_service(&dir, "com.a", true);
        assert_eq!(not_in_service(&dir), vec!["com.a".to_string()]);
        set_not_in_service(&dir, "com.a", false);
        assert!(not_in_service(&dir).is_empty());
        let e = StoreError::api(crate::adapters::samsung::NOT_IN_SERVICE, "x");
        assert!(is_not_in_service(&e));
        assert!(crate::adapters::samsung::first_release_status("REGISTERING"));
        assert!(!crate::adapters::samsung::first_release_status("FOR_SALE"));
    }

    #[test]
    fn invalid_packages_stop_before_any_account_or_network_access() {
        let t = crate::http::MockTransport::new(|_| panic!("unexpected network access"));
        let v = adapters::testutil::vault("huawei", &[("client_id", "demo"), ("client_secret", "demo")]);
        let path = apk("bad-package", 5);
        for (id, name, error) in [
            ("huawei_android", "", "no_package"),
            ("huawei_android", "org.example.other", "package_mismatch"),
            ("app_store", "", "wrong_kind"),
            ("tencent", "com.acme.ledger", "unsupported"),
        ] {
            let a = App { android_package: name.into(), ..app() };
            let request = ReleaseInput { store: id.into(), ..input(path.clone()) };
            let p = plan(&v, &t, &a, &request);
            assert!(p.checks.iter().any(|c| c.code == error), "{id}");
            assert!(!p.ok() && p.calls.is_empty() && p.confirm.is_empty());
            assert!(!p.checks.iter().any(|c| c.code == "account_missing"));
            assert!(t.requests.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn plan_without_account_gives_no_code() {
        let t = crate::http::MockTransport::new(|_| panic!("nothing should be sent"));
        let p = plan(&crate::creds::MemoryVault::default(), &t, &app(), &input(apk("noacc", 5)));
        assert!(!p.ok());
        assert!(p.confirm.is_empty());
        assert!(p.checks.iter().any(|c| c.code == "account_missing"));
    }

    /// Plans package version `code` at Huawei, whose app-info answers `info`.
    fn huawei_plan(dir: &str, code: u32, info: &'static str) -> Plan {
        let t = crate::http::MockTransport::new(move |req| {
            crate::http::MockTransport::ok(if req.url.ends_with("/oauth2/v1/token") {
                r#"{"access_token":"tok","expires_in":172799}"#
            } else if req.url.ends_with("/appid-list") {
                r#"{"ret":{"code":0,"msg":"success"},"appids":[{"key":"com.acme.ledger","value":"100000001"}]}"#
            } else {
                info
            })
        });
        let v = adapters::testutil::vault("huawei", &[("client_id", "cid-1"), ("client_secret", "secret-123")]);
        let a = App { stores: vec!["huawei_android".into()], ..app() };
        plan(&v, &t, &a, &ReleaseInput { store: "huawei_android".into(), ..input(apk(dir, code)) })
    }

    fn too_low(p: &Plan) -> bool {
        p.checks.iter().any(|c| c.code == "version_not_higher")
    }

    #[test]
    fn a_rejected_version_can_be_sent_again() {
        const REJECTED: &str = r#"{"ret":{"code":0},"appInfo":{"releaseState":8,"versionNumber":"1.8.0","versionCode":"180","onShelfVersionNumber":"1.7.2","onShelfVersionCode":"172"},"auditInfo":{"auditOpinion":"隐私政策缺少权限说明"}}"#;
        let p = huawei_plan("rejected-same", 180, REJECTED);
        assert!(!too_low(&p));
        assert_eq!((p.live_version.as_deref(), p.live_version_code), (Some("1.7.2"), Some(172)));
        assert!(!p.confirm.is_empty(), "{:?}", p.checks);
        // The version on the shelf still has to be beaten.
        assert!(too_low(&huawei_plan("rejected-low", 172, REJECTED)));
        // Never released: nothing on the shelf to beat.
        let first = r#"{"ret":{"code":0},"appInfo":{"releaseState":1,"versionNumber":"1.0","versionCode":"5"}}"#;
        assert!(!too_low(&huawei_plan("rejected-first", 5, first)));
        // Reopened in the console, the rejected version becomes a draft.
        let draft = r#"{"ret":{"code":0},"appInfo":{"releaseState":7,"versionNumber":"1.8.0","versionCode":"180","onShelfVersionCode":"172"}}"#;
        assert!(!too_low(&huawei_plan("draft", 180, draft)));
    }

    #[test]
    fn a_live_or_reviewed_version_must_be_beaten() {
        let live = r#"{"ret":{"code":0},"appInfo":{"releaseState":0,"versionNumber":"1.8.0","versionCode":"180","onShelfVersionNumber":"1.8.0","onShelfVersionCode":"180"}}"#;
        assert!(too_low(&huawei_plan("live", 180, live)));
        let review = r#"{"ret":{"code":0},"appInfo":{"releaseState":5,"versionNumber":"1.8.0","versionCode":"180","onShelfVersionNumber":"1.7.2","onShelfVersionCode":"172"}}"#;
        assert!(too_low(&huawei_plan("review", 180, review)));
    }

    #[test]
    fn execute_needs_the_code_and_refuses_a_repeat() {
        let path = apk("exec", 5);
        let info = package::parse(&path).unwrap();
        let t = crate::http::MockTransport::new(|_| panic!("nothing should be sent"));
        let v = crate::creds::MemoryVault::default();
        let j = path.with_file_name("releases.json");
        let _ = std::fs::remove_file(&j);
        let e = execute(&v, &t, &app(), &input(path.clone()), "000000000000", &j, false).unwrap_err();
        assert!(e.contains("preview again"));
        record(
            &j,
            JournalEntry {
                app_id:String::new(),account_id:String::new(),track:String::new(),build_version:None,needs_check:false,
                store: "honor".into(),
                app: "Ledger".into(),
                package: Some("com.example.ledger".into()),
                file_sha256: info.sha256.clone(),
                version_name: None,
                version_code: Some(5),
                at: crate::cache::now(),
                ok: false,
                failed_step: Some("upload".into()),
                done: vec![],
                reference: None,
            },
        )
        .unwrap();
        let code = format!(
            "{}.before",
            confirmation(&v, &app(), &info, &input(path.clone()), "before").unwrap()
        );
        let e = execute(&v, &t, &app(), &input(path.clone()), &code, &j, false).unwrap_err();
        assert!(e.contains("already sent"));
        assert!(t.requests.lock().unwrap().is_empty());
        // An authentication failure precedes any store modification.
        let j2 = path.with_file_name("releases_sync_fail.json");
        let _ = std::fs::remove_file(&j2);
        record(
            &j2,
            JournalEntry {
                app_id:String::new(),account_id:String::new(),track:String::new(),build_version:None,needs_check:false,
                store: "honor".into(),
                app: "Ledger".into(),
                package: Some("com.example.ledger".into()),
                file_sha256: info.sha256.clone(),
                version_name: None,
                version_code: Some(5),
                at: crate::cache::now(),
                ok: false,
                failed_step: Some("auth".into()),
                done: vec![],
                reference: None,
            },
        )
        .unwrap();
        let err = execute(&v, &t, &app(), &input(path), &code, &j2, false).unwrap_err();
        assert!(err.contains("verify current store"));
    }

    #[test]
    fn xiaomi_never_turns_a_version_gap_into_a_rejection() {
        use crate::adapters::RemoteState;
        use crate::status::Status;

        // 1. No local journal yet, but online version exists & updateVersion=true -> Live
        let mut st = RemoteState {
            store: "xiaomi".into(),
            package: "com.example.app".into(),
            version_name: Some("1.2.8".into()),
            version_code: Some(12803),
            status: None,
            raw_status: "允许提交更新".into(),
            ..Default::default()
        };
        infer_xiaomi_status(&mut st, &[], Some("Demo"));
        assert_eq!(st.status, Some(Status::Live));

        let entry = JournalEntry {
            app_id:String::new(),account_id:String::new(),track:String::new(),build_version:None,needs_check:false,
            store: "xiaomi".into(),
            app: "Demo".into(),
            package: Some("com.example.app".into()),
            file_sha256: "abc".into(),
            version_name: Some("1.2.39".into()),
            version_code: Some(13525),
            at: 1,
            ok: true,
            failed_step: None,
            done: vec!["submit".into()],
            reference: None,
        };

        // 2. A lock cannot identify the submitted version or its review result.
        let mut locked = RemoteState {
            store: "xiaomi".into(),
            package: "com.example.app".into(),
            version_code: Some(12803),
            status: Some(Status::Unknown),
            raw_status: "UPDATE_BLOCKED".into(),
            ..Default::default()
        };
        infer_xiaomi_status(&mut locked, std::slice::from_ref(&entry), Some("Demo"));
        assert_eq!(locked.status, Some(Status::Unknown));
        assert_eq!(locked.version_code, Some(12803));
        assert!(locked.reason.is_none());

        // 3. updateVersion=true with a higher local submission still not live -> unknown
        let mut st_rej = RemoteState {
            store: "xiaomi".into(),
            package: "com.example.app".into(),
            version_name: Some("1.2.8".into()),
            version_code: Some(12803),
            status: None,
            raw_status: "允许提交更新".into(),
            ..Default::default()
        };
        let mut other = st_rej.clone();
        other.package = "com.example.other".into();
        infer_xiaomi_status(&mut other, std::slice::from_ref(&entry), Some("Demo"));
        assert_eq!(other.status, Some(Status::Live));
        infer_xiaomi_status(&mut st_rej, &[entry], Some("Demo"));
        assert_eq!(st_rej.status, Some(Status::Unknown));
        assert_eq!(st_rej.shelf_version_code, Some(12803));
        assert_eq!(st_rej.raw_status, "REVIEW_OUTCOME_UNCONFIRMED");
        assert!(st_rej.reason.is_none());
    }

    #[test]
    fn preview_omits_reviewer_and_binds_all_submission_inputs() {
        let pkg = apk("binding", 4);
        let info = package::parse(&pkg).unwrap();
        let icon = pkg.with_file_name("asset.png");
        std::fs::write(&icon, "before").unwrap();
        let mut a = app();
        let mut args = ReleaseInput {
            store: "oppo".into(),
            icon: Some(icon.clone()),
            review_info: ReviewInfo {
                password: "private-review-pass".into(),
                account: "private-review-user".into(),
                access_code: "private-review-code".into(),
                notes: "private-review-notes".into(),
                ..Default::default()
            },
            ..input(pkg)
        };
        let v = adapters::testutil::vault("oppo", &[("client_id", "client"), ("client_secret", "fixture")]);
        let wire = serde_json::to_string(&(adapters::release_calls(&v, "oppo", &info, &args).unwrap(), &args)).unwrap();
        assert!(!wire.contains("private-review-"));
        assert!(wire.contains("***"));
        let code = |app: &App, req: &ReleaseInput| confirmation(&v, app, &info, req, "before").unwrap();
        let old = code(&a, &args);
        {
            let _guard = crate::clients::enter("other".into());
            assert_ne!(old, code(&a, &args));
        }
        for field in ["id", "account", "store", "filing", "privacy", "password","notes_locale","media_locale","track","at", "icon"] {
            let before = code(&a, &args);
            match field {
                "id" => a.id = "new".into(),
                "account" => {
                    a.accounts.insert("oppo".into(), "a2".into());
                }
                "store" => {
                    a.store_ids.insert("oppo".into(), "other".into());
                }
                "filing" => args.icp_number = Some("fixture".into()),
                "privacy" => args.privacy_url = Some("https://example.invalid/".into()),
                "notes_locale" => args.notes_locale="fr-FR".into(),
                "media_locale" => args.media_locale="ja-JP".into(),
                "track" => args.google_track="alpha".into(),
                "at" => args.release_at=Some(1900000000),
                "password" => args.review_info.password.push('!'),
                _ => std::fs::write(&icon, "after").unwrap(),
            }
            assert_ne!(before, code(&a, &args));
        }
        let before = code(&a, &args);
        assert_ne!(before, confirmation(&v, &a, &info, &args, "changed").unwrap());
        v.save("oppo", &[("client_secret".into(), "changed".into())].into()).unwrap();
        assert_ne!(before, code(&a, &args));
    }

    #[test]
    fn schedules_fail_closed_before_network() {
        let t = crate::http::MockTransport::new(|_| panic!("no calls allowed"));
        let v = crate::creds::MemoryVault::default();
        assert_eq!(RELEASABLE.iter().filter(|s| supports_schedule(s)).count(), 7);
        for store in RELEASABLE.iter().filter(|s| !supports_schedule(s)) {
            let args = ReleaseInput {
                store: store.to_string(),
                release_at: Some(crate::cache::now() + 3600),
                ..Default::default()
            };
            let p = plan(&v, &t, &app(), &args);
            assert!(p.confirm.is_empty());
            assert!(p.checks.iter().any(|c| c.code == "invalid_schedule"));
            assert!(execute(&v, &t, &app(), &args, "bad", Path::new("unused"), false).is_err());
        }
    }

    #[test]
    fn journal_is_durable_and_interrupted_submissions_need_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let j = dir.path().join("releases.json");
        let args = input(apk("interrupted", 12));
        let info = package::parse(&args.package_path).unwrap();
        let v = crate::creds::MemoryVault::default();
        let code = format!("{}.before", confirmation(&v, &app(), &info, &args, "before").unwrap());
        let mut e = JournalEntry {
            app_id:String::new(),account_id:String::new(),track:String::new(),build_version:None,needs_check:false,
            store: "honor".into(),
            app: "Ledger".into(),
            package: None,
            file_sha256: info.sha256.clone(),
            version_name: None,
            version_code: Some(12),
            at: 0,
            ok: false,
            failed_step: Some("in_progress".into()),
            done: vec![],
            reference: None,
        };
        let t = crate::http::MockTransport::new(|_| panic!("no requests"));
        let run = || execute(&v, &t, &app(), &args, &code, &j, false).unwrap_err();
        let lock = crate::private::lock(&j.with_extension("honor.lock"), false).unwrap();
        assert!(run().contains("already in progress"));
        drop(lock);
        std::fs::write(&j, "bad").unwrap();
        assert!(run().contains("Invalid submission log"));
        assert!(record(&j, e.clone()).is_err());
        assert_eq!(std::fs::read_to_string(&j).unwrap(), "bad");
        let old = JournalEntry {
            ok: true,
            failed_step: None,
            ..e.clone()
        };
        std::fs::write(&j, serde_json::to_vec(&vec![old; 500]).unwrap()).unwrap();
        record(&j, e.clone()).unwrap();
        assert!(run().contains("already sent"));
        e.ok = true;
        e.failed_step = None;
        record(&j, e).unwrap();
        assert_eq!(journal(&j).len(), 501);
        assert!(journal(&j).last().unwrap().ok);
    }

    #[test]
    fn drafts_and_rejections_only_compare_the_live_version() {
        for status in [crate::Status::Draft, crate::Status::Rejected] {
            let mut state = adapters::RemoteState {
                status: Some(status),
                version_code: Some(10),
                ..Default::default()
            };
            assert_eq!(version_to_beat(&state).1, None);
            state.shelf_version_code = Some(8);
            assert_eq!(version_to_beat(&state).1, Some(8));
        }
    }

    #[test]
    fn interruption_keeps_steps_per_account_and_only_explicit_repeats_are_possible() {
        let d=tempfile::tempdir().unwrap();
        let log=d.path().join("发布记录.json");
        for store in RELEASABLE {
            let mut entry=JournalEntry{store:store.to_string(),file_sha256:"demo".into(),
                app_id:"demo".into(),account_id:"first".into(),at:5,failed_step:Some("in_progress".into()),
                ..Default::default()};
            record(&log,entry.clone()).unwrap();
            let mut sink=Checkpoints{entry:&mut entry,path:&log};
            for step in ["edit","upload","bind"]{sink.complete(step).unwrap();}
            let rows=read_journal(&log).unwrap();
            let prior=rows.last().unwrap();
            assert_eq!(rows.iter().filter(|r|r.store==store).count(),1);
            assert_eq!(prior.done,["edit","upload","bind"]);
            assert!(prior.needs_check);
            let mut a=app();
            let set=crate::creds::set_for_store(store).unwrap();
            let args=ReleaseInput{store:store.into(),..Default::default()};
            a.accounts.insert(set.into(),"other".into());
            assert!(!prior.same_target(&a,&args));
            a.accounts.insert(set.into(),"first".into());
            assert!(prior.same_target(&a,&args));
            entry.failed_step=Some("submit".into());
            record(&log,entry).unwrap();
            assert!(journal(&log).last().unwrap().needs_check);
        }
        assert_eq!(journal(&log).len(),RELEASABLE.len());
        std::fs::write(&log,b"broken").unwrap();
        let mut e=JournalEntry::default();
        let mut sink=Checkpoints{entry:&mut e,path:&log};
        assert_eq!(sink.complete("upload").unwrap_err().0,"journal");
        assert_eq!(std::fs::read(log).unwrap(),b"broken");
    }

    #[test]
    fn invalid_language_or_track_is_rejected_without_network() {
        for (track,lang) in [("qa","../fr"),("beta/production","fr-FR"),("internal",""),("","-"),("","fr?") ]{
            let t=crate::http::MockTransport::new(|_|panic!("unexpected network"));
            let input=ReleaseInput{store:"google_play".into(),google_track:track.into(),notes_locale:lang.into(),..Default::default()};
            let p=plan(&crate::creds::MemoryVault::default(),&t,&app(),&input);
            assert!(p.confirm.is_empty() && p.checks.iter().any(|c|c.code=="invalid_target"));
        }
    }

}
