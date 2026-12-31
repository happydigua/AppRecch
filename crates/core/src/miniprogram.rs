//! Mini-program project detection and local CLI upload support
//! (WeChat Mini Program, Alipay Mini Program, Douyin Mini Program).
//!
//! Private upload keys are stored in the same 0600 local `secrets.json` vault
//! as app store credentials (under `mp:<id>`) and written to a 0600 temporary
//! file only for the duration of a CLI call, then deleted immediately on drop.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::creds::{Values, Vault};

pub mod automation;
mod build;
mod history;
pub use history::{mark, save_project, Event};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Wechat,
    Alipay,
    Douyin,
}

impl Platform {
    pub fn console_url(self) -> &'static str {
        match self {
            Platform::Wechat => "https://mp.weixin.qq.com/",
            Platform::Alipay => "https://open.alipay.com/",
            Platform::Douyin => "https://developer.open-douyin.com/",
        }
    }
}

pub const WECHAT_VERSIONS: &str = "https://mp.weixin.qq.com/wxamp/wacodepage/getcodepage";

fn default_robot() -> u8 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct UploadRecord {
    pub version: String,
    pub desc: String,
    pub uploaded_at: u64,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MiniProgram {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub platform: Platform,
    #[serde(default)]
    pub app_id: String,
    /// User-selected local project or build output directory.
    pub project_dir: String,
    /// Optional explicit upload directory; if empty, auto-resolved from `project_dir`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub upload_dir: String,
    /// WeChat CI robot number (1..=30).
    #[serde(default = "default_robot")]
    pub robot: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_upload: Option<UploadRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Library {
    #[serde(default)]
    pub items: Vec<MiniProgram>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    history: std::collections::BTreeMap<String, Vec<Event>>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct InspectResult {
    pub exists: bool,
    pub platform: Option<Platform>,
    pub name: String,
    pub app_id: String,
    pub version: String,
    pub version_source: String,
    pub suggested_next_version: String,
    pub upload_dir: String,
    pub modified_at: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MiniProgramView {
    #[serde(flatten)]
    pub item: MiniProgram,
    pub key_configured: bool,
    pub versions_url: &'static str,
    pub mcp_upload: bool,
    pub history: Vec<Event>,
    pub console_url: &'static str,
    pub detected: InspectResult,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct EnvStatus {
    pub node: Option<String>,
    pub npx: Option<String>,
    pub miniprogram_ci: Option<String>,
    pub minidev: Option<String>,
    pub tma: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UploadResult {
    pub ok: bool,
    pub version: String,
    pub desc: String,
    pub uploaded_at: u64,
    pub console_url: &'static str,
    pub output: String,
    pub qr_data_url: Option<String>,
}

pub fn default_path() -> PathBuf {
    crate::clients::active_dir().join("miniprograms.json")
}

pub fn secret_key(id: &str) -> String {
    format!("mp:{id}")
}

pub fn load(path: &Path) -> Result<Library, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let mut lib: Library =
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            lib.migrate_history();
            Ok(lib)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn save(path: &Path, lib: &Library) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    crate::private::write(
        path,
        &serde_json::to_vec_pretty(lib).map_err(|e| e.to_string())?,
    )
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("mp-{nanos:x}")
}

fn library_lock(path: &Path) -> Result<std::fs::File, String> {
    let lock = path.with_extension("lock");
    if path.is_symlink() || lock.is_symlink() {
        return Err("Unsafe mini-program library path".into());
    }
    crate::private::lock(&lock, false)
}

pub fn upsert(path: &Path, item: MiniProgram) -> Result<(Library, MiniProgram), String> {
    let _lock = library_lock(path)?;
    upsert_locked(path, item)
}

fn upsert_locked(path: &Path, item: MiniProgram) -> Result<(Library, MiniProgram), String> {
    let mut lib = load(path)?;
    let item = lib.stage_project(item)?;
    save(path, &lib)?;
    Ok((lib, item))
}

impl Library {
    fn stage_project(&mut self, mut item: MiniProgram) -> Result<MiniProgram, String> {
        item.name = item.name.trim().to_string();
        item.app_id = item.app_id.trim().to_string();
        item.project_dir = item.project_dir.trim().to_string();
        item.upload_dir = item.upload_dir.trim().to_string();
        if item.name.is_empty() {
            return Err("name is required".into());
        }
        if item.project_dir.is_empty() {
            return Err("project_dir is required".into());
        }
        if item.robot == 0 || item.robot > 30 {
            item.robot = 1;
        }
        match self
            .items
            .iter_mut()
            .find(|x| !item.id.is_empty() && x.id == item.id)
        {
            Some(existing) => {
                if existing.platform != item.platform
                    || (!existing.app_id.is_empty() && item.app_id != existing.app_id)
                {
                    return Err("mp.identity".into());
                }
                item.last_upload = existing.last_upload.clone();
                *existing = item.clone();
            }
            None => {
                if !item.id.is_empty() {
                    return Err("mp.changed".into());
                }
                item.last_upload = None;
                item.id = new_id();
                self.items.push(item.clone());
            }
        }
        Ok(item)
    }
}

pub fn delete(path: &Path, vault: &dyn Vault, id: &str) -> Result<Library, String> {
    let _lock = library_lock(path)?;
    let mut lib = load(path)?;
    if !lib.items.iter().any(|x| x.id == id) {
        return Err("mp.changed".into());
    }
    lib.items.retain(|x| x.id != id);
    lib.history.remove(id);
    vault.delete(&secret_key(id))?;
    save(path, &lib)?;
    Ok(lib)
}

pub fn save_key(vault: &dyn Vault, id: &str, private_key: &str) -> Result<(), String> {
    let trimmed = private_key.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let mut v = vault.load(&secret_key(id))?.unwrap_or_default();
    v.insert("private_key".into(), trimmed.to_string());
    v.remove("mcp_upload");
    vault.save(&secret_key(id), &v)
}

pub fn has_key(vault: &dyn Vault, id: &str) -> bool {
    vault
        .load(&secret_key(id))
        .ok()
        .flatten()
        .and_then(|v| v.get("private_key").cloned())
        .is_some_and(|s| !s.trim().is_empty())
}

pub fn list_views(path: &Path, vault: &dyn Vault) -> Result<Vec<MiniProgramView>, String> {
    let mut lib = load(path)?;
    Ok(lib
        .items
        .into_iter()
        .map(|item| {
            let detected = inspect_dir(Path::new(&item.project_dir));
            let values = vault
                .load(&secret_key(&item.id))
                .ok()
                .flatten()
                .unwrap_or_default();
            let key_configured = values
                .get("private_key")
                .is_some_and(|v| !v.trim().is_empty());
            let history = lib.history.remove(&item.id).unwrap_or_default();
            let console_url = item.platform.console_url();
            MiniProgramView {
                key_configured,
                versions_url: if item.platform == Platform::Wechat {
                    WECHAT_VERSIONS
                } else {
                    console_url
                },
                mcp_upload: values.contains_key("mcp_upload"),
                item,
                history,
                console_url,
                detected,
            }
        })
        .collect())
}

/// Strip `//` and `/* ... */` comments from JSONC files (such as uni-app `manifest.json`)
/// while preserving string literals like `"https://example.com"`.
pub fn strip_json_comments(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_str = false;
    let mut escape = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_str {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            if escape {
                escape = false;
            } else if c == b'\\' {
                escape = true;
            } else if c == b'"' {
                in_str = false;
            }
            i += ch.len_utf8();
            continue;
        }
        if c == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
        } else if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    let raw = std::fs::read_to_string(path).ok()?;
    let cleaned = strip_json_comments(&raw);
    serde_json::from_str(&cleaned).ok()
}

pub fn bump_patch_version(version: &str) -> String {
    let base = version
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V');
    if base.is_empty() {
        return "1.0.0".into();
    }
    let core = base.split(['-', '+']).next().unwrap_or(base);
    let mut parts: Vec<String> = core.split('.').map(|s| s.to_string()).collect();
    if parts.len() == 1 {
        if let Ok(n) = parts[0].parse::<u64>() {
            return format!("{n}.0.1");
        }
        return format!("{core}.1");
    }
    if parts.len() == 2 {
        return format!("{}.{}.1", parts[0], parts[1]);
    }
    if let Some(last) = parts.last_mut() {
        if let Ok(n) = last.parse::<u64>() {
            *last = (n + 1).to_string();
            return parts.join(".");
        }
    }
    format!("{core}.1")
}

fn file_mtime(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// Inspect a local mini-program directory (project root or build output folder)
/// and auto-detect platform, AppID, project name, version, and upload root.
pub fn inspect_dir(dir: &Path) -> InspectResult {
    if !dir.exists() || !dir.is_dir() {
        return InspectResult::default();
    }
    let mut res = InspectResult {
        exists: true,
        upload_dir: dir.display().to_string(),
        modified_at: file_mtime(dir),
        ..Default::default()
    };

    // 1. Locate project config (either directly in `dir` or in common build subdirs).
    let subdirs = [
        "",
        "dist/build/mp-weixin",
        "unpackage/dist/build/mp-weixin",
        "dist/dev/mp-weixin",
        "dist/build/mp-alipay",
        "unpackage/dist/build/mp-alipay",
        "dist/build/mp-toutiao",
        "unpackage/dist/build/mp-toutiao",
        "dist",
    ];
    let mut resolved_dir = dir.to_path_buf();
    for sub in subdirs {
        let cand = if sub.is_empty() {
            dir.to_path_buf()
        } else {
            dir.join(sub)
        };
        if !cand.is_dir() {
            continue;
        }
        if cand.join("project.config.json").is_file() || cand.join("mini.project.json").is_file() {
            resolved_dir = cand;
            break;
        }
    }

    // Read WeChat / Douyin `project.config.json`.
    let pc_path = resolved_dir.join("project.config.json");
    if let Some(v) = read_json(&pc_path) {
        if let Some(id) = v.get("appid").and_then(|x| x.as_str()).map(str::trim) {
            if !id.is_empty() && id != "touristappid" {
                res.app_id = id.to_string();
            }
        }
        if let Some(name) = v.get("projectname").and_then(|x| x.as_str()).map(str::trim) {
            if !name.is_empty() {
                res.name = name.to_string();
            }
        }
        if let Some(root) = v
            .get("miniprogramRoot")
            .and_then(|x| x.as_str())
            .map(str::trim)
        {
            if !root.is_empty() {
                let joined = resolved_dir.join(root);
                if joined.is_dir() {
                    res.upload_dir = joined.display().to_string();
                } else {
                    res.upload_dir = resolved_dir.display().to_string();
                }
            } else {
                res.upload_dir = resolved_dir.display().to_string();
            }
        } else {
            res.upload_dir = resolved_dir.display().to_string();
        }
        let lower = resolved_dir.to_string_lossy().to_lowercase();
        if res.app_id.starts_with("tt") || lower.contains("toutiao") || lower.contains("douyin") {
            res.platform = Some(Platform::Douyin);
        } else {
            res.platform = Some(Platform::Wechat);
        }
    }

    // Read Alipay `mini.project.json`.
    let mp_path = resolved_dir.join("mini.project.json");
    if let Some(v) = read_json(&mp_path) {
        res.platform = Some(Platform::Alipay);
        res.upload_dir = resolved_dir.display().to_string();
        if res.app_id.is_empty() {
            if let Some(id) = v.get("appid").and_then(|x| x.as_str()).map(str::trim) {
                if !id.is_empty() {
                    res.app_id = id.to_string();
                }
            }
        }
    }

    // 2. Search current dir and up to 3 parent dirs for `manifest.json`, `src/manifest.json`, `package.json`.
    let mut ancestors = vec![dir.to_path_buf()];
    if resolved_dir != dir {
        ancestors.insert(0, resolved_dir.clone());
    }
    let mut cur = dir.to_path_buf();
    for _ in 0..3 {
        if let Some(parent) = cur.parent() {
            let p = parent.to_path_buf();
            if !ancestors.contains(&p) {
                ancestors.push(p.clone());
            }
            cur = p;
        } else {
            break;
        }
    }

    // Check `manifest.json` / `src/manifest.json` (uni-app).
    for base in &ancestors {
        for rel in ["manifest.json", "src/manifest.json"] {
            let p = base.join(rel);
            if let Some(v) = read_json(&p) {
                if res.version.is_empty() {
                    if let Some(ver) = v.get("versionName").and_then(|x| x.as_str()).map(str::trim)
                    {
                        if !ver.is_empty() {
                            res.version = ver.to_string();
                            res.version_source = rel.to_string();
                        }
                    }
                }
                if res.name.is_empty() {
                    if let Some(n) = v.get("name").and_then(|x| x.as_str()).map(str::trim) {
                        if !n.is_empty() {
                            res.name = n.to_string();
                        }
                    }
                }
                if res.app_id.is_empty() {
                    let key = match res.platform {
                        Some(Platform::Alipay) => "mp-alipay",
                        Some(Platform::Douyin) => "mp-toutiao",
                        _ => "mp-weixin",
                    };
                    if let Some(id) = v
                        .get(key)
                        .and_then(|o| o.get("appid"))
                        .and_then(|x| x.as_str())
                        .map(str::trim)
                    {
                        if !id.is_empty() {
                            res.app_id = id.to_string();
                        }
                    }
                }
            }
        }
    }

    // Check `package.json`.
    for base in &ancestors {
        let p = base.join("package.json");
        if let Some(v) = read_json(&p) {
            if res.version.is_empty() {
                if let Some(ver) = v.get("version").and_then(|x| x.as_str()).map(str::trim) {
                    if !ver.is_empty() {
                        res.version = ver.to_string();
                        res.version_source = "package.json".to_string();
                    }
                }
            }
            if res.name.is_empty() {
                if let Some(n) = v.get("name").and_then(|x| x.as_str()).map(str::trim) {
                    if !n.is_empty() {
                        res.name = n.to_string();
                    }
                }
            }
        }
    }

    // Fallback: `app.json` version if present.
    if res.version.is_empty() {
        let upload_path = PathBuf::from(&res.upload_dir);
        if let Some(v) = read_json(&upload_path.join("app.json")) {
            if let Some(ver) = v.get("version").and_then(|x| x.as_str()).map(str::trim) {
                if !ver.is_empty() {
                    res.version = ver.to_string();
                    res.version_source = "app.json".to_string();
                }
            }
        }
    }

    // Compute latest modified timestamp from key build files.
    let upload_path = PathBuf::from(&res.upload_dir);
    let mtimes = [
        file_mtime(&upload_path.join("app.json")),
        file_mtime(&upload_path.join("app.js")),
        file_mtime(&pc_path),
        file_mtime(&mp_path),
        res.modified_at,
    ];
    res.modified_at = mtimes.into_iter().flatten().max();

    if res.name.is_empty() {
        res.name = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("MiniProgram")
            .to_string();
    }
    if res.platform.is_none() {
        let lower = dir.to_string_lossy().to_lowercase();
        if lower.contains("alipay") {
            res.platform = Some(Platform::Alipay);
        } else if lower.contains("toutiao") || lower.contains("douyin") {
            res.platform = Some(Platform::Douyin);
        } else {
            res.platform = Some(Platform::Wechat);
        }
    }
    res.suggested_next_version = bump_patch_version(&res.version);
    res
}

/// Build an enriched PATH that includes common Node/Homebrew/nvm/Volta locations
/// because macOS GUI apps do not inherit interactive shell PATHs.
fn enriched_path() -> String {
    let mut dirs: Vec<PathBuf> = vec![];
    if let Some(existing) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&existing).filter(|p| p.is_absolute()));
    }
    let home = dirs::home_dir();
    #[cfg(not(windows))]
    for e in ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"] {
        let p = PathBuf::from(e);
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    if let Some(h) = &home {
        for rel in [
            ".volta/bin",
            ".fnm/current/bin",
            ".nodenv/shims",
            ".asdf/shims",
            "Library/pnpm",
            ".npm-global/bin",
        ] {
            let p = h.join(rel);
            if p.is_dir() && !dirs.contains(&p) {
                dirs.push(p);
            }
        }
        // Pick the newest nvm node version if present.
        let nvm_dir = h.join(".nvm/versions/node");
        if let Ok(rd) = std::fs::read_dir(&nvm_dir) {
            let mut versions: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path().join("bin"))
                .filter(|p| p.is_dir())
                .collect();
            versions.sort();
            if let Some(latest) = versions.pop() {
                if !dirs.contains(&latest) {
                    dirs.push(latest);
                }
            }
        }
    }
    std::env::join_paths(dirs)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn find_bin(name: &str) -> Option<PathBuf> {
    let path_str = enriched_path();
    for dir in std::env::split_paths(&path_str) {
        if !dir.is_absolute() {
            continue;
        }
        #[cfg(not(windows))]
        {
            let cand = dir.join(name);
            if cand.is_file() {
                return Some(cand);
            }
        }
        #[cfg(windows)]
        {
            // npm also installs a Unix shell script with no extension.
            for ext in ["exe", "cmd", "bat"] {
                let c = dir.join(format!("{name}.{ext}"));
                if c.is_file() {
                    return Some(c);
                }
            }
        }
    }
    None
}

pub fn check_env() -> EnvStatus {
    let to_s = |p: Option<PathBuf>| p.map(|x| x.display().to_string());
    EnvStatus {
        node: to_s(find_bin("node")),
        npx: to_s(find_bin("npx")),
        miniprogram_ci: to_s(find_bin("miniprogram-ci")),
        minidev: to_s(find_bin("minidev")),
        tma: to_s(find_bin("tma").or_else(|| find_bin("tt-ide-cli"))),
    }
}

/// RAII guard that removes temporary private key or QR files on drop.
struct TempFileGuard(Option<PathBuf>);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Resolve a stored key value (either a file path or inline PEM/JSON text)
/// into a readable file path, returning an RAII guard if a temp file was created.
fn materialize_key(raw: &str, ext: &str) -> Result<(PathBuf, TempFileGuard), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("private key is empty".into());
    }
    if !crate::creds::is_inline_file_content(trimmed) {
        let p = PathBuf::from(trimmed);
        if p.is_file() {
            return Ok((p, TempFileGuard(None)));
        }
        return Err("Key file not found".into());
    }
    let tmp = std::env::temp_dir().join(format!("apprecch-mp-{}.{ext}", crate::private::id()));
    crate::private::export(&tmp, trimmed.as_bytes())?;
    Ok((tmp.clone(), TempFileGuard(Some(tmp))))
}

