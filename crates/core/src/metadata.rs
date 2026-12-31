//! Store listing text kept as plain files, one folder per app:
//!
//! ```text
//! metadata/<app id>/<store>/<language>/name.txt
//!                                      short_description.txt
//!                                      description.txt
//!                                      release_notes.txt
//! ```
//!
//! `pull` reads a listing (Google Play requires a temporary edit) to compare with the files or
//! write them. `plan_push` lists the changes and the calls that would send
//! them, with a confirmation code; `push` sends them once, never retried.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::adapters::{self, ErrorKind, StoreError};
use crate::apps::App;
use crate::creds::Vault;
use crate::http::Transport;
use crate::release::PlannedCall;

/// One language's text. `None` = not set (or the store has no such field).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Text {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_notes: Option<String>,
}

impl Text {
    pub fn is_empty(&self) -> bool {
        self.name.as_deref().map_or(true, str::is_empty)
            && self.short_description.as_deref().map_or(true, str::is_empty)
            && self.description.as_deref().map_or(true, str::is_empty)
            && self.release_notes.as_deref().map_or(true, str::is_empty)
    }
}

/// Language code (`zh-CN`, `en-US`) → text.
pub type Listing = BTreeMap<String, Text>;

pub const FIELDS: [&str; 4] = ["name", "short_description", "description", "release_notes"];

/// Stores whose listing text can be read here.
pub const READABLE: [&str; 13] = [
    "huawei_android",
    "huawei_harmony",
    "appgallery_global",
    "honor",
    "oppo",
    "vivo",
    "meizu",
    "app_store",
    "mac_app_store",
    "google_play",
    "samsung",
    "amazon",
    "microsoft",
];

/// Stores whose listing text can be sent standalone via API.
pub const SUPPORTED: [&str; 10] = [
    "huawei_android",
    "huawei_harmony",
    "appgallery_global",
    "honor",
    "app_store",
    "mac_app_store",
    "google_play",
    "samsung",
    "amazon",
    "microsoft",
];

/// Stores whose icon and screenshots can be uploaded & bound standalone via API.
pub const MEDIA_SUPPORTED: [&str; 9] = [
    "huawei_android",
    "huawei_harmony",
    "appgallery_global",
    "honor",
    "xiaomi",
    "app_store",
    "mac_app_store",
    "google_play",
    "samsung",
];

impl Text {
    pub fn get(&self, field: &str) -> Option<&String> {
        match field {
            "name" => self.name.as_ref(),
            "short_description" => self.short_description.as_ref(),
            "description" => self.description.as_ref(),
            "release_notes" => self.release_notes.as_ref(),
            _ => None,
        }
    }
    fn slot(&mut self, field: &str) -> Option<&mut Option<String>> {
        match field {
            "name" => Some(&mut self.name),
            "short_description" => Some(&mut self.short_description),
            "description" => Some(&mut self.description),
            "release_notes" => Some(&mut self.release_notes),
            _ => None,
        }
    }
}

/// `<client folder>/metadata/<app id>`.
pub fn app_dir(app_id: &str) -> PathBuf {
    crate::clients::active_dir().join("metadata").join(app_id)
}

/// Reads `<dir>/<store>/<lang>/*.txt`. A missing folder is an empty listing.
pub fn load(dir: &Path, store: &str) -> Listing {
    let mut out = Listing::new();
    let Ok(langs) = std::fs::read_dir(dir.join(store)) else { return out };
    for l in langs.flatten().filter(|e| e.path().is_dir()) {
        let lang = l.file_name().to_string_lossy().to_string();
        let mut t = Text::default();
        for f in FIELDS {
            if let Ok(s) = std::fs::read_to_string(l.path().join(format!("{f}.txt"))) {
                *t.slot(f).unwrap() = Some(s.trim_end_matches(['\n', '\r']).to_string());
            }
        }
        if t != Text::default() {
            out.insert(lang, t);
        }
    }
    out
}

/// Writes the listing's set fields as files (others are left alone).
pub fn save(dir: &Path, store: &str, listing: &Listing) -> Result<Vec<PathBuf>, String> {
    if !READABLE.contains(&store) || listing.keys().any(|lang| {
        lang.is_empty() || !lang.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    }) {
        return Err("Invalid listing store or language".into());
    }
    let mut written = vec![];
    for (lang, t) in listing {
        let d = dir.join(store).join(lang);
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        for f in FIELDS {
            if let Some(v) = t.get(f) {
                let p = d.join(format!("{f}.txt"));
                crate::private::write(&p, format!("{v}\n").as_bytes())?;
                written.push(p);
            }
        }
    }
    Ok(written)
}

/// One field that differs between the files and the store.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub lang: String,
    pub field: String,
    pub local: Option<String>,
    pub remote: Option<String>,
}

/// Fields set in `local` that differ from `remote`. Fields only the store
/// has are not changes: pushing never clears text.
pub fn diff(local: &Listing, remote: &Listing) -> Vec<Change> {
    let mut out = vec![];
    for (lang, l) in local {
        let r = remote.get(lang);
        for f in FIELDS {
            let lv = l.get(f);
            let rv = r.and_then(|r| r.get(f));
            if lv.is_some() && lv.map(|s| s.trim()) != rv.map(|s| s.trim()) {
                out.push(Change { lang: lang.clone(), field: f.into(), local: lv.cloned(), remote: rv.cloned() });
            }
        }
    }
    out
}

fn listing_target<'a>(app: &'a App, store: &str) -> Result<&'a str, StoreError> {
    if store == "amazon" {
        return app.store_app_id(store).ok_or_else(|| StoreError::new(ErrorKind::NoPackage, "Amazon App ID"));
    }
    app.package_for(store).ok_or_else(|| StoreError::new(ErrorKind::NoPackage, store.to_string()))
}

