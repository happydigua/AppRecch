//! The developer's own apps, kept in `apps.json` in the local data folder.
//! Nothing here is secret; credentials live in the local secrets file (see `creds`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{creds::Vault, store};

/// Test account and review notes sent to app stores during submission.
/// Saved as defaults on [`App`] and optionally overridden per [`crate::release::ReleaseInput`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct ReviewInfo {
    /// Login method: `"password"` (default / empty) or `"sms"` (SMS verification code).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub login_type: String,
    /// Test account username or phone number.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub account: String,
    /// Test password or fixed SMS verification code.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub password: String,
    /// Optional registration / invitation / access code (Xiaomi `c` field or appended to notes).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub access_code: String,
    /// Notes / instructions for store reviewers (测试说明 / 审核备注).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

impl ReviewInfo {
    pub fn normalized(&self) -> Self {
        let login_type = if self.login_type.trim().eq_ignore_ascii_case("sms") {
            "sms".to_string()
        } else {
            String::new()
        };
        ReviewInfo {
            login_type,
            account: self.account.trim().to_string(),
            password: self.password.trim().to_string(),
            access_code: self.access_code.trim().to_string(),
            notes: self.notes.trim().to_string(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.account.trim().is_empty()
            && self.password.trim().is_empty()
            && self.access_code.trim().is_empty()
            && self.notes.trim().is_empty()
    }

    pub fn has_account(&self) -> bool {
        !self.account.trim().is_empty()
    }

    pub fn is_sms(&self) -> bool {
        self.login_type.trim().eq_ignore_ascii_case("sms")
    }

    pub fn truncate_chars(s: &str, max_chars: usize) -> String {
        if max_chars == 0 {
            return s.to_string();
        }
        s.chars().take(max_chars).collect()
    }

    /// Combines account/password/access_code + notes into one plain-text string for
    /// stores that only expose a single review-remark field (OPPO, Huawei, Samsung,
    /// Microsoft, RuStore).
    pub fn combined_text(&self, max_chars: usize) -> Option<String> {
        let n = self.normalized();
        if n.is_empty() {
            return None;
        }
        let mut parts = Vec::new();
        if !n.account.is_empty() {
            let mut acc_part = if n.is_sms() {
                if n.password.is_empty() {
                    format!("测试手机号：{}", n.account)
                } else {
                    format!("测试手机号：{}，验证码：{}", n.account, n.password)
                }
            } else if n.password.is_empty() {
                format!("测试账号：{}", n.account)
            } else {
                format!("测试账号：{}，密码：{}", n.account, n.password)
            };
            if !n.access_code.is_empty() {
                acc_part.push_str(&format!("，准入码：{}", n.access_code));
            }
            parts.push(acc_part);
        } else if !n.access_code.is_empty() {
            parts.push(format!("准入码：{}", n.access_code));
        }
        if !n.notes.is_empty() {
            parts.push(n.notes);
        }
        let joined = parts.join("；");
        Some(Self::truncate_chars(&joined, max_chars))
    }

    /// Ensures a non-empty text meets `[min_chars, max_chars]` (used by Huawei 10–300 and vivo 10–200).
    pub fn pad_bounded(raw: &str, min_chars: usize, max_chars: usize) -> String {
        let mut s = raw.trim().to_string();
        if s.chars().count() < min_chars {
            s = format!("审核测试说明：{s}");
        }
        if s.chars().count() < min_chars {
            s.push_str("（请使用以上信息登录体验）");
        }
        Self::truncate_chars(&s, max_chars)
    }

    pub fn combined_text_bounded(&self, min_chars: usize, max_chars: usize) -> Option<String> {
        let s = self.combined_text(max_chars)?;
        Some(Self::pad_bounded(&s, min_chars, max_chars))
    }

    /// Notes-only string (plus access_code / SMS hint if relevant) for stores with
    /// dedicated account/password fields (e.g. Honor `testComment`, vivo `remark`).
    pub fn notes_text(&self, max_chars: usize) -> Option<String> {
        let n = self.normalized();
        let mut parts = Vec::new();
        if n.has_account() && n.is_sms() {
            parts.push("登录方式：短信验证码登录".to_string());
        }
        if !n.access_code.is_empty() {
            parts.push(format!("准入码：{}", n.access_code));
        }
        if !n.notes.is_empty() {
            parts.push(n.notes);
        }
        if parts.is_empty() {
            return None;
        }
        Some(Self::truncate_chars(&parts.join("；"), max_chars))
    }

    /// Deterministic fingerprint string for `release::confirm_code`.
    pub fn fingerprint(&self) -> String {
        let n = self.normalized();
        if n.is_empty() {
            return String::new();
        }
        format!("{}|{}|{}|{}|{}", n.login_type, n.account, n.password, n.access_code, n.notes)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct App {
    /// Stable id, generated when the app is first saved.
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// Small icon as a data URL (PNG, resized by the UI), optional.
    #[serde(default)]
    pub icon: Option<String>,
    /// Android package name (Huawei Android, Honor, Xiaomi, OPPO, vivo, Tencent, Google Play).
    #[serde(default)]
    pub android_package: String,
    /// HarmonyOS bundle name (Huawei HarmonyOS).
    #[serde(default)]
    pub harmony_bundle: String,
    /// iOS bundle id (App Store).
    #[serde(default)]
    pub ios_bundle_id: String,
    #[serde(default)]
    pub macos_bundle_id: String,
    /// Store ids this app ships to.
    #[serde(default)]
    pub stores: Vec<String>,
    /// Optional desktop navigation preferences. Never changes account access.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_sections: Vec<String>,
    /// The app's own id at stores that need one besides the package name:
    /// `tencent` (应用宝 app ID), `amazon` (App ID), `microsoft` (Store ID).
    #[serde(default)]
    pub store_ids: std::collections::BTreeMap<String, String>,
    /// Signing certificate SHA-256 per platform (`android`, `ios`), as the
    /// developer confirmed it. Pre-checks compare new packages against it.
    #[serde(default)]
    pub signing: std::collections::BTreeMap<String, String>,
    /// Credential set → account id, where a store uses an account other
    /// than the set's default one (see `clients`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub accounts: std::collections::BTreeMap<String, String>,
    /// App privacy policy URL (reused across releases, required by Xiaomi).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub privacy_url: String,
    /// Fixed local folder holding build packages (APK/AAB/APP/HAP/IPA) for auto-scanning.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub package_dir: String,
    /// China mainland MIIT APP ICP filing number (local record for reference across stores).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icp_number: String,
    /// China mainland MIIT APP ICP filing entity name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub icp_entity: String,
    /// Software copyright registration number (软著登记号).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub copyright_number: String,
    /// Default test account and review notes reused across submissions.
    // Write-only input and legacy field. Never serialize to a public result.
    #[serde(default, skip_serializing)]
    pub review_info: ReviewInfo,
    #[serde(default, skip_serializing)]
    pub clear_review: bool,
    #[serde(default)]
    pub review_configured: bool,
    /// Last release notes (更新说明) used for this app, pre-filled on the next submission.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub last_release_notes: String,
}

/// Stores that take an app id of their own, in the order the UI shows them.
pub const STORES_WITH_APP_ID: [&str; 3] = ["tencent", "amazon", "microsoft"];

impl App {
    /// The package name a store knows this app by, if set.
    pub fn package_for(&self, store_id: &str) -> Option<&str> {
        let p = match store_id {
            "huawei_harmony" => self.harmony_bundle.as_str(),
            "mac_app_store" if !self.macos_bundle_id.trim().is_empty() => self.macos_bundle_id.as_str(),
            "app_store" | "mac_app_store" => self.ios_bundle_id.as_str(),
            // Windows apps have no Android package; the Store ID is the key.
            "microsoft" => self.store_app_id("microsoft").unwrap_or(""),
            _ => self.android_package.as_str(),
        };
        let p = p.trim();
        (!p.is_empty()).then_some(p)
    }

    /// The app's own id at a store, if the developer filled it in.
    pub fn store_app_id(&self, store_id: &str) -> Option<&str> {
        let v = self.store_ids.get(store_id)?.trim();
        (!v.is_empty()).then_some(v)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Library {
    #[serde(default)]
    pub apps: Vec<App>,
    /// The app the shells show by default.
    #[serde(default)]
    pub current: Option<String>,
}

/// The active client's app list.
pub fn default_path() -> PathBuf {
    crate::clients::active_dir().join("apps.json")
}

fn review_store(path: &Path, id: &str) -> Result<(crate::creds::FileVault, String), String> {
    let dir = path.parent().ok_or("no application directory")?;
    let clients = dir
        .parent()
        .filter(|p| p.ends_with("clients"))
        .ok_or("review credentials require a client")?;
    let client = dir.file_name().and_then(|s| s.to_str()).ok_or("invalid client")?;
    let root = clients.parent().ok_or("no data directory")?;
    Ok((
        crate::creds::FileVault(root.join("secrets.json")),
        crate::clients::namespaced(client, &format!("review.{id}")),
    ))
}

pub fn review(path: &Path, app: &App) -> Result<ReviewInfo, String> {
    if !app.review_configured {
        return Ok(ReviewInfo::default());
    }
    let (v, k) = review_store(path, &app.id)?;
    let value = v
        .load(&k)?
        .ok_or("Saved reviewer credentials unavailable. Update the app before submitting.")?;
    serde_json::from_value(serde_json::json!(value)).map_err(|_| "Invalid saved reviewer data".into())
}

fn persist_review(path: &Path, app: &mut App) -> Result<(), String> {
    let input = std::mem::take(&mut app.review_info).normalized();
    if input.is_empty() && !app.clear_review {
        return Ok(());
    }
    let (v, k) = review_store(path, &app.id)?;
    if app.clear_review {
        v.delete(&k)?;
        app.clear_review = false;
        app.review_configured = false;
    } else {
        let values = serde_json::from_value(serde_json::json!(input)).map_err(|_| "Invalid reviewer data")?;
        v.save(&k, &values)?;
        app.review_configured = true;
    }
    Ok(())
}

pub fn load(path: &Path) -> Result<Library, String> {
    let mut lib: Library = match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).map_err(|_| "Invalid application library".to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Library::default()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    // Keep the legacy file until every secret has been saved.
    if lib.apps.iter().any(|a| !a.review_info.is_empty()) {
        for a in &mut lib.apps {
            a.clear_review = false;
            persist_review(path, a)?;
        }
        save(path, &lib)?;
    }
    Ok(lib)
}

fn save(path: &Path, lib: &Library) -> Result<(), String> {
    crate::private::write(path, &serde_json::to_vec_pretty(lib).map_err(|e| e.to_string())?)
}

pub fn public_summary(a: &App) -> serde_json::Value {
    serde_json::json!({"id":a.id,"name":a.name,"stores":a.stores,"store_ids":a.store_ids,
        "android_package":a.android_package,"harmony_bundle":a.harmony_bundle,"ios_bundle_id":a.ios_bundle_id,"macos_bundle_id":a.macos_bundle_id,
        "review_configured":a.review_configured})
}

fn new_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("app-{nanos:x}")
}

/// Check an app before saving; returns problems as field names.
pub fn validate(app: &App) -> Vec<&'static str> {
    let mut bad = vec![];
    if app.name.trim().is_empty() {
        bad.push("name");
    }
    let valid_pkg = |p: &str| {
        p.is_empty()
            || (p.contains('.')
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-'))
    };
    if !valid_pkg(app.android_package.trim()) {
        bad.push("android_package");
    }
    if !valid_pkg(app.harmony_bundle.trim()) {
        bad.push("harmony_bundle");
    }
    if !valid_pkg(app.macos_bundle_id.trim()) { bad.push("macos_bundle_id"); }
    if !valid_pkg(app.ios_bundle_id.trim()) {
        bad.push("ios_bundle_id");
    }
    if app.stores.iter().any(|s| store::find(s).is_none()) {
        bad.push("stores");
    }
    let valid_id = |v: &str| {
        v.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
    };
    if app
        .store_ids
        .iter()
        .any(|(k, v)| !STORES_WITH_APP_ID.contains(&k.as_str()) || !valid_id(v.trim()))
    {
        bad.push("store_ids");
    }
    bad
}

/// Add or update an app (matched by id). New apps become current.
pub fn upsert(path: &Path, mut app: App) -> Result<Library, String> {
    let bad = validate(&app);
    if !bad.is_empty() {
        return Err(format!("invalid: {}", bad.join(", ")));
    }
    app.name = app.name.trim().to_string();
    app.android_package = app.android_package.trim().to_string();
    app.harmony_bundle = app.harmony_bundle.trim().to_string();
    app.ios_bundle_id = app.ios_bundle_id.trim().to_string();
    app.macos_bundle_id = app.macos_bundle_id.trim().to_string();
    let mut lib = load(path)?;
    match lib
        .apps
        .iter_mut()
        .find(|a| !app.id.is_empty() && a.id == app.id)
    {
        Some(existing) => {
            app.review_configured = existing.review_configured;
            persist_review(path, &mut app)?;
            *existing = app;
        }
        None => {
            app.id = new_id();
            app.review_configured = false;
            persist_review(path, &mut app)?;
            lib.current = Some(app.id.clone());
            lib.apps.push(app);
        }
    }
    save(path, &lib)?;
    Ok(lib)
}

pub fn delete(path: &Path, id: &str) -> Result<Library, String> {
    let mut lib = load(path)?;
    if let Some(app) = lib.apps.iter().find(|a| a.id == id) {
        if let Ok((v, k)) = review_store(path, &app.id) {
            v.delete(&k)?;
            let (prefix, _) = k.split_once("review.").ok_or("Invalid review key")?;
            v.purge(&format!("{prefix}push.{id}."))?;
        } else if app.review_configured {
            return Err("Missing credential store".into());
        }
    }
    lib.apps.retain(|a| a.id != id);
    if lib.current.as_deref() == Some(id) {
        lib.current = lib.apps.first().map(|a| a.id.clone());
    }
    save(path, &lib)?;
    Ok(lib)
}

pub fn set_current(path: &Path, id: &str) -> Result<Library, String> {
    let mut lib = load(path)?;
    if !lib.apps.iter().any(|a| a.id == id) {
        return Err(format!("no app {id}"));
    }
    lib.current = Some(id.to_string());
    save(path, &lib)?;
    Ok(lib)
}

/// Turns apps found in store accounts into app entries. The same package
/// found in several stores becomes one app with all those stores ticked;
/// a package (or, for Microsoft, a name) already in the library adds the
/// store to that app instead of a new one. Nothing is saved here.
pub fn merge_found(lib: &Library, found: &[crate::adapters::ListedApp]) -> Vec<App> {
    let mut out: Vec<App> = vec![];
    for f in found {
        let pkg = f.package.trim().to_string();
        let name = f
            .name
            .clone()
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| pkg.clone());
        let by_id = f.store == "microsoft";
        let matches = |a: &App| {
            if by_id {
                f.app_id.as_deref().is_some_and(|id| !id.trim().is_empty() && a.store_app_id("microsoft") == Some(id.trim()))
            } else {
                !pkg.is_empty()
                    && [&a.android_package, &a.harmony_bundle, &a.ios_bundle_id, &a.macos_bundle_id]
                        .iter()
                        .any(|p| p.trim() == pkg)
            }
        };
        let idx = match out.iter().position(&matches) {
            Some(i) => i,
            None => {
                let base = lib
                    .apps
                    .iter()
                    .find(|a| matches(a))
                    .cloned()
                    .unwrap_or(App {
                        name: name.clone(),
                        ..Default::default()
                    });
                out.push(base);
                out.len() - 1
            }
        };
        let app = &mut out[idx];
        match f.store.as_str() {
            "app_store" => app.ios_bundle_id = pkg.clone(),
            "mac_app_store" => app.macos_bundle_id = pkg.clone(),
            "huawei_harmony" => app.harmony_bundle = pkg.clone(),
            "microsoft" => {}
            _ => {
                if !pkg.is_empty() {
                    app.android_package = pkg.clone()
                }
            }
        }
        if STORES_WITH_APP_ID.contains(&f.store.as_str()) {
            if let Some(id) = f.app_id.as_ref().filter(|x| !x.trim().is_empty()) {
                app.store_ids.insert(f.store.clone(), id.trim().to_string());
            }
        }
        if !app.stores.contains(&f.store) {
            app.stores.push(f.store.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> PathBuf {
        std::env::temp_dir()
            .join(format!("apprecch-apps-{}-{}", std::process::id(), new_id()))
            .join("apps.json")
    }

    fn sample() -> App {
        App {
            name: " 轻记账 ".into(),
            android_package: "com.example.penny".into(),
            harmony_bundle: "com.example.penny.harmony".into(),
            stores: vec!["oppo".into(), "huawei_harmony".into()],
            ..Default::default()
        }
    }

    #[test]
    fn add_edit_switch_delete() {
        let p = tmp();
        assert!(load(&p).unwrap().apps.is_empty());
        let lib = upsert(&p, sample()).unwrap();
        let a = lib.apps[0].clone();
        assert_eq!(a.name, "轻记账");
        assert_eq!(lib.current.as_deref(), Some(a.id.as_str()));

        let mut b = sample();
        b.name = "Second".into();
        let lib = upsert(&p, b).unwrap();
        assert_eq!(lib.apps.len(), 2);
        let b_id = lib.apps[1].id.clone();

        let mut a2 = a.clone();
        a2.name = "Renamed".into();
        let lib = upsert(&p, a2).unwrap();
        assert_eq!(lib.apps.len(), 2);
        assert_eq!(lib.apps[0].name, "Renamed");

        let lib = set_current(&p, &a.id).unwrap();
        assert_eq!(lib.current.as_deref(), Some(a.id.as_str()));
        let lib = delete(&p, &a.id).unwrap();
        assert_eq!(lib.current, Some(b_id));
        std::fs::remove_dir_all(p.parent().unwrap()).ok();
    }

    #[test]
    fn package_per_store() {
        let mut a = sample();
        assert_eq!(a.package_for("oppo"), Some("com.example.penny"));
        assert_eq!(
            a.package_for("huawei_harmony"),
            Some("com.example.penny.harmony")
        );
        assert_eq!(a.package_for("app_store"), None);
        assert_eq!(a.package_for("microsoft"), None);
        a.store_ids
            .insert("microsoft".into(), " 9NBLGGH4R315 ".into());
        assert_eq!(a.package_for("microsoft"), Some("9NBLGGH4R315"));
        assert_eq!(a.store_app_id("amazon"), None);
    }

    #[test]
    fn rejects_bad_input() {
        let mut a = sample();
        a.name = " ".into();
        a.android_package = "not a package".into();
        a.store_ids.insert("tencent".into(), "1101 bad".into());
        a.stores.push("nope".into());
        assert_eq!(
            validate(&a),
            vec!["name", "android_package", "stores", "store_ids"]
        );
    }

    #[test]
    fn merge_found_apps() {
        use crate::adapters::ListedApp;
        let f = |store: &str, pkg: &str, name: &str, id: Option<&str>| ListedApp {
            store: store.into(),
            package: pkg.into(),
            name: Some(name.into()),
            app_id: id.map(String::from),
        };
        let lib = Library {
            apps: vec![App {
                id: "x".into(),
                name: "Old".into(),
                android_package: "com.a".into(),
                stores: vec!["oppo".into()],
                ..Default::default()
            }],
            current: None,
        };
        let out = merge_found(
            &lib,
            &[
                f("app_store", "com.a", "A", Some("1")),
                f("samsung", "com.a", "A", Some("s1")),
                f("app_store", "com.b", "B", Some("2")),
                f("microsoft", "Contoso.B", "B", Some("9NB")),
            ],
        );
        // Identical display names do not prove that two store entries are one app.
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].id, "x");
        assert_eq!(out[0].ios_bundle_id, "com.a");
        assert_eq!(out[0].stores, vec!["oppo", "app_store", "samsung"]);
        assert_eq!(out[1].name, "B");
        assert_eq!(out[1].stores, vec!["app_store"]);
        assert_eq!(out[2].stores, vec!["microsoft"]);
        assert_eq!(out[2].store_app_id("microsoft"), Some("9NB"));
        assert_eq!(out[1].android_package, "");
    }

    #[test]
    fn separate_mac_and_ios_ids_survive_reload_with_legacy_fallback() {
        let mut a=App{ios_bundle_id:"org.example.ios".into(),..Default::default()};
        assert_eq!(a.package_for("mac_app_store"),Some("org.example.ios"));
        a.macos_bundle_id="org.example.mac".into();
        let b:App=serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
        assert_eq!(b.package_for("mac_app_store"),Some("org.example.mac"));
        assert_eq!(b.package_for("app_store"),Some("org.example.ios"));
    }

}