fn run_cli(program: &Path, args: &[String], _secrets: &Values) -> Result<(bool, String), String> {
    crate::network::current().allow(true)?;
    #[cfg(windows)]
    if matches!(
        program.extension().and_then(|s| s.to_str()),
        Some("cmd" | "bat")
    ) && args
        .iter()
        .any(|s| s.contains(['\r', '\n', '"', '%', '!', '^', '&', '|', '<', '>']))
    {
        return Err("mp.shellChars".into());
    }
    let out = Command::new(program)
        .args(args)
        .env_clear()
        .envs(
            [
                "HOME",
                "USERPROFILE",
                "SYSTEMROOT",
                "WINDIR",
                "COMSPEC",
                "PATHEXT",
                "TEMP",
                "TMP",
                "TMPDIR",
                "APPDATA",
                "LOCALAPPDATA",
                "LANG",
                "LC_ALL",
            ]
            .into_iter()
            .filter_map(|k| std::env::var_os(k).map(|v| (k, v))),
        )
        .env("PATH", enriched_path())
        .output()
        .map_err(|e| format!("failed to run {}: {e}", program.display()))?;
    // A vendor tool may echo a temporary key or its path in any output stream.
    let code = out
        .status
        .code()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "terminated".into());
    Ok((out.status.success(), format!("CLI exit: {code}")))
}