/// Listing reads on Google Play require opening a temporary edit, which may
/// invalidate an existing edit. Every shell must obtain specific consent.
pub fn pull(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, allow_google_edit: bool) -> Result<Listing, StoreError> {
    if store == "google_play" && !allow_google_edit {
        return Err(StoreError::new(ErrorKind::Local,
            "Google Play requires a temporary edit that may invalidate an open edit. Confirm with --allow-google-edit."));
    }
    if !READABLE.contains(&store) {
        return Err(StoreError::new(ErrorKind::Unsupported, format!("{store}'s listing text can't be read here yet")));
    }
    let pkg = listing_target(app, store)?;
    adapters::get_listing(vault, t, store, pkg)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PushPlan {
    pub store: String,
    pub changes: Vec<Change>,
    /// Rule findings for the new text (e.g. short description length).
    pub problems: Vec<String>,
    pub calls: Vec<PlannedCall>,
    /// Empty when there's nothing to send or something blocks it.
    pub confirm: String,
}

fn code(vault: &dyn Vault, app: &App, store: &str, changes: &[Change], remote:&Listing, lang:Option<&str>) -> Result<String, StoreError> {
    let mut h = Sha256::new();
    h.update(crate::release::target(vault, app, store).map_err(|e| StoreError::new(ErrorKind::Local, e))?);
    h.update(serde_json::to_vec(&(changes,remote,lang)).expect("listing fields"));
    Ok(hex::encode(&h.finalize()[..16]))
}

/// The text each changed language would end up with: the store's text
/// with the changed fields replaced.
fn merged(local: &Listing, remote: &Listing, changes: &[Change]) -> Listing {
    let mut out = Listing::new();
    for c in changes {
        let base = remote.get(&c.lang).cloned().unwrap_or_default();
        let e = out.entry(c.lang.clone()).or_insert(base);
        if let Some(v) = local.get(&c.lang).and_then(|l| l.get(&c.field)) {
            *e.slot(&c.field).unwrap() = Some(v.clone());
        }
    }
    out
}

/// Compares the files with the store and lists what a push would send.
/// Requires the same edit permission as a listing read.
pub fn plan_push(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, dir: &Path, allow_google_edit: bool) -> Result<PushPlan, StoreError> {
    plan_push_locale(vault,t,app,store,dir,allow_google_edit,None)
}

pub fn plan_push_locale(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, dir: &Path, allow_google_edit: bool, lang: Option<&str>) -> Result<PushPlan, StoreError> {
    if !SUPPORTED.contains(&store) {
        return Err(StoreError::new(ErrorKind::Unsupported, format!("{store} updates listing text during release, not standalone")));
    }
    if lang.is_some_and(|v|!crate::release::valid_locale(v)){return Err(StoreError::new(ErrorKind::Local,"Invalid listing language"))}
    let mut local = load(dir, store);
    if let Some(tag)=lang {local.retain(|l,_|l==tag);}
    if local.keys().any(|l| !crate::release::valid_locale(l)){return Err(StoreError::new(ErrorKind::Local,"Invalid listing language"))}
    let mut remote = pull(vault, t, app, store, allow_google_edit)?;
    if let Some(tag)=lang {remote.retain(|l,_|l==tag);}
    let changes = diff(&local, &remote);
    let mut problems = vec![];
    for c in changes.iter().filter(|c| c.field == "short_description") {
        let text = c.local.as_deref().unwrap_or("");
        for r in crate::precheck::check_short_description(text, Some(&[store.to_string()])) {
            if r.level == crate::precheck::Level::Fail {
                problems.push(format!("{} {}: {}", c.lang, r.rule_en, r.message_en));
            }
        }
    }
    let calls = if changes.is_empty() {
        vec![]
    } else {
        adapters::listing_calls(vault, store, &merged(&local, &remote, &changes))?
    };
    let confirm = if changes.is_empty() || !problems.is_empty() {
        String::new()
    } else {
        code(vault, app, store, &changes,&remote,lang)?
    };
    Ok(PushPlan {
        store: store.into(),
        changes,
        problems,
        calls,
        confirm,
    })
}

/// Sends the changed text, if `confirm` matches the plan made from the
/// same files and store text. One attempt.
pub fn push(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, dir: &Path, confirm: &str, allow_google_edit: bool) -> Result<usize, StoreError> {
    push_locale(vault,t,app,store,dir,confirm,allow_google_edit,None)
}

pub fn push_locale(vault: &dyn Vault, t: &dyn Transport, app: &App, store: &str, dir: &Path, confirm: &str, allow_google_edit: bool, lang: Option<&str>) -> Result<usize, StoreError> {
    if !SUPPORTED.contains(&store) {
        return Err(StoreError::new(ErrorKind::Unsupported, format!("{store} updates listing text during release, not standalone")));
    }
    if lang.is_some_and(|v|!crate::release::valid_locale(v)){return Err(StoreError::new(ErrorKind::Local,"Invalid listing language"))}
    let mut local = load(dir, store);
    if let Some(tag)=lang {local.retain(|l,_|l==tag);}
    if local.keys().any(|l| !crate::release::valid_locale(l)){return Err(StoreError::new(ErrorKind::Local,"Invalid listing language"))}
    let mut remote = pull(vault, t, app, store, allow_google_edit)?;
    if let Some(tag)=lang {remote.retain(|l,_|l==tag);}
    let changes = diff(&local, &remote);
    if changes.is_empty() {
        return Ok(0);
    }
    if confirm.is_empty() || confirm != code(vault, app, store, &changes,&remote,lang)? {
        return Err(StoreError::new(
            ErrorKind::Local,
            "the files or the store's text changed since the preview; preview again",
        ));
    }
    let pkg = listing_target(app, store)?;
    adapters::put_listing(vault, t, store, pkg, &merged(&local, &remote, &changes))?;
    Ok(changes.len())
}

// ---------- local media assets (icon + screenshots) ----------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaFile {
    pub name: String,
    pub path: String,
    pub size: u64,
    pub width: u32,
    pub height: u32,
    /// "png", "jpeg", or "webp"
    pub format: String,
    pub sha256: String,
    /// "portrait", "landscape", or "square"
    pub orientation: String,
    /// Base64 data URL for direct preview in the desktop UI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MediaAssets {
    pub dir: String,
    pub icon: Option<MediaFile>,
    pub screenshots: Vec<MediaFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaCheck {
    pub store: String,
    pub store_zh: String,
    pub store_en: String,
    pub can_sync_now: bool,
    pub level: crate::precheck::Level,
    pub issues_zh: Vec<String>,
    pub issues_en: Vec<String>,
    #[serde(default)]
    pub warnings_zh: Vec<String>,
    #[serde(default)]
    pub warnings_en: Vec<String>,
    #[serde(default)]
    pub notes_zh: Vec<String>,
    #[serde(default)]
    pub notes_en: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaPushPlan {
    pub store: String,
    pub lang: String,
    pub problems: Vec<String>,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub notes: Vec<String>,
    pub calls: Vec<PlannedCall>,
    pub confirm: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_icon: Option<MediaFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preview_screenshots: Vec<MediaFile>,
}

fn media_dir(app_dir: &Path) -> PathBuf {
    app_dir.join("media")
}

fn screenshots_dir(app_dir: &Path) -> PathBuf {
    media_dir(app_dir).join("screenshots")
}

/// Pure-Rust PNG/JPEG/WebP header parser returning `(format, width, height)`.
pub fn image_info(bytes: &[u8]) -> Option<(&'static str, u32, u32)> {
    // PNG: 8-byte signature + IHDR chunk (length 4, "IHDR" 4, width 4, height 4)
    if bytes.len() >= 24 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return Some(("png", w, h));
    }
    // JPEG: SOI (FF D8) followed by marker segments; SOF0..SOF3 / SOF5..SOF7 / SOF9..SOF11 / SOF13..SOF15
    if bytes.len() >= 4 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
        let mut i = 2usize;
        while i + 4 <= bytes.len() {
            while i < bytes.len() && bytes[i] != 0xFF {
                i += 1;
            }
            while i < bytes.len() && bytes[i] == 0xFF {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }
            let marker = bytes[i];
            i += 1;
            if marker == 0xD9 || marker == 0xDA {
                break;
            }
            if (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
                continue;
            }
            if i + 2 > bytes.len() {
                break;
            }
            let len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
            if len < 2 || i + len > bytes.len() {
                break;
            }
            let is_sof = matches!(
                marker,
                0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
            );
            if is_sof && len >= 7 {
                let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                return Some(("jpeg", w, h));
            }
            i += len;
        }
    }
    None
}

