//! Store adapters: read-only calls for now (credential check, app lookup,
//! review status). Uploading and submitting come after these are verified
//! against real accounts.

mod amazon;
mod apple;
pub use apple::availability as apple_availability;
pub use apple::manual as apple_release;
mod google;
mod honor;
mod huawei;
pub(crate) mod jwt;
mod meizu;
mod microsoft;
mod oppo;
mod rustore;
pub(crate) mod samsung;
pub(crate) mod sign;
mod tencent;
mod vivo;
mod xiaomi;

use crate::listing_update::{Current, Msg, Update};
use crate::package::PackageInfo;
use crate::release::{PlannedCall, ReleaseInput};
use serde::{Deserialize, Serialize};

use crate::creds::{self, Values, Vault};
use crate::http::{Response, Transport};
use crate::status::Status;
use crate::store;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// No credentials saved for this store.
    NotConfigured,
    /// The store rejected the credentials.
    AuthFailed,
    /// No app with this package name in the account.
    AppNotFound,
    /// The store answered with an error.
    Api,
    /// Could not reach the store.
    Network,
    /// Something local is wrong (e.g. a certificate file can't be read).
    Local,
    /// This store has no adapter yet.
    Unsupported,
    /// The app has no package name set for this store's platform.
    NoPackage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreError {
    pub kind: ErrorKind,
    /// The store's own error code, if any.
    pub code: Option<String>,
    /// Detail text, usually the store's own message. Never holds credentials.
    pub detail: String,
}

impl StoreError {
    pub fn new(kind: ErrorKind, detail: impl Into<String>) -> Self {
        StoreError {
            kind,
            code: None,
            detail: detail.into(),
        }
    }

    pub fn api(code: impl ToString, detail: impl Into<String>) -> Self {
        StoreError {
            kind: ErrorKind::Api,
            code: Some(code.to_string()),
            detail: detail.into(),
        }
    }

    fn with_kind(mut self, kind: ErrorKind) -> Self {
        self.kind = kind;
        self
    }
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.code {
            Some(c) => write!(f, "{:?} [{c}]: {}", self.kind, self.detail),
            None => write!(f, "{:?}: {}", self.kind, self.detail),
        }
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;

/// Extended store listing snapshot returned alongside status when the store API provides it.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct StoreDetail {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screenshots: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_notes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub privacy_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icp_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icp_entity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub developer_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_email: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support_phone: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub website: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_rating: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

impl StoreDetail {
    pub fn is_empty(&self) -> bool {
        self.icon_url.is_none()
            && self.screenshots.is_empty()
            && self.short_description.is_none()
            && self.description.is_none()
            && self.release_notes.is_none()
            && self.privacy_url.is_none()
            && self.icp_number.is_none()
            && self.icp_entity.is_none()
            && self.developer_name.is_none()
            && self.support_email.is_none()
            && self.support_phone.is_none()
            && self.website.is_none()
            && self.age_rating.is_none()
            && self.category.is_none()
    }
}

/// What a store reports about one app.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteState {
    pub store: String,
    pub package: String,
    pub app_id: Option<String>,
    pub app_name: Option<String>,
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    /// Apple CFBundleVersion may contain dots or leading zeros.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_number: Option<String>,
    /// The version users can download now, where the store reports it apart
    /// from `version_*` (which may be one in review or rejected).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf_version_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelf_version_code: Option<i64>,
    pub status: Option<Status>,
    /// The store's own status text, shown verbatim.
    pub raw_status: String,
    /// Rejection reason or review opinion from the store.
    pub reason: Option<String>,
    /// Optional extended metadata (icon, screenshots, ICP filing, descriptions, etc.).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<StoreDetail>,
}

/// An app found in a developer account.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ListedApp {
    #[serde(default)]
    pub store: String,
    /// Package name / bundle id; empty when the store doesn't say.
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub name: Option<String>,
    /// The app's id at the store.
    #[serde(default)]
    pub app_id: Option<String>,
}

/// Stores whose official API lists the apps in an account. The others can
/// only look an app up by package name (or by their own app id).
pub const LISTABLE: [&str; 5] = ["app_store", "mac_app_store", "samsung", "microsoft", "meizu"];