fn resolve_upload_dir(item: &MiniProgram) -> PathBuf {
    if !item.upload_dir.trim().is_empty() {
        return PathBuf::from(item.upload_dir.trim());
    }
    let det = inspect_dir(Path::new(&item.project_dir));
    if !det.upload_dir.is_empty() {
        PathBuf::from(det.upload_dir)
    } else {
        PathBuf::from(&item.project_dir)
    }
}

fn check_project(item: &MiniProgram, dir: &Path, key: Option<&String>) -> Result<(), String> {
    if let Some(path) = key.filter(|k| !crate::creds::is_inline_file_content(k.trim())) {
        let key = Path::new(path.trim())
            .canonicalize()
            .map_err(|_| "mp.keyMissing")?;
        let root = dir.canonicalize().map_err(|_| "mp.dirMissing")?;
        if key.starts_with(root) {
            return Err("mp.moveKey".into());
        }
    }
    for folder in [Path::new(&item.project_dir), dir] {
        if automation::manifest_id(folder, item.platform)
            .map_err(|_| "mp.invalidProject")?
            .is_some_and(|id| id != item.app_id)
        {
            return Err("mp.invalidProject".into());
        }
    }
    Ok(())
}

pub fn upload(
    path: &Path,
    vault: &dyn Vault,
    id: &str,
    version: &str,
    desc: &str,
) -> Result<UploadResult, String> {
    crate::network::current().allow(true)?;
    let _lock = library_lock(path)?;
    upload_locked(path, vault, id, version, desc, None)
}