fn inspect_media_file(path: &Path, include_preview: bool) -> Result<MediaFile, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (format, width, height) = image_info(&bytes).ok_or_else(|| "仅支持 PNG 或 JPG/JPEG 图片".to_string())?;
    let sha256 = hex::encode(Sha256::digest(&bytes));
    let orientation = if width == height {
        "square"
    } else if width > height {
        "landscape"
    } else {
        "portrait"
    }
    .to_string();
    let data_url = if include_preview && bytes.len() <= 8 * 1024 * 1024 {
        use base64::Engine;
        let mime = if format == "png" { "image/png" } else { "image/jpeg" };
        Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
    } else {
        None
    };
    Ok(MediaFile {
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        path: path.display().to_string(),
        size: bytes.len() as u64,
        width,
        height,
        format: format.to_string(),
        sha256,
        orientation,
        data_url,
    })
}

pub fn load_media(app_dir: &Path, include_preview: bool) -> MediaAssets {
    let mdir = media_dir(app_dir);
    let mut icon = None;
    for ext in ["png", "jpg", "jpeg"] {
        let p = mdir.join(format!("icon.{ext}"));
        if p.is_file() {
            if let Ok(mf) = inspect_media_file(&p, include_preview) {
                icon = Some(mf);
                break;
            }
        }
    }
    let mut screenshots = vec![];
    if let Ok(entries) = std::fs::read_dir(screenshots_dir(app_dir)) {
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        for p in files {
            if let Ok(mf) = inspect_media_file(&p, include_preview) {
                screenshots.push(mf);
            }
        }
    }
    MediaAssets {
        dir: mdir.display().to_string(),
        icon,
        screenshots,
    }
}

pub fn set_icon_from_bytes(app_dir: &Path, bytes: &[u8]) -> Result<MediaAssets, String> {
    let (fmt, _, _) = image_info(bytes).ok_or_else(|| "图标仅支持 PNG 或 JPG/JPEG 格式".to_string())?;
    let mdir = media_dir(app_dir);
    std::fs::create_dir_all(&mdir).map_err(|e| e.to_string())?;
    for ext in ["png", "jpg", "jpeg"] {
        let _ = std::fs::remove_file(mdir.join(format!("icon.{ext}")));
    }
    let ext = if fmt == "png" { "png" } else { "jpg" };
    std::fs::write(mdir.join(format!("icon.{ext}")), bytes).map_err(|e| e.to_string())?;
    Ok(load_media(app_dir, true))
}

pub fn set_icon_from_path(app_dir: &Path, src: &Path) -> Result<MediaAssets, String> {
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    set_icon_from_bytes(app_dir, &bytes)
}

pub fn remove_icon(app_dir: &Path) -> MediaAssets {
    let mdir = media_dir(app_dir);
    for ext in ["png", "jpg", "jpeg"] {
        let _ = std::fs::remove_file(mdir.join(format!("icon.{ext}")));
    }
    load_media(app_dir, true)
}

pub fn add_screenshots_from_bytes(app_dir: &Path, files: &[(String, Vec<u8>)]) -> Result<MediaAssets, String> {
    let sdir = screenshots_dir(app_dir);
    std::fs::create_dir_all(&sdir).map_err(|e| e.to_string())?;
    let mut order = load_media(app_dir, false).screenshots.len() + 1;
    for (raw_name, bytes) in files {
        let (fmt, _, _) = image_info(bytes).ok_or_else(|| format!("{raw_name} 不是有效的 PNG/JPG 图片"))?;
        let ext = if fmt == "png" { "png" } else { "jpg" };
        let stem = Path::new(raw_name)
            .file_stem()
            .map(|s| s.to_string_lossy().chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(24).collect::<String>())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "shot".to_string());
        let mut name = format!("{order:02}_{stem}.{ext}");
        while sdir.join(&name).exists() {
            order += 1;
            name = format!("{order:02}_{stem}.{ext}");
        }
        std::fs::write(sdir.join(&name), bytes).map_err(|e| e.to_string())?;
        order += 1;
    }
    Ok(load_media(app_dir, true))
}

pub fn add_screenshots_from_paths(app_dir: &Path, srcs: &[PathBuf]) -> Result<MediaAssets, String> {
    let mut items = Vec::with_capacity(srcs.len());
    for src in srcs {
        let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
        let name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "shot.png".to_string());
        items.push((name, bytes));
    }
    add_screenshots_from_bytes(app_dir, &items)
}

pub fn remove_screenshot(app_dir: &Path, file_name: &str) -> Result<MediaAssets, String> {
    if file_name.contains(['/', '\\']) || file_name.starts_with('.') {
        return Err("invalid file name".into());
    }
    let p = screenshots_dir(app_dir).join(file_name);
    if p.is_file() {
        std::fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    Ok(load_media(app_dir, true))
}

fn icon_target_for_store(store: &str) -> Option<(u32, u64, bool)> {
    // Returns (target_px, max_bytes, allow_jpeg_fallback)
    match store {
        "honor" => Some((512, 200 * 1024, true)),
        // Huawei AppGallery Connect app-file-info strictly requires 216x216 PNG (<=500KB).
        "huawei_android" | "huawei_harmony" | "appgallery_global" => Some((216, 500 * 1024, false)),
        "oppo" | "vivo" | "xiaomi" | "meizu" => Some((512, 2 * 1024 * 1024, false)),
        "google_play" | "samsung" => Some((512, 1024 * 1024, false)),
        _ => None,
    }
}

fn screenshot_target_for_store(store: &str, orientation: &str) -> Option<(Option<(u32, u32)>, u64)> {
    // Returns (optional exact (w, h), max_bytes)
    match store {
        "honor" => {
            let dims = if orientation == "landscape" { (1920, 1080) } else { (1080, 1920) };
            Some((Some(dims), 5 * 1024 * 1024))
        }
        "huawei_android" | "huawei_harmony" | "appgallery_global" => {
            let dims = if orientation == "landscape" { (1920, 1080) } else { (1080, 1920) };
            Some((Some(dims), 2 * 1024 * 1024))
        }
        "xiaomi" | "oppo" | "meizu" => {
            let dims = if orientation == "landscape" { (1920, 1080) } else { (1080, 1920) };
            Some((Some(dims), 5 * 1024 * 1024))
        }
        "google_play" | "samsung" => {
            let dims = if orientation == "landscape" { (1920, 1080) } else { (1080, 1920) };
            Some((Some(dims), 8 * 1024 * 1024))
        }
        "app_store" => {
            let dims = if orientation == "landscape" { (2796, 1290) } else { (1290, 2796) };
            Some((Some(dims), 10 * 1024 * 1024))
        }
        "mac_app_store" => Some((Some((1280, 800)), 10 * 1024 * 1024)),
        _ => None,
    }
}

fn encode_png(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    use image::codecs::png::PngEncoder;
    use image::ImageEncoder;
    let rgba = img.to_rgba8();
    let mut buf = Vec::new();
    PngEncoder::new(&mut buf)
        .write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("PNG 编码失败：{e}"))?;
    Ok(buf)
}