pub(crate) trait Adapter {
    /// Check the credentials work (gets a token where the store has one).
    fn verify(&self, t: &dyn Transport) -> Result<Verified>;
    /// Every app in the account, where the store's API can list them.
    fn list_apps(&self, _t: &dyn Transport) -> Result<Vec<ListedApp>> {
        Err(StoreError::new(
            ErrorKind::Unsupported,
            "this store's API can't list apps; look one up by package name",
        ))
    }
    /// `store_app_id` is the app's own id at this store, for stores that
    /// cannot look an app up by package name (Tencent, Amazon, Microsoft).
    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        store_app_id: Option<&str>,
    ) -> Result<RemoteState>;
    /// The write calls a release would make (nothing is sent).
    fn release_calls(&self, _info: &PackageInfo, _input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store can't take a new version through its API here yet"))
    }
    /// Uploads and submits. Pushes each finished step onto `done`; on
    /// failure returns the failed step. Must never retry a step.
    fn release(
        &self,
        _t: &dyn Transport,
        _info: &PackageInfo,
        _input: &ReleaseInput,
        _done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        Err(("start".into(), StoreError::new(ErrorKind::Unsupported, "not supported")))
    }
    /// The listing text in each language (read-only).
    fn get_listing(&self, _t: &dyn Transport, _package: &str) -> Result<crate::metadata::Listing> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store's listing text can't be read here yet"))
    }
    /// The write calls that would set `listing` (nothing is sent).
    fn listing_calls(&self, _listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store's listing text can't be sent here yet"))
    }
    /// Sets the full text of each language in `listing`. One attempt.
    fn put_listing(&self, _t: &dyn Transport, _package: &str, _listing: &crate::metadata::Listing) -> Result<()> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store's listing text can't be sent here yet"))
    }
    /// The write calls that would upload and bind icon / screenshots (nothing is sent).
    fn media_calls(
        &self,
        _lang: &str,
        _icon: Option<&crate::metadata::MediaFile>,
        _screenshots: &[crate::metadata::MediaFile],
    ) -> Result<Vec<PlannedCall>> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store's icon and screenshots can't be synced standalone via API"))
    }
    /// Uploads and binds icon and/or screenshots for `lang`. One attempt.
    fn put_media(
        &self,
        _t: &dyn Transport,
        _package: &str,
        _lang: &str,
        _icon: Option<&crate::metadata::MediaFile>,
        _screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store's icon and screenshots can't be synced standalone via API"))
    }
    /// What `listing_update` needs to know before changing a live listing.
    fn update_state(&self, _t: &dyn Transport, _package: &str) -> Result<Current> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store can't update its listing without a new version"))
    }
    /// The write calls of a listing-only update (nothing is sent).
    fn update_calls(&self, _up: &Update) -> Result<Vec<PlannedCall>> {
        Err(StoreError::new(ErrorKind::Unsupported, "this store can't update its listing without a new version"))
    }
    /// Writes the listing and submits it for review without a package. Same
    /// rules as `release`: steps go onto `done`, nothing is retried.
    fn update_listing(&self, _t: &dyn Transport, _package: &str, _up: &Update, _done: &mut dyn crate::release::Progress) -> Submitted {
        Err(("start".into(), StoreError::new(ErrorKind::Unsupported, "not supported")))
    }
}

/// The store's reference for a submission, or the failed step and why.
pub(crate) type Submitted = std::result::Result<Option<String>, (String, StoreError)>;

pub(crate) fn update_state(vault: &dyn Vault, t: &dyn Transport, store_id: &str, package: &str) -> Result<Current> {
    let (a, v) = adapter_for(vault, store_id)?;
    a.update_state(t, package).map_err(|e| scrub(e, &v))
}

pub(crate) fn update_calls(vault: &dyn Vault, store_id: &str, up: &Update) -> Result<Vec<PlannedCall>> {
    let (a, v) = adapter_for(vault, store_id)?;
    a.update_calls(up).map_err(|e| scrub(e, &v))
}