fn upload_locked(
    path: &Path,
    vault: &dyn Vault,
    id: &str,
    version: &str,
    desc: &str,
    prepared: Option<&Path>,
) -> Result<UploadResult, String> {
    let mut lib = load(path)?;
    let item = lib
        .items
        .iter()
        .find(|x| x.id == id)
        .cloned()
        .ok_or_else(|| format!("mini program not found: {id}"))?;
    let ver = version.trim();
    if ver.is_empty() {
        return Err("version is required".into());
    }
    let desc_clean = if desc.trim().is_empty() {
        format!("Upload {ver} via AppRecch")
    } else {
        desc.trim().to_string()
    };
    let upload_dir = prepared
        .map(Path::to_owned)
        .unwrap_or_else(|| resolve_upload_dir(&item));
    if !upload_dir.is_dir() {
        return Err(format!("directory not found: {}", upload_dir.display()));
    }
    let secrets = vault.load(&secret_key(id))?.unwrap_or_default();
    if prepared.is_none() {
        check_project(&item, &upload_dir, secrets.get("private_key"))?;
    }
    if prepared.is_some()
        && (item.platform != Platform::Wechat || !secrets.contains_key("mcp_upload"))
    {
        return Err("mp.changed".into());
    }
    let mut event = Event::new(
        ver,
        "upload",
        "unknown",
        if prepared.is_some() { "mcp" } else { "desktop" },
    );
    let mut execute = |program: &Path, args: &[String]| -> Result<(bool, String), String> {
        lib.begin(path, id, event.clone())?;
        match run_cli(program, args, &secrets) {
            Ok(result) => Ok(result),
            Err(e) => {
                let mut failed = event.clone();
                failed.state = "failed".into();
                lib.finish(path, id, failed)?;
                Err(e)
            }
        }
    };
    let (ok, output) = match item.platform {
        Platform::Wechat => {
            if item.app_id.trim().is_empty() {
                return Err("WeChat AppID is required".into());
            }
            let key_raw = secrets
                .get("private_key")
                .ok_or("WeChat upload private key is not configured")?;
            let (key_path, _guard) = materialize_key(key_raw, "key")?;
            let (prog, mut args) = if let Some(bin) = find_bin("miniprogram-ci") {
                (bin, vec![])
            } else {
                return Err("miniprogram-ci not found in PATH. Install Node.js and run: npm i -g miniprogram-ci".into());
            };
            args.extend([
                "upload".into(),
                "--pp".into(),
                upload_dir.display().to_string(),
                "--pkp".into(),
                key_path.display().to_string(),
                "--appid".into(),
                item.app_id.trim().to_string(),
                "--uv".into(),
                ver.to_string(),
                "--ud".into(),
                desc_clean.clone(),
                "-r".into(),
                item.robot.clamp(1, 30).to_string(),
            ]);
            execute(&prog, &args)?
        }
        Platform::Alipay => {
            if item.app_id.trim().is_empty() {
                return Err("Alipay AppID is required".into());
            }
            let mut _guard = TempFileGuard(None);
            let (prog, mut args) = if let Some(bin) = find_bin("minidev") {
                (bin, vec![])
            } else {
                return Err(
                    "minidev not found in PATH. Install Node.js and run: npm i -g minidev".into(),
                );
            };
            args.extend([
                "upload".into(),
                "--project".into(),
                upload_dir.display().to_string(),
                "--app-id".into(),
                item.app_id.trim().to_string(),
                "--version".into(),
                ver.to_string(),
            ]);
            if let Some(key_raw) = secrets.get("private_key").filter(|s| !s.trim().is_empty()) {
                let (key_path, g) = materialize_key(key_raw, "json")?;
                _guard = g;
                args.extend(["--identity-key-path".into(), key_path.display().to_string()]);
            }
            execute(&prog, &args)?
        }
        Platform::Douyin => {
            let prog = find_bin("tma")
                .or_else(|| find_bin("tt-ide-cli"))
                .ok_or("Douyin CLI (tma / tt-ide-cli) not found in PATH. Install with: npm i -g tt-ide-cli")?;
            let args = vec![
                "upload".into(),
                "-v".into(),
                ver.to_string(),
                "-c".into(),
                desc_clean.clone(),
                upload_dir.display().to_string(),
            ];
            execute(&prog, &args)?
        }
    };

    let uploaded_at = now_secs();
    if let Some(slot) = lib.items.iter_mut().find(|x| x.id == id) {
        slot.last_upload = Some(UploadRecord {
            version: ver.to_string(),
            desc: desc_clean.clone(),
            uploaded_at,
            ok,
            summary: output
                .lines()
                .last()
                .unwrap_or("")
                .chars()
                .take(160)
                .collect(),
        });
        event.state = if ok { "uploaded" } else { "failed" }.into();
        event.at = uploaded_at;
        lib.finish(path, id, event)?;
    }

    Ok(UploadResult {
        ok,
        version: ver.to_string(),
        desc: desc_clean,
        uploaded_at,
        console_url: item.platform.console_url(),
        output,
        qr_data_url: None,
    })
}