fn encode_jpeg(img: &image::DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    use image::codecs::jpeg::JpegEncoder;
    use image::ImageEncoder;
    let rgb = img.to_rgb8();
    let mut buf = Vec::new();
    JpegEncoder::new_with_quality(&mut buf, quality)
        .write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("JPEG 编码失败：{e}"))?;
    Ok(buf)
}

fn encode_under_limit(
    img: &image::DynamicImage,
    prefer_png: bool,
    max_bytes: u64,
    allow_jpeg_fallback: bool,
) -> Result<(Vec<u8>, &'static str), String> {
    if prefer_png {
        let png = encode_png(img)?;
        if png.len() as u64 <= max_bytes || !allow_jpeg_fallback {
            return Ok((png, "png"));
        }
    }
    for q in [92u8, 85, 78, 70, 60] {
        let jpg = encode_jpeg(img, q)?;
        if jpg.len() as u64 <= max_bytes {
            return Ok((jpg, "jpg"));
        }
    }
    let jpg = encode_jpeg(img, 55)?;
    Ok((jpg, "jpg"))
}

fn write_adapted_file(out_dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<MediaFile, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| e.to_string())?;
    let name = format!("{stem}.{ext}");
    let path = out_dir.join(&name);
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let (fmt, width, height) = image_info(bytes).ok_or_else(|| "无法读取适配后的图片尺寸".to_string())?;
    let sha256 = hex::encode(Sha256::digest(bytes));
    let orientation = if width == height {
        "square"
    } else if width > height {
        "landscape"
    } else {
        "portrait"
    }
    .to_string();
    Ok(MediaFile {
        name,
        path: path.to_string_lossy().into_owned(),
        size: bytes.len() as u64,
        width,
        height,
        format: fmt.to_string(),
        sha256,
        orientation,
        data_url: None,
    })
}

/// Adapts an icon for `store` without mutating the master asset.
/// Writes the adapted copy under `media/.adapted/<store>/` only when conversion is needed.
pub fn prepare_icon_for_store(app_dir: &Path, store: &str, icon: &MediaFile) -> Result<MediaFile, String> {
    let Some((target, max_bytes, allow_jpeg)) = icon_target_for_store(store) else {
        return Ok(icon.clone());
    };
    let exact_ok = icon.width == target
        && icon.height == target
        && icon.size <= max_bytes
        && (allow_jpeg || icon.format == "png");
    if exact_ok {
        return Ok(icon.clone());
    }

    let raw = std::fs::read(&icon.path).map_err(|e| format!("读取图标失败：{e}"))?;
    let img = image::load_from_memory(&raw).map_err(|e| format!("解码图标失败：{e}"))?;
    let resized = if img.width() == target && img.height() == target {
        img
    } else {
        img.resize_to_fill(target, target, image::imageops::FilterType::Lanczos3)
    };
    let (bytes, ext) = encode_under_limit(&resized, true, max_bytes, allow_jpeg)?;
    let out_dir = media_dir(app_dir).join(".adapted").join(store);
    write_adapted_file(&out_dir, "icon", ext, &bytes)
}