/// Submits a listing-only update; see `listing_update::execute`, the only caller.
pub(crate) fn update_listing(vault: &dyn Vault, t: &dyn Transport, store_id: &str, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
    let (a, v) = adapter_for(vault, store_id).map_err(at("start"))?;
    a.update_listing(t, package, up, done).map_err(|(s, e)| (s, scrub(e, &v)))
}

/// Why a listing-only update must wait.
pub(crate) fn in_review() -> Option<Msg> {
    Some(Msg::new("商店里有正在审核或等待上架的内容，审核结束后才能更新资料", "Something is in review or waiting to go live; update the listing once that is done"))
}
pub(crate) fn not_on_sale() -> Option<Msg> {
    Some(Msg::new("应用还没有上架（或已下架），只能更新在架应用的资料", "The app isn't on sale; only live apps can have their listing updated"))
}
pub(crate) fn other_version() -> Option<Msg> {
    Some(Msg::new("商店里有一个还没发布的新版本草稿，现在提交会把新版本一起送审。请先在商店后台处理它", "The store holds an unpublished new version that would be submitted too. Deal with it in the store console first"))
}

fn adapter_for(vault: &dyn Vault, store_id: &str) -> Result<(Box<dyn Adapter>, Values)> {
    let set_id = creds::set_for_store(store_id).ok_or_else(|| StoreError::new(ErrorKind::Unsupported, store_id.to_string()))?;
    let v = load(vault, set_id)?;
    let a = build(store_id, v.clone()).map_err(|e| scrub(e, &v))?;
    Ok((a, v))
}

pub fn get_listing(vault: &dyn Vault, t: &dyn Transport, store_id: &str, package: &str) -> Result<crate::metadata::Listing> {
    let (a, v) = adapter_for(vault, store_id)?;
    a.get_listing(t, package).map_err(|e| scrub(e, &v))
}

pub fn listing_calls(vault: &dyn Vault, store_id: &str, listing: &crate::metadata::Listing) -> Result<Vec<PlannedCall>> {
    let (a, v) = adapter_for(vault, store_id)?;
    a.listing_calls(listing).map_err(|e| scrub(e, &v))
}

/// Sends listing text; see `metadata::push`, the only caller.
pub(crate) fn put_listing(vault: &dyn Vault, t: &dyn Transport, store_id: &str, package: &str, listing: &crate::metadata::Listing) -> Result<()> {
    let (a, v) = adapter_for(vault, store_id)?;
    a.put_listing(t, package, listing).map_err(|e| scrub(e, &v))
}

pub fn media_calls(
    vault: &dyn Vault,
    store_id: &str,
    lang: &str,
    icon: Option<&crate::metadata::MediaFile>,
    screenshots: &[crate::metadata::MediaFile],
) -> Result<Vec<PlannedCall>> {
    let (a, v) = adapter_for(vault, store_id)?;
    a.media_calls(lang, icon, screenshots).map_err(|e| scrub(e, &v))
}

pub(crate) fn put_media(
    vault: &dyn Vault,
    t: &dyn Transport,
    store_id: &str,
    package: &str,
    lang: &str,
    icon: Option<&crate::metadata::MediaFile>,
    screenshots: &[crate::metadata::MediaFile],
) -> Result<()> {
    let (a, v) = adapter_for(vault, store_id)?;
    a.put_media(t, package, lang, icon, screenshots).map_err(|e| scrub(e, &v))
}

/// SHA-256 of a file's bytes, as lowercase hex, read in chunks.
#[allow(dead_code)]
pub(crate) fn sha256_file(path: &std::path::Path) -> std::result::Result<String, String> {
    use sha2::Digest;
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// MD5 of a file's bytes, as lowercase hex, read in chunks.
pub(crate) fn md5_file(path: &std::path::Path) -> std::result::Result<String, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut h = <md5::Md5 as md5::Digest>::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        md5::Digest::update(&mut h, &buf[..n]);
    }
    Ok(hex::encode(md5::Digest::finalize(h)))
}

/// Tags an error with the release step it happened in.
pub(crate) fn at(step: &'static str) -> impl Fn(StoreError) -> (String, StoreError) {
    move |e| (step.to_string(), e)
}