pub fn preview(
    path: &Path,
    vault: &dyn Vault,
    id: &str,
    desc: &str,
) -> Result<UploadResult, String> {
    crate::network::current().allow(true)?;
    let _lock = library_lock(path)?;
    let lib = load(path)?;
    let item = lib
        .items
        .iter()
        .find(|x| x.id == id)
        .cloned()
        .ok_or_else(|| format!("mini program not found: {id}"))?;
    if item.platform != Platform::Wechat {
        return Err("Preview QR is currently supported for WeChat Mini Program only".into());
    }
    if item.app_id.trim().is_empty() {
        return Err("WeChat AppID is required".into());
    }
    let upload_dir = resolve_upload_dir(&item);
    if !upload_dir.is_dir() {
        return Err(format!("directory not found: {}", upload_dir.display()));
    }
    let secrets = vault.load(&secret_key(id))?.unwrap_or_default();
    check_project(&item, &upload_dir, secrets.get("private_key"))?;
    let key_raw = secrets
        .get("private_key")
        .ok_or("WeChat upload private key is not configured")?;
    let (key_path, _key_guard) = materialize_key(key_raw, "key")?;
    let scratch = tempfile::tempdir().map_err(|e| e.to_string())?;
    let qr_tmp = scratch.path().join("preview.jpg");
    let (prog, mut args) = if let Some(bin) = find_bin("miniprogram-ci") {
        (bin, vec![])
    } else {
        return Err(
            "miniprogram-ci not found in PATH. Install Node.js and run: npm i -g miniprogram-ci"
                .into(),
        );
    };
    let desc_clean = if desc.trim().is_empty() {
        "Preview via AppRecch".to_string()
    } else {
        desc.trim().to_string()
    };
    args.extend([
        "preview".into(),
        "--pp".into(),
        upload_dir.display().to_string(),
        "--pkp".into(),
        key_path.display().to_string(),
        "--appid".into(),
        item.app_id.trim().to_string(),
        "--ud".into(),
        desc_clean.clone(),
        "-r".into(),
        item.robot.clamp(1, 30).to_string(),
        "--qrcode-format".into(),
        "image".into(),
        "--qrcode-output".into(),
        qr_tmp.display().to_string(),
    ]);
    let (ok, output) = run_cli(&prog, &args, &secrets)?;
    let qr_data_url = if ok && qr_tmp.is_file() {
        std::fs::read(&qr_tmp).ok().map(|bytes| {
            let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
            format!("data:image/jpeg;base64,{b64}")
        })
    } else {
        None
    };
    Ok(UploadResult {
        ok: ok && qr_data_url.is_some(),
        version: String::new(),
        desc: desc_clean,
        uploaded_at: now_secs(),
        console_url: item.platform.console_url(),
        output,
        qr_data_url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;

    #[test]
    fn strip_comments_preserves_urls() {
        let src = r#"{
            // uni-app comment
            "name": "Demo",
            "url": "https://example.com/a//b", /* block */
            "versionName": "1.2.8"
        }"#;
        let v: serde_json::Value = serde_json::from_str(&strip_json_comments(src)).unwrap();
        assert_eq!(v["url"], "https://example.com/a//b");
        assert_eq!(v["versionName"], "1.2.8");
    }

    #[test]
    fn bumps_patch_version() {
        assert_eq!(bump_patch_version("1.2.8"), "1.2.9");
        assert_eq!(bump_patch_version("v2.0"), "2.0.1");
        assert_eq!(bump_patch_version("1.0.0-beta.1"), "1.0.1");
        assert_eq!(bump_patch_version(""), "1.0.0");
    }

    #[test]
    fn inspects_uniapp_wechat_project() {
        let dir = std::env::temp_dir().join(format!("apprecch-mp-test-{}", new_id()));
        let out = dir.join("dist/build/mp-weixin");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            "// header\n{\"name\":\"Demo\",\"versionName\":\"1.4.2\"}\n",
        )
        .unwrap();
        std::fs::write(
            out.join("project.config.json"),
            r#"{"appid":"wx-test-only","projectname":"demo-mp"}"#,
        )
        .unwrap();
        let det = inspect_dir(&dir);
        assert!(det.exists);
        assert_eq!(det.platform, Some(Platform::Wechat));
        assert_eq!(det.app_id, "wx-test-only");
        assert_eq!(det.version, "1.4.2");
        assert_eq!(det.version_source, "manifest.json");
        assert_eq!(det.suggested_next_version, "1.4.3");
        assert_eq!(PathBuf::from(&det.upload_dir), out);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn crud_and_key_vault() {
        let dir = std::env::temp_dir().join(format!("apprecch-mp-crud-{}", new_id()));
        let p = dir.join("miniprograms.json");
        let vault = MemoryVault::default();
        let (lib, saved) = upsert(
            &p,
            MiniProgram {
                id: String::new(),
                name: "WeChat MP".into(),
                platform: Platform::Wechat,
                app_id: "wx123456".into(),
                project_dir: dir.display().to_string(),
                upload_dir: String::new(),
                robot: 2,
                last_upload: None,
            },
        )
        .unwrap();
        assert_eq!(lib.items.len(), 1);
        assert!(!has_key(&vault, &saved.id));
        save_key(
            &vault,
            &saved.id,
            "-----BEGIN RSA PRIVATE KEY-----\nTEST\n-----END RSA PRIVATE KEY-----",
        )
        .unwrap();
        assert!(has_key(&vault, &saved.id));
        let lib = delete(&p, &vault, &saved.id).unwrap();
        assert!(lib.items.is_empty());
        assert!(!has_key(&vault, &saved.id));
        std::fs::remove_dir_all(&dir).ok();
    }
}