/// Scales a screenshot to exact `(tw, th)` without cropping text or UI when aspect ratios differ
/// (e.g. 9:16 Android -> 19.5:9 App Store 1290x2796): fits proportionally and extends the edge pixels.
fn fit_screenshot_no_crop(img: &image::DynamicImage, tw: u32, th: u32) -> image::DynamicImage {
    let src_ar = img.width() as f64 / img.height().max(1) as f64;
    let dst_ar = tw as f64 / th.max(1) as f64;
    if (src_ar / dst_ar - 1.0).abs() <= 0.03 {
        return img.resize_to_fill(tw, th, image::imageops::FilterType::Lanczos3);
    }
    let fitted = img
        .resize(tw, th, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (fw, fh) = fitted.dimensions();
    let ox = (tw.saturating_sub(fw)) / 2;
    let oy = (th.saturating_sub(fh)) / 2;
    let mut canvas = image::RgbaImage::new(tw, th);
    for y in 0..th {
        let sy = y.saturating_sub(oy).min(fh.saturating_sub(1));
        for x in 0..tw {
            let sx = x.saturating_sub(ox).min(fw.saturating_sub(1));
            canvas.put_pixel(x, y, *fitted.get_pixel(sx, sy));
        }
    }
    image::DynamicImage::ImageRgba8(canvas)
}

/// Adapts a screenshot for `store` without mutating the master asset.
pub fn prepare_screenshot_for_store(app_dir: &Path, store: &str, sc: &MediaFile) -> Result<MediaFile, String> {
    let Some((target_dims, max_bytes)) = screenshot_target_for_store(store, &sc.orientation) else {
        return Ok(sc.clone());
    };
    let min_res_store = matches!(store, "huawei_android" | "huawei_harmony" | "appgallery_global" | "xiaomi" | "oppo" | "meizu" | "google_play" | "samsung");
    let dims_ok = match target_dims {
        Some(_) if min_res_store => {
            if sc.orientation == "landscape" {
                sc.width >= 1280 && sc.height >= 720
            } else {
                sc.width >= 720 && sc.height >= 1280
            }
        }
        Some((tw, th)) => sc.width == tw && sc.height == th,
        None => true,
    };
    if dims_ok && sc.size <= max_bytes {
        return Ok(sc.clone());
    }

    let raw = std::fs::read(&sc.path).map_err(|e| format!("读取截图 {} 失败：{e}", sc.name))?;
    let img = image::load_from_memory(&raw).map_err(|e| format!("解码截图 {} 失败：{e}", sc.name))?;
    let processed = match target_dims {
        Some((tw, th)) if img.width() != tw || img.height() != th => {
            fit_screenshot_no_crop(&img, tw, th)
        }
        _ => img,
    };
    let prefer_png = sc.format == "png";
    let (bytes, ext) = encode_under_limit(&processed, prefer_png, max_bytes, true)?;
    let stem = Path::new(&sc.name)
        .file_stem()
        .and_then(|x| x.to_str())
        .unwrap_or("screenshot");
    let out_dir = media_dir(app_dir).join(".adapted").join(store);
    write_adapted_file(&out_dir, stem, ext, &bytes)
}

/// Prepares store-compliant icon and screenshots in `media/.adapted/<store>/` before upload.
pub fn prepare_media_for_store(
    app_dir: &Path,
    store: &str,
    icon: Option<&MediaFile>,
    screenshots: &[MediaFile],
) -> Result<(Option<MediaFile>, Vec<MediaFile>), StoreError> {
    let adapted_icon = match icon {
        Some(ic) => Some(
            prepare_icon_for_store(app_dir, store, ic)
                .map_err(|e| StoreError::new(ErrorKind::Local, e))?,
        ),
        None => None,
    };
    let mut adapted_shots = Vec::with_capacity(screenshots.len());
    for sc in screenshots {
        adapted_shots.push(
            prepare_screenshot_for_store(app_dir, store, sc)
                .map_err(|e| StoreError::new(ErrorKind::Local, e))?,
        );
    }
    Ok((adapted_icon, adapted_shots))
}

pub fn check_media(assets: &MediaAssets, stores: &[String]) -> Vec<MediaCheck> {
    use crate::precheck::Level;
    let mut out = vec![];
    for id in stores {
        let Some(s) = crate::store::find(id) else { continue };
        let can_sync_now = MEDIA_SUPPORTED.contains(&id.as_str());
        let mut iz = vec![];
        let mut ie = vec![];
        let mut wz = vec![];
        let mut we = vec![];
        let mut nz = vec![];
        let mut ne = vec![];

        // Icon checks (auto-adapted on upload; only small-image upscaling warns)
        if let Some(ic) = &assets.icon {
            if let Some((target, max_bytes, _)) = icon_target_for_store(id) {
                let dims_ok = ic.width == target && ic.height == target;
                let size_ok = ic.size <= max_bytes;
                if !dims_ok || !size_ok {
                    if ic.width < target || ic.height < target {
                        wz.push(format!(
                            "图标原图偏小（{}×{}），上传时将自动放大至 {target}×{target}，建议换高清原图",
                            ic.width, ic.height
                        ));
                        we.push(format!(
                            "Icon is small ({}×{}); will upscale to {target}×{target} on upload",
                            ic.width, ic.height
                        ));
                    } else {
                        let kb_note_zh = if !size_ok { format!("并压缩至 ≤{}KB", max_bytes / 1024) } else { String::new() };
                        let kb_note_en = if !size_ok { format!(" (≤{}KB)", max_bytes / 1024) } else { String::new() };
                        nz.push(format!(
                            "图标上传时将自动缩放到 {target}×{target}{kb_note_zh}（原图 {}×{}）",
                            ic.width, ic.height
                        ));
                        ne.push(format!(
                            "Icon will auto-resize to {target}×{target}{kb_note_en} on upload (source {}×{})",
                            ic.width, ic.height
                        ));
                    }
                }
            }
        }

        // Screenshot checks
        if !assets.screenshots.is_empty() {
            let n = assets.screenshots.len();
            let has_port = assets.screenshots.iter().any(|x| x.orientation == "portrait");
            let has_land = assets.screenshots.iter().any(|x| x.orientation == "landscape");
            if has_port && has_land {
                iz.push("截图不能横竖屏混用（需全部竖屏或全部横屏）".into());
                ie.push("Screenshots cannot mix portrait and landscape".into());
            }
            match id.as_str() {
                "honor" => {
                    if !(3..=5).contains(&n) {
                        iz.push(format!("荣耀需要 3–5 张截图（当前 {n} 张）"));
                        ie.push(format!("Honor requires 3–5 screenshots (got {n})"));
                    }
                    let mut downscale_n = 0usize;
                    let mut upscale_names: Vec<String> = vec![];
                    for sc in &assets.screenshots {
                        let (tw, th) = if sc.orientation == "landscape" { (1920, 1080) } else { (1080, 1920) };
                        let ok_dim = sc.width == tw && sc.height == th;
                        let ok_size = sc.size <= 5 * 1024 * 1024;
                        if !ok_dim || !ok_size {
                            if sc.width < tw || sc.height < th {
                                upscale_names.push(format!("{} ({}×{})", sc.name, sc.width, sc.height));
                            } else {
                                downscale_n += 1;
                            }
                        }
                    }
                    if downscale_n > 0 {
                        nz.push(format!("{downscale_n} 张截图上传时将自动适配为 1080×1920 / 1920×1080"));
                        ne.push(format!("{downscale_n} screenshot(s) will auto-resize to 1080×1920 / 1920×1080 on upload"));
                    }
                    if !upscale_names.is_empty() {
                        wz.push(format!(
                            "{} 张截图原图偏小，上传时将自动放大至 1080×1920（可能发糊，建议换高清图）：{}",
                            upscale_names.len(),
                            upscale_names.join("、")
                        ));
                        we.push(format!(
                            "{} screenshot(s) are smaller than 1080×1920 and will be upscaled (may look blurry): {}",
                            upscale_names.len(),
                            upscale_names.join(", ")
                        ));
                    }
                }
                "huawei_android" | "huawei_harmony" | "appgallery_global" => {
                    if !(3..=5).contains(&n) {
                        iz.push(format!("华为建议 3–5 张截图（当前 {n} 张）"));
                        ie.push(format!("Huawei expects 3–5 screenshots (got {n})"));
                    }
                    let mut upscale_names: Vec<String> = vec![];
                    for sc in &assets.screenshots {
                        let too_small = if sc.orientation == "landscape" {
                            sc.width < 1280 || sc.height < 720
                        } else {
                            sc.width < 720 || sc.height < 1280
                        };
                        if too_small {
                            upscale_names.push(format!("{} ({}×{})", sc.name, sc.width, sc.height));
                        }
                    }
                    if !upscale_names.is_empty() {
                        wz.push(format!(
                            "{} 张截图分辨率偏低，上传时将自动放大至 1080×1920（可能发糊，建议换高清图）：{}",
                            upscale_names.len(),
                            upscale_names.join("、")
                        ));
                        we.push(format!(
                            "{} screenshot(s) are below Huawei minimum resolution and will be upscaled: {}",
                            upscale_names.len(),
                            upscale_names.join(", ")
                        ));
                    }
                    let over = assets.screenshots.iter().filter(|sc| sc.size > 2 * 1024 * 1024).count();
                    if over > 0 {
                        nz.push(format!("{over} 张截图超过 2MB，上传时将自动压缩"));
                        ne.push(format!("{over} screenshot(s) exceed 2MB and will auto-compress on upload"));
                    }
                }
                "xiaomi" => {
                    if !(3..=5).contains(&n) {
                        iz.push(format!("小米需要 3–5 张截图（当前 {n} 张）"));
                        ie.push(format!("Xiaomi requires 3–5 screenshots (got {n})"));
                    }
                    let mut upscale_names: Vec<String> = vec![];
                    for sc in &assets.screenshots {
                        let too_small = if sc.orientation == "landscape" {
                            sc.width < 1280 || sc.height < 720
                        } else {
                            sc.width < 720 || sc.height < 1280
                        };
                        if too_small {
                            upscale_names.push(format!("{} ({}×{})", sc.name, sc.width, sc.height));
                        }
                    }
                    if !upscale_names.is_empty() {
                        wz.push(format!(
                            "{} 张截图分辨率偏低，上传时将自动放大至 1080×1920（可能发糊，建议换高清图）：{}",
                            upscale_names.len(),
                            upscale_names.join("、")
                        ));
                        we.push(format!(
                            "{} screenshot(s) are below Xiaomi recommended resolution and will be upscaled: {}",
                            upscale_names.len(),
                            upscale_names.join(", ")
                        ));
                    }
                    nz.push("小米无草稿箱，独立同步后将直接进入小米资料审核".into());
                    ne.push("Xiaomi has no draft state; syncing submits directly for review".into());
                }
                "oppo" | "vivo" | "meizu" => {
                    if !(3..=5).contains(&n) {
                        iz.push(format!("建议 3–5 张截图（当前 {n} 张）"));
                        ie.push(format!("3–5 screenshots expected (got {n})"));
                    }
                    if id == "oppo" {
                        nz.push("OPPO 素材将在提交新版本时自动适配并随安装包一并上传".into());
                        ne.push("OPPO media auto-adapts and uploads together during release submission".into());
                    } else if id == "meizu" {
                        nz.push("魅族素材将在提交新版本时自动适配并随安装包一并上传".into());
                        ne.push("Meizu media auto-adapts and uploads together during release submission".into());
                    }
                }
                "google_play" => {
                    if !(2..=8).contains(&n) {
                        iz.push(format!("Google Play 建议 2–8 张手机截图（当前 {n} 张）"));
                        ie.push(format!("Google Play expects 2–8 phone screenshots (got {n})"));
                    }
                }
                "samsung" => {
                    if !(4..=8).contains(&n) {
                        iz.push(format!("Samsung Galaxy Store 建议 4–8 张截图（当前 {n} 张）"));
                        ie.push(format!("Samsung Galaxy Store expects 4–8 screenshots (got {n})"));
                    }
                }
                "app_store" | "mac_app_store" => {
                    if !(1..=10).contains(&n) {
                        iz.push(format!("App Store 需 1–10 张截图（当前 {n} 张）"));
                        ie.push(format!("App Store requires 1–10 screenshots (got {n})"));
                    }
                    nz.push("App Store 图标由 IPA/PKG 安装包内嵌提供，独立素材同步仅上传截屏并需存在「准备提交」版本".into());
                    ne.push("App Store icons come from the uploaded app bundle; media sync uploads screenshots to a PREPARE_FOR_SUBMISSION version".into());
                }
                _ => {}
            }
        }

        let level = if assets.icon.is_none() && assets.screenshots.is_empty() {
            Level::Skip
        } else if !iz.is_empty() {
            Level::Fail
        } else if !wz.is_empty() {
            Level::Warn
        } else {
            Level::Pass
        };
        out.push(MediaCheck {
            store: s.id.to_string(),
            store_zh: s.name_zh.to_string(),
            store_en: s.name_en.to_string(),
            can_sync_now,
            level,
            issues_zh: iz,
            issues_en: ie,
            warnings_zh: wz,
            warnings_en: we,
            notes_zh: nz,
            notes_en: ne,
        });
    }
    out
}

fn media_confirm_code(
    vault: &dyn Vault,
    app: &App,
    store: &str,
    lang: &str,
    icon: Option<&MediaFile>,
    screenshots: &[MediaFile],
) -> Result<String, StoreError> {
    let mut h = Sha256::new();
    h.update(crate::release::target(vault, app, store).map_err(|e| StoreError::new(ErrorKind::Local, e))?);
    h.update([icon.is_some() as u8]);
    h.update(store.as_bytes());
    h.update(lang.as_bytes());
    if let Some(i) = icon {
        h.update(i.sha256.as_bytes());
    }
    for s in screenshots {
        h.update(s.sha256.as_bytes());
    }
    Ok(hex::encode(&h.finalize()[..16]))
}

pub fn plan_media_push(
    vault: &dyn Vault,
    app: &App,
    store: &str,
    dir: &Path,
    lang: &str,
    include_icon: bool,
    include_screenshots: bool,
) -> Result<MediaPushPlan, StoreError> {
    if !crate::release::valid_locale(lang) {return Err(StoreError::new(ErrorKind::Local,"Invalid media language"))}
    if !MEDIA_SUPPORTED.contains(&store) {
        return Err(StoreError::new(
            ErrorKind::Unsupported,
            format!("{store} 不支持独立同步图片，请在发版时随包更新"),
        ));
    }
    let _ = app.package_for(store).ok_or_else(|| StoreError::new(ErrorKind::NoPackage, store.to_string()))?;
    let assets = load_media(dir, false);
    let icon = if include_icon { assets.icon.as_ref() } else { None };
    let screenshots = if include_screenshots { assets.screenshots.as_slice() } else { &[] };
    if icon.is_none() && screenshots.is_empty() {
        return Err(StoreError::new(ErrorKind::Local, "请先选择要同步的图标或截图"));
    }
    let filtered = MediaAssets {
        dir: assets.dir.clone(),
        icon: icon.cloned(),
        screenshots: screenshots.to_vec(),
    };
    let checks = check_media(&filtered, &[store.to_string()]);
    let mut problems = vec![];
    let mut warnings = vec![];
    let mut notes = vec![];
    for c in checks {
        problems.extend(c.issues_zh);
        warnings.extend(c.warnings_zh);
        notes.extend(c.notes_zh);
    }
    let calls = adapters::media_calls(vault, store, lang, icon, screenshots)?;
    let confirm = if problems.is_empty() {
        media_confirm_code(vault, app, store, lang, icon, screenshots)?
    } else {
        String::new()
    };
    let attach_preview = |m: &mut MediaFile| {
        if m.data_url.is_some() {
            return;
        }
        if let Ok(bytes) = std::fs::read(&m.path) {
            if bytes.len() <= 10 * 1024 * 1024 {
                use base64::Engine;
                let mime = match m.format.as_str() {
                    "jpeg" => "image/jpeg",
                    "webp" => "image/webp",
                    _ => "image/png",
                };
                m.data_url = Some(format!(
                    "data:{mime};base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(&bytes)
                ));
            }
        }
    };
    let (preview_icon, preview_screenshots) = if problems.is_empty() {
        let icon_for_store = if matches!(store, "app_store" | "mac_app_store") {
            None
        } else {
            icon
        };
        match prepare_media_for_store(dir, store, icon_for_store, screenshots) {
            Ok((mut pi, mut ps)) => {
                if let Some(ref mut ic) = pi {
                    attach_preview(ic);
                }
                for sc in &mut ps {
                    attach_preview(sc);
                }
                (pi, ps)
            }
            Err(_) => (None, vec![]),
        }
    } else {
        (None, vec![])
    };
    Ok(MediaPushPlan {
        store: store.into(),
        lang: lang.into(),
        problems,
        warnings,
        notes,
        calls,
        confirm,
        preview_icon,
        preview_screenshots,
    })
}

pub fn push_media(
    vault: &dyn Vault,
    t: &dyn Transport,
    app: &App,
    store: &str,
    dir: &Path,
    lang: &str,
    include_icon: bool,
    include_screenshots: bool,
    confirm: &str,
) -> Result<usize, StoreError> {
    if !crate::release::valid_locale(lang) {return Err(StoreError::new(ErrorKind::Local,"Invalid media language"))}
    if !MEDIA_SUPPORTED.contains(&store) {
        return Err(StoreError::new(
            ErrorKind::Unsupported,
            format!("{store} 不支持独立同步图片"),
        ));
    }
    let pkg = app.package_for(store).ok_or_else(|| StoreError::new(ErrorKind::NoPackage, store.to_string()))?;
    let assets = load_media(dir, false);
    let icon = if include_icon { assets.icon.as_ref() } else { None };
    let screenshots = if include_screenshots { assets.screenshots.as_slice() } else { &[] };
    if icon.is_none() && screenshots.is_empty() {
        return Ok(0);
    }
    let expected = media_confirm_code(vault, app, store, lang, icon, screenshots)?;
    if confirm.is_empty() || confirm != expected {
        return Err(StoreError::new(ErrorKind::Local, "图片列表已变化，请重新预览"));
    }
    let (adapted_icon, adapted_shots) = prepare_media_for_store(dir, store, icon, screenshots)?;
    adapters::put_media(vault, t, store, pkg, lang, adapted_icon.as_ref(), &adapted_shots)?;
    record_media_sync(dir, store, lang, icon, screenshots);
    Ok(usize::from(icon.is_some()) + screenshots.len())
}

// ---------- per-store media sync state & diff ----------

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SyncRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_sha256: Option<String>,
    #[serde(default)]
    pub screenshots_sha256: Vec<String>,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaDiff {
    pub store: String,
    pub has_local: bool,
    pub has_icon: bool,
    pub screenshot_count: usize,
    pub icon_changed: bool,
    pub screenshots_changed: bool,
    pub changed: bool,
    /// "auto" (huawei/honor), "icon_only" (xiaomi), or "console_only" (oppo/vivo/etc.)
    pub sync_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced_at: Option<u64>,
    #[serde(default)]
    pub issues_zh: Vec<String>,
    #[serde(default)]
    pub issues_en: Vec<String>,
}

fn sync_state_path(app_dir: &Path) -> PathBuf {
    media_dir(app_dir).join("sync_state.json")
}

pub fn load_sync_state(app_dir: &Path) -> BTreeMap<String, SyncRecord> {
    std::fs::read_to_string(sync_state_path(app_dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn record_media_sync(
    app_dir: &Path,
    store: &str,
    lang: &str,
    icon: Option<&MediaFile>,
    screenshots: &[MediaFile],
) {
    let _lock=match crate::private::lock(&sync_state_path(app_dir).with_extension("lock"),true){Ok(l)=>l,Err(_)=>return};
    let mut map = load_sync_state(app_dir);
    let key=sync_key(store,lang);
    let old=map.get(store).filter(|r|r.lang==lang).cloned().unwrap_or_default();
    let rec = map.entry(key).or_insert(old);
    if let Some(ic) = icon {
        rec.icon_sha256 = Some(ic.sha256.clone());
    }
    if !screenshots.is_empty() {
        rec.screenshots_sha256 = screenshots.iter().map(|s| s.sha256.clone()).collect();
    }
    if !lang.is_empty() {
        rec.lang = lang.to_string();
    }
    rec.at = crate::cache::now();
    let p = sync_state_path(app_dir);
    if let Some(parent) = p.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&map) {
        let _ = crate::private::write(&p, json.as_bytes());
    }
}

fn sync_key(store:&str,lang:&str)->String {
    if matches!(store,"app_store"|"mac_app_store"|"google_play"|"huawei_android"|"huawei_harmony"|"appgallery_global"|"honor"){
        format!("{store}@{lang}")
    }else{store.to_owned()}
}
pub fn diff_media_sync(app_dir:&Path,store:&str)->MediaDiff{
    diff_media_sync_for(app_dir,store,"zh-CN")
}
pub fn diff_media_sync_for(app_dir: &Path, store: &str, lang:&str) -> MediaDiff {
    let assets = load_media(app_dir, false);
    let state = load_sync_state(app_dir);
    let prev = state.get(&sync_key(store,lang)).or_else(||state.get(store).filter(|r|r.lang==lang));
    let has_icon = assets.icon.is_some();
    let screenshot_count = assets.screenshots.len();
    let has_local = has_icon || screenshot_count > 0;

    let icon_changed = assets
        .icon
        .as_ref()
        .is_some_and(|ic| prev.and_then(|r| r.icon_sha256.as_deref()) != Some(ic.sha256.as_str()));
    let local_shots: Vec<&str> = assets.screenshots.iter().map(|s| s.sha256.as_str()).collect();
    let screenshots_changed = !assets.screenshots.is_empty()
        && prev
            .map(|r| r.screenshots_sha256.iter().map(|s| s.as_str()).collect::<Vec<_>>() != local_shots)
            .unwrap_or(true);

    let sync_mode = if MEDIA_SUPPORTED.contains(&store) || store == "oppo" || store == "meizu" {
        "auto"
    } else {
        "console_only"
    }
    .to_string();

    let (issues_zh, issues_en) = check_media(&assets, &[store.to_string()])
        .into_iter()
        .next()
        .map(|c| (c.issues_zh, c.issues_en))
        .unwrap_or_default();

    MediaDiff {
        store: store.to_string(),
        has_local,
        has_icon,
        screenshot_count,
        icon_changed,
        screenshots_changed,
        changed: icon_changed || screenshots_changed,
        sync_mode,
        last_synced_at: prev.map(|r| r.at).filter(|&t| t > 0),
        issues_zh,
        issues_en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("apprecch-meta-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn text(name: &str, short: &str) -> Text {
        Text { name: Some(name.into()), short_description: Some(short.into()), ..Default::default() }
    }

    #[test]
    fn google_listing_access_requires_consent_before_account_or_network_access() {
        let t = crate::http::MockTransport::new(|_| panic!("no request expected"));
        let v = crate::creds::MemoryVault::default();
        let app = App { android_package: "org.example.app".into(), ..Default::default() };
        let dir = std::env::temp_dir();
        for e in [
            pull(&v, &t, &app, "google_play", false).unwrap_err(),
            plan_push(&v, &t, &app, "google_play", &dir, false).unwrap_err(),
            push(&v, &t, &app, "google_play", &dir, "preview", false).unwrap_err(),
        ] {
            assert_eq!(e.kind, ErrorKind::Local);
        }
        assert_eq!(pull(&v, &t, &app, "google_play", true).unwrap_err().kind, ErrorKind::NotConfigured);
        assert!(save(&dir, "unknown", &Listing::new()).is_err());
    }

    #[test]
    fn files_round_trip_and_diff() {
        let d = tmp("rt");
        let mut l = Listing::new();
        l.insert("zh-CN".into(), text("轻记账", "记账更轻松"));
        save(&d, "honor", &l).unwrap();
        assert_eq!(load(&d, "honor"), l);
        assert!(load(&d, "xiaomi").is_empty());

        let mut remote = Listing::new();
        remote.insert("zh-CN".into(), Text { description: Some("长描述".into()), ..text("轻记账", "旧的一句话") });
        let ch = diff(&l, &remote);
        assert_eq!(ch.len(), 1);
        assert_eq!(ch[0].field, "short_description");
        // The store's description stays as it is.
        let m = merged(&l, &remote, &ch);
        assert_eq!(m["zh-CN"].description.as_deref(), Some("长描述"));
        assert!(save(&d, "honor", &BTreeMap::from([("../x".to_string(), Text::default())])).is_err());
    }

    #[test]
    fn push_needs_the_code_and_keeps_the_store_text() {
        use crate::http::{Body, MockTransport};
        let v = crate::adapters::testutil::vault("honor", &[("client_id", "cid"), ("client_secret", "sec-456789")]);
        let t = MockTransport::new(|req| {
            MockTransport::ok(if req.url.contains("/auth/token") {
                r#"{"access_token":"tok"}"#
            } else if req.url.ends_with("/get-app-id") {
                r#"{"code":0,"data":[{"packageName":"com.acme.ledger","appId":104}]}"#
            } else if req.url.ends_with("/get-app-detail") {
                r#"{"code":0,"data":{"languageInfo":[{"languageId":"zh-CN","appName":"轻记账","intro":"长介绍","briefIntro":"旧的一句话"}]}}"#
            } else {
                r#"{"code":0,"msg":"ok"}"#
            })
        });
        let app = App { name: "轻记账".into(), android_package: "com.acme.ledger".into(), stores: vec!["honor".into()], ..Default::default() };
        let d = tmp("push");
        let mut l = Listing::new();
        l.insert("zh-CN".into(), Text { short_description: Some("记账更轻松".into()), ..Default::default() });
        save(&d, "honor", &l).unwrap();

        let p = plan_push(&v, &t, &app, "honor", &d, false).unwrap();
        assert_eq!(p.changes.len(), 1);
        assert!(!p.confirm.is_empty());
        assert!(t.requests.lock().unwrap().iter().all(|r| !r.url.ends_with("/update-language-info")));
        assert!(push(&v, &t, &app, "honor", &d, "wrong", false).is_err());
        assert_eq!(push(&v, &t, &app, "honor", &d, &p.confirm, false).unwrap(), 1);
        let reqs = t.requests.lock().unwrap();
        let sent: Vec<_> = reqs.iter().filter(|r| r.url.ends_with("/update-language-info")).collect();
        assert_eq!(sent.len(), 1);
        let Body::Json(j) = &sent[0].body else { panic!() };
        let e = &j["languageInfoList"][0];
        assert_eq!(e["briefIntro"], "记账更轻松");
        assert_eq!(e["intro"], "长介绍");
        assert_eq!(e["appName"], "轻记账");
    }

    #[test]
    fn auto_adapt_icon_and_screenshot() {
        let d = tmp("adapt");
        // Create a 1024x1024 PNG icon
        let ico_img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            1024,
            1024,
            image::Rgba([30, 120, 240, 255]),
        ));
        let ico_bytes = encode_png(&ico_img).unwrap();
        let assets = set_icon_from_bytes(&d, &ico_bytes).unwrap();
        let ic = assets.icon.as_ref().unwrap();
        assert_eq!((ic.width, ic.height), (1024, 1024));

        // Create a small 332x584 PNG screenshot
        let sc_img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            332,
            584,
            image::Rgba([240, 240, 240, 255]),
        ));
        let sc_bytes = encode_png(&sc_img).unwrap();
        let assets = add_screenshots_from_bytes(
            &d,
            &[
                ("01.png".into(), sc_bytes.clone()),
                ("02.png".into(), sc_bytes.clone()),
                ("03.png".into(), sc_bytes),
            ],
        )
        .unwrap();

        // Check media: Huawei & Honor should both Warn (small screenshots) and not Fail
        let checks = check_media(&assets, &["huawei_harmony".into(), "honor".into()]);
        assert_eq!(checks[0].level, crate::precheck::Level::Warn);
        assert!(checks[0].issues_zh.is_empty());
        assert!(!checks[0].notes_zh.is_empty());
        assert!(!checks[0].warnings_zh.is_empty());
        assert_eq!(checks[1].level, crate::precheck::Level::Warn);
        assert!(checks[1].issues_zh.is_empty());
        assert!(!checks[1].warnings_zh.is_empty());

        // Prepare adapted files for Huawei: icon -> 216x216 PNG (<=500KB), screenshots -> 1080x1920
        let (hw_ic, hw_sc) = prepare_media_for_store(&d, "huawei_harmony", assets.icon.as_ref(), &assets.screenshots).unwrap();
        let hw_ic = hw_ic.unwrap();
        assert_eq!((hw_ic.width, hw_ic.height), (216, 216));
        assert_eq!(hw_ic.format, "png");
        assert!(hw_ic.size <= 500 * 1024);
        assert_eq!((hw_sc[0].width, hw_sc[0].height), (1080, 1920));

        // Prepare adapted files for Honor: icon -> 512x512 (<=200KB), screenshots -> 1080x1920
        let (ad_ic, ad_sc) = prepare_media_for_store(&d, "honor", assets.icon.as_ref(), &assets.screenshots).unwrap();
        let ad_ic = ad_ic.unwrap();
        assert_eq!((ad_ic.width, ad_ic.height), (512, 512));
        assert!(ad_ic.size <= 200 * 1024);
        assert_eq!(ad_sc.len(), 3);
        assert_eq!((ad_sc[0].width, ad_sc[0].height), (1080, 1920));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn confirm_binds_remote_text_and_app() {
        let v = crate::creds::MemoryVault::default();
        let mut app = App::default();
        let mut changes = [Change {
            lang: "en-US".into(),
            field: "name".into(),
            local: Some("new".into()),
            remote: Some("before".into()),
        }];
        let initial = code(&v, &app, "oppo", &changes, &Listing::new(),None).unwrap();
        changes[0].remote = Some("other".into());
        let changed = code(&v, &app, "oppo", &changes, &Listing::new(),None).unwrap();
        assert_ne!(initial, changed);
        app.id = "different".into();
        assert_ne!(changed, code(&v, &app, "oppo", &changes, &Listing::new(),None).unwrap());
    }
}