/// The write calls a release to `store_id` would make.
pub fn release_calls(vault: &dyn Vault, store_id: &str, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
    let set_id = creds::set_for_store(store_id).ok_or_else(|| StoreError::new(ErrorKind::Unsupported, store_id.to_string()))?;
    let v = load(vault, set_id)?;
    let a = build(store_id, v.clone()).map_err(|e| scrub(e, &v))?;
    // Even a truncated reviewer password must not reach the preview.
    let ri = &input.review_info;
    let mask = |s: &str| if s.trim().is_empty() { String::new() } else { "***".into() };
    let safe = ReleaseInput {
        review_info: crate::apps::ReviewInfo {
            login_type: if ri.login_type == "sms" { "sms".into() } else { String::new() },
            account: mask(&ri.account),
            password: mask(&ri.password),
            access_code: mask(&ri.access_code),
            notes: mask(&ri.notes),
        },
        ..input.clone()
    };
    let mut calls = a.release_calls(info, &safe).map_err(|e| scrub(e, &v))?;
    if !input.review_info.is_empty() && !matches!(store_id, "meizu" | "amazon" | "google_play") {
        if let Some(call) = calls.last_mut() {
            call.params.push(("review_info".into(), "***".into()));
        }
    }
    Ok(calls)
}

/// Uploads and submits; see `release::execute`, which is the only caller.
pub(crate) fn release(
    vault: &dyn Vault,
    t: &dyn Transport,
    store_id: &str,
    info: &PackageInfo,
    input: &ReleaseInput,
    done: &mut dyn crate::release::Progress,
) -> std::result::Result<Option<String>, (String, StoreError)> {
    let set_id = creds::set_for_store(store_id).ok_or_else(|| ("start".to_string(), StoreError::new(ErrorKind::Unsupported, store_id.to_string())))?;
    let v = load(vault, set_id).map_err(|e| ("start".to_string(), e))?;
    let a = build(store_id, v.clone()).map_err(|e| ("start".to_string(), scrub(e, &v)))?;
    let mut sensitive = v;
    let review = &input.review_info;
    for (i, value) in [&review.account, &review.password, &review.access_code, &review.notes]
        .iter()
        .enumerate()
    {
        sensitive.insert(format!("review-{i}"), value.to_string());
    }
    a.release(t, info, input, done).map_err(|(s, e)| (s, scrub(e, &sensitive)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verified {
    /// The store accepted the credentials.
    Online,
    /// The store has no call that checks credentials alone; only local
    /// checks were done. Run a status query to check them for real.
    LocalOnly,
}

fn build(store_id: &str, v: Values) -> Result<Box<dyn Adapter>> {
    Ok(match store_id {
        "huawei_android" => Box::new(huawei::Huawei::new(v)),
        "huawei_harmony" => Box::new(huawei::Huawei::harmony(v)),
        "honor" => Box::new(honor::Honor::new(v)),
        "oppo" => Box::new(oppo::Oppo::new(v)),
        "vivo" => Box::new(vivo::Vivo::new(v)),
        "xiaomi" => Box::new(xiaomi::Xiaomi::new(v)?),
        "tencent" => Box::new(tencent::Tencent::new(v)),
        "meizu" => Box::new(meizu::Meizu::new(v)),
        "app_store" => Box::new(apple::Apple::new(v, "IOS")),
        "mac_app_store" => Box::new(apple::Apple::new(v, "MAC_OS")),
        "google_play" => Box::new(google::Google::new(v)),
        "appgallery_global" => Box::new(huawei::Huawei::global(v)?),
        "samsung" => Box::new(samsung::Samsung::new(v)),
        "microsoft" => Box::new(microsoft::Microsoft::new(v)),
        "amazon" => Box::new(amazon::Amazon::new(v)),
        "rustore" => Box::new(rustore::RuStore::new(v)),
        other => {
            return Err(StoreError::new(
                ErrorKind::Unsupported,
                format!("no adapter for {other} yet"),
            ))
        }
    })
}

fn load(vault: &dyn Vault, set_id: &str) -> Result<Values> {
    match vault.load(set_id) {
        Ok(Some(v)) => creds::validate(set_id.split('#').next().unwrap_or(set_id), &v).map_err(|missing| {
            StoreError::new(
                ErrorKind::NotConfigured,
                format!("missing: {}", missing.join(", ")),
            )
        }),
        Ok(None) => Err(StoreError::new(ErrorKind::NotConfigured, set_id)),
        Err(e) => Err(StoreError::new(ErrorKind::Local, format!("secrets file: {e}"))),
    }
}

fn scrub(mut e: StoreError, v: &Values) -> StoreError {
    e.detail = creds::redact(&e.detail, v);
    e.code=e.code.map(|c|creds::redact(&c,v));
    e
}

/// Store ids that have a working adapter.
pub fn supported_stores() -> Vec<&'static str> {
    store::all()
        .into_iter()
        .map(|s| s.id)
        .filter(|id| creds::set_for_store(id).is_some())
        .collect()
}

/// Check one credential set.
/// `set_id` may name a specific account: `huawei#a2`.
pub fn verify(vault: &dyn Vault, t: &dyn Transport, set_id: &str) -> Result<Verified> {
    let base = set_id.split('#').next().unwrap_or(set_id);
    let store_id = supported_stores()
        .into_iter()
        .find(|id| creds::set_for_store(id) == Some(base))
        .ok_or_else(|| StoreError::new(ErrorKind::Unsupported, set_id.to_string()))?;
    let v = load(vault, set_id)?;
    let a = build(store_id, v.clone()).map_err(|e| scrub(e, &v))?;
    a.verify(t).map_err(|e| scrub(e, &v))
}

/// The apps in the account saved for a store (read-only).
pub fn list_apps(vault: &dyn Vault, t: &dyn Transport, store_id: &str) -> Result<Vec<ListedApp>> {
    if !LISTABLE.contains(&store_id) {
        return Err(StoreError::new(
            ErrorKind::Unsupported,
            format!("{store_id}'s API can't list apps; look one up by package name"),
        ));
    }
    let set_id = creds::set_for_store(store_id).ok_or_else(|| {
        StoreError::new(
            ErrorKind::Unsupported,
            format!("no adapter for {store_id} yet"),
        )
    })?;
    let v = load(vault, set_id)?;
    let a = build(store_id, v.clone()).map_err(|e| scrub(e, &v))?;
    let mut list = a.list_apps(t).map_err(|e| scrub(e, &v))?;
    for x in &mut list {
        x.store = store_id.to_string();
    }
    Ok(list)
}

/// Query one store for one package.
pub fn query(
    vault: &dyn Vault,
    t: &dyn Transport,
    store_id: &str,
    package: &str,
) -> Result<RemoteState> {
    query_with(vault, t, store_id, package, None)
}

/// Query one store, with the app's own id at that store where it needs one.
pub fn query_with(
    vault: &dyn Vault,
    t: &dyn Transport,
    store_id: &str,
    package: &str,
    store_app_id: Option<&str>,
) -> Result<RemoteState> {
    query_target(vault,t,store_id,package,store_app_id,"")
}
pub(crate) fn query_target(vault:&dyn Vault,t:&dyn Transport,store_id:&str,package:&str,store_app_id:Option<&str>,track:&str)->Result<RemoteState>{
    let set_id = creds::set_for_store(store_id).ok_or_else(|| {
        StoreError::new(
            ErrorKind::Unsupported,
            format!("no adapter for {store_id} yet"),
        )
    })?;
    let v = load(vault, set_id)?;
    let a: Box<dyn Adapter> = if store_id=="google_play" && !track.is_empty() {
        Box::new(google::Google::for_track(v.clone(),track)?)
    } else {build(store_id, v.clone()).map_err(|e| scrub(e, &v))?};
    let mut s = a
        .query(
            t,
            package,
            store_app_id.map(str::trim).filter(|x| !x.is_empty()),
        )
        .map_err(|e| scrub(e, &v))?;
    s.store = store_id.to_string();
    if store_id != "microsoft" {
        s.package = package.to_string();
    }
    s.raw_status = creds::redact(&s.raw_status, &v);
    s.reason = s.reason.map(|r| creds::redact(&r, &v));
    if let Some(details)=&mut s.detail{
        // Signed download links are ephemeral and must not end up in caches or diagnostics.
        for url in [&mut details.icon_url,&mut details.privacy_url,&mut details.website] {
            if url.as_deref().is_some_and(|u|u.contains('?') || u.contains('@') || u.contains('#')){*url=None;}
        }
        details.screenshots.retain(|u|!u.contains('?') && !u.contains('@') && !u.contains('#'));
    }
    Ok(s)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueryRow {
    pub store: String,
    pub store_zh: String,
    pub store_en: String,
    pub state: Option<RemoteState>,
    pub error: Option<StoreError>,
}

/// Query several stores in parallel. `stores = None` means every store
/// whose credentials are configured.
pub fn query_many(
    vault: &dyn Vault,
    t: &dyn Transport,
    package: &str,
    stores: Option<&[String]>,
) -> Vec<QueryRow> {
    let ids: Vec<String> = match stores {
        Some(s) => s.to_vec(),
        None => {
            let configured: Vec<&str> = creds::statuses(vault)
                .into_iter()
                .filter(|s| s.configured)
                .map(|s| s.id)
                .collect();
            supported_stores()
                .into_iter()
                .filter(|id| creds::set_for_store(id).is_some_and(|set| configured.contains(&set)))
                .map(str::to_string)
                .collect()
        }
    };
    let jobs: Vec<Job> = ids
        .into_iter()
        .map(|id| (id, Some(package.to_string()), None))
        .collect();
    let mut rows = run_jobs(vault, t, jobs, &Default::default());
    apply_journal_inference(&mut rows, None);
    rows
}

/// Query every store an app ships to, each with the package name that
/// store knows the app by.
pub fn query_app(vault: &dyn Vault, t: &dyn Transport, app: &crate::apps::App) -> Vec<QueryRow> {
    let jobs = app
        .stores
        .iter()
        .map(|id| {
            (
                id.clone(),
                app.package_for(id).map(str::to_string),
                app.store_app_id(id).map(str::to_string),
            )
        })
        .collect();
    let mut rows = run_jobs(vault, t, jobs, &app.accounts);
    apply_journal_inference(&mut rows, Some(&app.name));
    rows
}

fn apply_journal_inference(rows: &mut [QueryRow], app_name: Option<&str>) {
    if !rows.iter().any(|r| r.store == "xiaomi" && r.state.is_some()) {
        return;
    }
    let entries = crate::release::journal(&crate::release::journal_path());
    for row in rows {
        if row.store == "xiaomi" {
            if let Some(ref mut st) = row.state {
                crate::release::infer_xiaomi_status(st, &entries, app_name);
            }
        }
    }
}

/// Store id, package name, the app's id at that store.
type Job = (String, Option<String>, Option<String>);

/// `accounts`: credential set → account id to use instead of the default.
fn run_jobs(
    vault: &dyn Vault,
    t: &dyn Transport,
    jobs: Vec<Job>,
    accounts: &std::collections::BTreeMap<String, String>,
) -> Vec<QueryRow> {
    std::thread::scope(|scope| {
        let handles: Vec<_> = jobs
            .iter()
            .map(|(id, pkg, sid)| {
                let client = crate::clients::active();
                scope.spawn(move || {
                    let _scope = crate::clients::enter(client);
                    let bound =
                        creds::set_for_store(id)
                            .and_then(|set| Some((set, accounts.get(set)?)))
                            .map(|(set, acc)| crate::clients::AccountVault {
                                inner: vault,
                                set: set.to_string(),
                                account: acc.clone(),
                            });
                    let v: &dyn Vault = match &bound {
                        Some(b) => b,
                        None => vault,
                    };
                    let r = match pkg {
                        Some(p) => query_with(v, t, id, p, sid.as_deref()),
                        None => Err(StoreError::new(ErrorKind::NoPackage, id.clone())),
                    };
                    (id.clone(), r)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| {
                let (id, r) = h.join().expect("adapter thread panicked");
                let s = store::find(&id);
                let (state, error) = match r {
                    Ok(s) => (Some(s), None),
                    Err(e) => (None, Some(e)),
                };
                QueryRow {
                    store_zh: s
                        .as_ref()
                        .map(|s| s.name_zh.to_string())
                        .unwrap_or_else(|| id.clone()),
                    store_en: s
                        .as_ref()
                        .map(|s| s.name_en.to_string())
                        .unwrap_or_else(|| id.clone()),
                    store: id,
                    state,
                    error,
                }
            })
            .collect()
    })
}

// ---- helpers shared by adapters ----

pub(crate) fn send(t: &dyn Transport, req: &crate::http::Request) -> Result<Response> {
    t.send(req)
        .map_err(|e| StoreError::new(ErrorKind::Network, e))
}

/// A non-JSON response can echo authorization data or a signed URL.
pub(crate) fn json_of(r: &Response, what: &str) -> Result<serde_json::Value> {
    r.json().ok_or_else(|| {
        StoreError::new(
            if r.status == 401 || r.status == 403 {
                ErrorKind::AuthFailed
            } else {
                ErrorKind::Api
            },
            format!("{what}: HTTP {} (invalid JSON)", r.status),
        )
    })
}

pub(crate) fn str_of(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) if !s.is_empty() => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

pub(crate) fn int_of(v: &serde_json::Value) -> Option<i64> {
    match v {
        serde_json::Value::Number(n) => n.as_i64(),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

pub(crate) fn auth_failed(e: StoreError) -> StoreError {
    e.with_kind(ErrorKind::AuthFailed)
}

#[cfg(test)]
pub(crate) mod testutil {
    use super::*;
    use crate::creds::MemoryVault;

    pub fn vault(set_id: &str, pairs: &[(&str, &str)]) -> MemoryVault {
        let v = MemoryVault::default();
        let values: Values = pairs
            .iter()
            .map(|(k, val)| (k.to_string(), val.to_string()))
            .collect();
        v.save(set_id, &values).unwrap();
        v
    }

    /// A fake package file and what `package::parse` would say about it.
    pub fn package(name: &str, package: &str, version_code: i64) -> PackageInfo {
        let dir = std::env::temp_dir().join(format!("apprecch-rel-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, b"PK fake package").unwrap();
        PackageInfo {
            path: path.display().to_string(),
            file_name: name.into(),
            size: 15,
            sha256: "ab".repeat(32),
            package: package.into(),
            version_name: Some("1.9.0".into()),
            version_code: Some(version_code),
            ..Default::default()
        }
    }

    pub fn input(store: &str, notes: &str) -> ReleaseInput {
        ReleaseInput { store: store.into(), notes: notes.into(), ..Default::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;
    use crate::http::MockTransport;

    #[test]
    fn not_configured_is_reported() {
        let t = MockTransport::new(|_| MockTransport::ok("{}"));
        let e = query(&MemoryVault::default(), &t, "oppo", "com.example").unwrap_err();
        assert_eq!(e.kind, ErrorKind::NotConfigured);
        assert!(t.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn unsupported_store() {
        let t = MockTransport::new(|_| MockTransport::ok("{}"));
        let e = query(&MemoryVault::default(), &t, "onestore", "com.example").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Unsupported);
    }

    #[test]
    fn malformed_response_does_not_echo_unstructured_content() {
        let mut response = MockTransport::ok("private-fixture-body");
        response.status = 401;
        let e = json_of(&response, "auth").unwrap_err();
        assert_eq!(e.kind, ErrorKind::AuthFailed);
        assert!(!e.detail.contains("fixture"));
    }

    #[test]
    fn query_many_only_configured() {
        let vault = testutil::vault(
            "oppo",
            &[("client_id", "cid"), ("client_secret", "csecret")],
        );
        let t = MockTransport::new(|_| {
            MockTransport::ok(r#"{"errno":0,"data":{"access_token":"tok"}}"#)
        });
        let rows = query_many(&vault, &t, "com.example", None);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].store, "oppo");
    }
}
