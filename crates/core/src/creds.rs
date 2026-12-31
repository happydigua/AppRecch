//! Store credentials.
//!
//! Saved credentials live in one private, optionally age-encrypted file on this computer,
//! `secrets.json` in AppRecch's data folder (folder 0700, file 0600), one
//! entry per credential set. The OS keychain is not used. For CI they can come from
//! environment variables instead: `APPRECCH_<SET>_<FIELD>`, for example
//! `APPRECCH_OPPO_CLIENT_SECRET`.
//!
//! Nothing in this module ever hands a secret back to a shell: callers can
//! save, delete and ask "is it configured?", and only the adapters read
//! the values.

use std::collections::BTreeMap;
use std::sync::Mutex;

use serde::Serialize;

pub type Values = BTreeMap<String, String>;


#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Text,
    Secret,
    /// A path to a local file, or pasted file contents (PEM / JSON).
    File,
}

#[derive(Debug, Clone, Serialize)]
pub struct Field {
    pub key: &'static str,
    pub label_zh: &'static str,
    pub label_en: &'static str,
    pub kind: FieldKind,
    pub required: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CredentialSet {
    /// Keychain entry name, e.g. `huawei` (shared by Huawei Android and HarmonyOS).
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    /// Where in the store's console to create these credentials.
    pub help_zh: &'static str,
    pub help_en: &'static str,
    /// Official store developer console URL.
    pub console_url: &'static str,
    /// Direct URL to the API key / credentials page or docs.
    pub api_url: &'static str,
    pub fields: Vec<Field>,
}

const fn field(
    key: &'static str,
    label_zh: &'static str,
    label_en: &'static str,
    kind: FieldKind,
) -> Field {
    Field {
        key,
        label_zh,
        label_en,
        kind,
        required: true,
    }
}

/// Every credential set the adapters understand.
pub fn sets() -> Vec<CredentialSet> {
    use FieldKind::*;
    vec![
        CredentialSet {
            id: "huawei",
            name_zh: "华为 AppGallery Connect",
            name_en: "Huawei AppGallery Connect",
            help_zh: "AppGallery Connect → 用户与访问 → API 密钥 → Connect API，创建团队级 API 客户端（角色选 App 管理员）",
            help_en: "AppGallery Connect → Users and permissions → API key → Connect API: create a team-level API client with the App administrator role",
            console_url: "https://developer.huawei.com/consumer/cn/",
            api_url: "https://developer.huawei.com/consumer/cn/",
            fields: vec![
                field("client_id", "客户端 ID", "Client ID", Text),
                field("client_secret", "密钥", "Key (client secret)", Secret),
            ],
        },
        CredentialSet {
            id: "honor",
            name_zh: "荣耀开发者服务平台",
            name_en: "Honor Developer",
            help_zh: "荣耀开发者服务平台 → 管理中心 → API 管理 → 创建凭证（应用市场发布服务）",
            help_en: "Honor Developer → Management center → API management → create credentials for the AppMarket publishing service",
            console_url: "https://developer.honor.com/en/",
            api_url: "https://developer.honor.com/en/",
            fields: vec![
                field("client_id", "客户端 ID", "Client ID", Text),
                field("client_secret", "客户端密钥", "Client secret", Secret),
            ],
        },
        CredentialSet {
            id: "xiaomi",
            name_zh: "小米开放平台",
            name_en: "Xiaomi Open Platform",
            help_zh: "小米开放平台 → 管理中心 → 应用自动发布接口：拿到私钥，下载公钥证书文件（.cer）",
            help_en: "Xiaomi Open Platform → Console → automatic publishing API: copy the private key and download the public key certificate (.cer)",
            console_url: "https://dev.mi.com/",
            api_url: "https://dev.mi.com/",
            fields: vec![
                field("email", "开发者账号邮箱", "Developer account email", Text),
                field("private_key", "私钥", "Private key", Secret),
                field("cert_file", "公钥证书（粘贴文本或文件路径）", "Public key certificate (paste PEM or file path)", File),
            ],
        },
        CredentialSet {
            id: "oppo",
            name_zh: "OPPO 开放平台",
            name_en: "OPPO Open Platform",
            help_zh: "OPPO 开放平台 → 管理中心 → 账号管理 → API 密钥（client_id / client_secret）",
            help_en: "OPPO Open Platform → Console → Account → API keys (client_id / client_secret)",
            console_url: "https://open.oppomobile.com/",
            api_url: "https://open.oppomobile.com/",
            fields: vec![
                field("client_id", "client_id", "Client ID", Text),
                field("client_secret", "client_secret", "Client secret", Secret),
            ],
        },
        CredentialSet {
            id: "vivo",
            name_zh: "vivo 开放平台",
            name_en: "vivo Open Platform",
            help_zh: "vivo 开放平台 → 管理中心 → 账号管理 → API 管理，申请开通后拿到 access_key / access_secret",
            help_en: "vivo Open Platform → Console → Account → API management: request access, then copy access_key / access_secret",
            console_url: "https://dev.vivo.com.cn/",
            api_url: "https://dev.vivo.com.cn/",
            fields: vec![
                field("access_key", "access_key", "Access key", Text),
                field("access_secret", "access_secret", "Access secret", Secret),
            ],
        },
        CredentialSet {
            id: "tencent",
            name_zh: "应用宝开放平台",
            name_en: "Tencent MyApp (应用宝)",
            help_zh: "应用宝开放平台 → 管理中心 → 账户管理 → API发布接口，申请开通后拿到 access_secret；user_id 在账户信息里。每个应用还要在“应用”页填上应用宝的 app ID。接口细节还没有用真实账号核实过",
            help_en: "Tencent MyApp console → Account → API publishing: request access to get access_secret; user_id is under account info. Each app also needs its MyApp app ID on the Apps page. Not yet confirmed with a real account",
            console_url: "https://app.open.qq.com/",
            api_url: "https://app.open.qq.com/",
            fields: vec![
                field("user_id", "user_id", "User ID", Text),
                field("access_secret", "access_secret", "Access secret", Secret),
            ],
        },
        CredentialSet {
            id: "meizu",
            name_zh: "魅族开放平台",
            name_en: "Meizu Open Platform",
            help_zh: "魅族开放平台 → 控制台 → 开放接口，申请开通后拿到 client_id / client_secret",
            help_en: "Meizu Open Platform → Console → Open API: request access, then copy client_id / client_secret",
            console_url: "https://open.flyme.cn/",
            api_url: "https://open.flyme.cn/docs?id=333",
            fields: vec![
                field("client_id", "client_id", "Client ID", Text),
                field("client_secret", "client_secret", "Client secret", Secret),
            ],
        },
        CredentialSet {
            id: "apple",
            name_zh: "App Store Connect",
            name_en: "App Store Connect",
            help_zh: "App Store Connect → 用户和访问 → 集成 → App Store Connect API → 团队密钥：生成密钥（角色选 App 管理），记下 Issuer ID 和密钥 ID，下载 .p8 文件（只能下载一次）。App Store 和 Mac App Store 共用",
            help_en: "App Store Connect → Users and Access → Integrations → App Store Connect API → Team Keys: generate a key (App Manager role), note the Issuer ID and Key ID, download the .p8 (only once). Shared by App Store and Mac App Store",
            console_url: "https://appstoreconnect.apple.com/",
            api_url: "https://developer.apple.com/documentation/appstoreconnectapi/creating-api-keys-for-app-store-connect-api",
            fields: vec![
                field("issuer_id", "Issuer ID", "Issuer ID", Text),
                field("key_id", "密钥 ID", "Key ID", Text),
                field("key_file", ".p8 密钥（粘贴文本或文件路径）", ".p8 key (paste PEM or file path)", File),
            ],
        },
        CredentialSet {
            id: "google_play",
            name_zh: "Google Play 管理中心",
            name_en: "Google Play Console",
            help_zh: "Google Cloud 控制台：启用 Google Play Android Developer API，创建服务账号并下载 JSON 密钥；再到 Play 管理中心 → 用户和权限，邀请这个服务账号的邮箱并给它查看应用的权限",
            help_en: "Google Cloud console: enable the Google Play Android Developer API, create a service account and download its JSON key; then in Play Console → Users and permissions, invite the service account's email with access to your apps",
            console_url: "https://play.google.com/console/",
            api_url: "https://developers.google.com/android-publisher/getting_started",
            fields: vec![field("key_file", "服务账号 JSON 密钥（粘贴文本或文件路径）", "Service account JSON key (paste JSON or file path)", File)],
        },
        CredentialSet {
            id: "huawei_global",
            name_zh: "华为 AppGallery Connect（海外）",
            name_en: "Huawei AppGallery Connect (global)",
            help_zh: "海外开发者账号：AppGallery Connect → 用户与访问 → API 密钥 → Connect API 创建团队级 API 客户端。站点填数据存储地：dre（德国）、dra（新加坡）或 drru（俄罗斯）",
            help_en: "Overseas developer account: AppGallery Connect → Users and permissions → API key → Connect API, create a team-level client. Site is your data location: dre (Germany), dra (Singapore) or drru (Russia)",
            console_url: "https://developer.huawei.com/consumer/en/service/josp/agc/index.html",
            api_url: "https://developer.huawei.com/consumer/en/service/josp/agc/index.html",
            fields: vec![
                field("client_id", "客户端 ID", "Client ID", Text),
                field("client_secret", "密钥", "Key (client secret)", Secret),
                field("site", "站点（dre / dra / drru）", "Site (dre / dra / drru)", Text),
            ],
        },
        CredentialSet {
            id: "samsung",
            name_zh: "Samsung Galaxy Store Seller Portal",
            name_en: "Samsung Galaxy Store Seller Portal",
            help_zh: "Seller Portal → Assistance → API Service：创建服务账号，记下 Service Account ID，下载私钥文件",
            help_en: "Seller Portal → Assistance → API Service: create a service account, note its ID and download the private key",
            console_url: "https://seller.samsungapps.com/",
            api_url: "https://developer.samsung.com/galaxy-store/learn-about-seller-portal.html",
            fields: vec![
                field("service_account_id", "Service Account ID", "Service account ID", Text),
                field("key_file", "私钥（粘贴文本或文件路径）", "Private key (paste PEM or file path)", File),
            ],
        },
        CredentialSet {
            id: "microsoft",
            name_zh: "Microsoft Partner Center",
            name_en: "Microsoft Partner Center",
            help_zh: "Partner Center → 账户设置 → 用户 → Azure AD 应用程序：关联或新建一个 Azure AD 应用（角色选 Manager），记下租户 ID、客户端 ID，再新建一个密钥。每个应用要在“应用”页填上 Store ID。只支持 MSIX 应用",
            help_en: "Partner Center → Account settings → Users → Azure AD applications: add an app (Manager role), note the tenant ID and client ID, create a key. Each app needs its Store ID on the Apps page. MSIX apps only",
            console_url: "https://partner.microsoft.com/en-us/dashboard/apps-and-games",
            api_url: "https://partner.microsoft.com/en-us/dashboard/apps-and-games",
            fields: vec![
                field("tenant_id", "租户 ID", "Tenant ID", Text),
                field("client_id", "客户端 ID", "Client ID", Text),
                field("client_secret", "密钥", "Client secret", Secret),
            ],
        },
        CredentialSet {
            id: "amazon",
            name_zh: "Amazon Developer Console",
            name_en: "Amazon Developer Console",
            help_zh: "Amazon Developer Console → Apps & Services → API Access → App Submission API：新建安全配置文件，拿到 Client ID 和 Client Secret。每个应用最好在“应用”页填上 Amazon App ID",
            help_en: "Amazon Developer Console → Apps & Services → API Access → App Submission API: create a security profile and copy its client ID and secret. Add each app's Amazon App ID on the Apps page",
            console_url: "https://developer.amazon.com/",
            api_url: "https://developer.amazon.com/",
            fields: vec![
                field("client_id", "Client ID", "Client ID", Text),
                field("client_secret", "Client Secret", "Client secret", Secret),
            ],
        },
        CredentialSet {
            id: "rustore",
            name_zh: "RuStore Console",
            name_en: "RuStore Console",
            help_zh: "RuStore Console → 公司 → API RuStore：生成密钥，记下密钥 ID，复制私钥",
            help_en: "RuStore Console → Company → RuStore API: generate a key, note its key ID and copy the private key",
            console_url: "https://console.rustore.ru/",
            api_url: "https://console.rustore.ru/",
            fields: vec![
                field("key_id", "密钥 ID", "Key ID", Text),
                field("private_key", "私钥", "Private key", Secret),
            ],
        },
    ]
}

pub fn set(id: &str) -> Option<CredentialSet> {
    sets().into_iter().find(|s| s.id == id)
}

/// Which credential set a store uses.
pub fn set_for_store(store_id: &str) -> Option<&'static str> {
    match store_id {
        "huawei_android" | "huawei_harmony" => Some("huawei"),
        "honor" => Some("honor"),
        "xiaomi" => Some("xiaomi"),
        "oppo" => Some("oppo"),
        "vivo" => Some("vivo"),
        "tencent" => Some("tencent"),
        "meizu" => Some("meizu"),
        "app_store" | "mac_app_store" => Some("apple"),
        "google_play" => Some("google_play"),
        "appgallery_global" => Some("huawei_global"),
        "samsung" => Some("samsung"),
        "microsoft" => Some("microsoft"),
        "amazon" => Some("amazon"),
        "rustore" => Some("rustore"),
        _ => None,
    }
}

/// Where credentials are kept.
pub trait Vault: Sync {
    /// Only persisted entries belong in backups, never deployment overrides.
    fn stored(&self, id: &str) -> Result<Option<Values>, String> {
        self.load(id)
    }
    fn entries(&self, _prefix: &str) -> Result<Vec<String>, String> {
        Err("vault cannot enumerate stored entries".into())
    }
    fn purge(&self, prefix: &str) -> Result<(), String> {
        for k in self.entries(prefix)? {
            self.delete(&k)?;
        }
        Ok(())
    }
    /// Commit restored credentials together. File-backed implementations replace one vault file.
    fn save_many(&self, pending: &BTreeMap<String, Values>) -> Result<(), String> {
        let mut old = Vec::new();
        for k in pending.keys() {
            old.push((k, self.stored(k)?));
        }
        for (i, (k, v)) in pending.iter().enumerate() {
            if let Err(e) = self.save(k, v) {
                for (id, value) in old[..i].iter().rev() {
                    match value {
                        Some(v) => self.save(id, v)?,
                        None => self.delete(id)?,
                    }
                }
                return Err(e);
            }
        }
        Ok(())
    }
    fn load(&self, set_id: &str) -> Result<Option<Values>, String>;
    fn save(&self, set_id: &str, values: &Values) -> Result<(), String>;
    fn delete(&self, set_id: &str) -> Result<(), String>;
}

/// The local secrets file for the active client (see `clients`), with
/// environment variables taking precedence.
#[derive(Default)]
pub struct Keychain;

/// The local secrets file without client namespacing. (The name is from
/// the OS keychain it replaced; AppRecch no longer uses the keychain.)
#[derive(Default)]
pub struct RawKeychain;

fn env_values(set_id: &str) -> Option<Values> {
    env_values_with(&set_id.to_uppercase(), set_id)
}

/// Values from `APPRECCH_<prefix>_<FIELD>` variables, when every required
/// field of `set_id` is set.
pub fn env_values_with(prefix: &str, set_id: &str) -> Option<Values> {
    let set = set(set_id)?;
    let mut out = Values::new();
    for f in &set.fields {
        let name = format!("APPRECCH_{}_{}", prefix, f.key.to_uppercase());
        match std::env::var(&name) {
            Ok(v) if !v.is_empty() => {
                out.insert(f.key.to_string(), v);
            }
            _ if f.required => return None,
            _ => {}
        }
    }
    Some(out)
}

impl Vault for Keychain {
    fn save_many(&self, pending: &BTreeMap<String, Values>) -> Result<(), String> {
        let client = crate::clients::active();
        if client == "_unavailable" {
            return Err("Client unavailable".into());
        }
        crate::clients::ClientVault::new(&RawKeychain, &client).save_many(pending)?;
        // A confirmed restore/import must become effective immediately. Keep
        // unrelated session credentials intact, even for other accounts.
        for id in pending.keys() {
            crate::protection::forget(&crate::clients::namespaced(&client, id))?;
        }
        Ok(())
    }
    fn stored(&self, id: &str) -> Result<Option<Values>, String> {
        RawKeychain.load(&crate::clients::namespaced(&crate::clients::active(), id))
    }
    fn entries(&self, prefix: &str) -> Result<Vec<String>, String> {
        crate::clients::ClientVault::new(&RawKeychain, &crate::clients::active()).entries(prefix)
    }
    fn load(&self, set_id: &str) -> Result<Option<Values>, String> {
        // APPRECCH_<CLIENT>_<SET>_<FIELD>, then APPRECCH_<SET>_<FIELD>,
        // then the client's saved entry.
        let client = crate::clients::active();
        if client == "_unavailable" {
            return Err("Client unavailable".into());
        }
        if let Some(v)=crate::protection::lookup(&crate::clients::namespaced(&client,set_id))? {return Ok(Some(v))}
        let v = crate::clients::ClientVault::new(&RawKeychain, &client);
        if !set_id.contains('#') {
            if let Some(x) = crate::clients::client_env(&client, set_id) {
                return Ok(Some(x));
            }
            if client == crate::clients::DEFAULT {
                if let Some(x) = env_values(set_id) {
                    return Ok(Some(x));
                }
            }
        }
        v.load(set_id)
    }

    fn save(&self, set_id: &str, values: &Values) -> Result<(), String> {
        let client = crate::clients::active();
        if client == "_unavailable" {
            return Err("Client unavailable".into());
        }
        crate::clients::ClientVault::new(&RawKeychain, &client).save(set_id, values)?;
        crate::protection::forget(&crate::clients::namespaced(&client,set_id))?;
        Ok(())
    }

    fn delete(&self, set_id: &str) -> Result<(), String> {
        let client=crate::clients::active();
        if crate::protection::forget(&crate::clients::namespaced(&client,set_id))? {return Ok(())}
        crate::clients::ClientVault::new(&RawKeychain, &client).delete(set_id)
    }
}

/// The local secrets file: `<AppRecch data folder>/secrets.json`, readable
/// only by this user (folder 0700, file 0600), written atomically. Never
/// in a project folder. With protection enabled its contents are age ciphertext.
pub fn secrets_path() -> std::path::PathBuf {
    crate::clients::root().join("secrets.json")
}

static FILE_LOCK: Mutex<()> = Mutex::new(());

fn read_all(path: &std::path::Path) -> Result<BTreeMap<String, Values>, String> {
    let root=path.parent().ok_or("no folder")?;
    match std::fs::read(path) {
        Ok(s) => serde_json::from_slice(&crate::protection::decode_json(root,s)?).map_err(|_| "Invalid AppRecch data".to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            crate::protection::encode_json(root,b"{}")?;
            Ok(BTreeMap::new())
        },
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write_all(path: &std::path::Path, all: &BTreeMap<String, Values>) -> Result<(), String> {
    let dir = path.parent().ok_or("no folder")?;
    crate::private::protect(dir)?;
    let plain=serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?;
    crate::private::write(path, &crate::protection::encode_json(dir,&plain)?)
}

/// A vault in one local file (see [`secrets_path`]).
pub struct FileVault(pub std::path::PathBuf);

impl Vault for FileVault {
    fn save_many(&self, pending: &BTreeMap<String, Values>) -> Result<(), String> {
        if pending.is_empty() {
            return Ok(());
        }
        let _g = FILE_LOCK.lock().unwrap();
        let _file = crate::private::lock(&self.0.with_extension("lock"), true)?;
        let mut all = read_all(&self.0)?;
        all.extend(pending.clone());
        write_all(&self.0, &all)
    }
    fn entries(&self, prefix: &str) -> Result<Vec<String>, String> {
        Ok(read_all(&self.0)?.into_keys().filter(|k| k.starts_with(prefix)).collect())
    }
    fn purge(&self, prefix: &str) -> Result<(), String> {
        let _g = FILE_LOCK.lock().unwrap();
        let _file = crate::private::lock(&self.0.with_extension("lock"), true)?;
        let mut all = read_all(&self.0)?;
        all.retain(|k, _| !k.starts_with(prefix));
        write_all(&self.0, &all)
    }
    fn load(&self, id: &str) -> Result<Option<Values>, String> {
        let _g = FILE_LOCK.lock().unwrap();
        Ok(read_all(&self.0)?.remove(id))
    }
    fn save(&self, id: &str, values: &Values) -> Result<(), String> {
        let _g = FILE_LOCK.lock().unwrap();
        let _file = crate::private::lock(&self.0.with_extension("lock"), true)?;
        let mut all = read_all(&self.0)?;
        all.insert(id.to_string(), values.clone());
        write_all(&self.0, &all)
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        let _g = FILE_LOCK.lock().unwrap();
        let _file = crate::private::lock(&self.0.with_extension("lock"), true)?;
        let mut all = read_all(&self.0)?;
        if all.remove(id).is_some() {
            write_all(&self.0, &all)?;
        }
        Ok(())
    }
}

impl Vault for RawKeychain {
    fn save_many(&self, pending: &BTreeMap<String, Values>) -> Result<(), String> {
        FileVault(secrets_path()).save_many(pending)
    }
    fn entries(&self, prefix: &str) -> Result<Vec<String>, String> {
        FileVault(secrets_path()).entries(prefix)
    }
    fn purge(&self, prefix: &str) -> Result<(), String> {
        FileVault(secrets_path()).purge(prefix)
    }
    fn load(&self, id: &str) -> Result<Option<Values>, String> {
        FileVault(secrets_path()).load(id)
    }
    fn save(&self, id: &str, values: &Values) -> Result<(), String> {
        FileVault(secrets_path()).save(id, values)
    }
    fn delete(&self, id: &str) -> Result<(), String> {
        FileVault(secrets_path()).delete(id)
    }
}

/// In-memory vault for tests.
#[derive(Default)]
pub struct MemoryVault(pub Mutex<BTreeMap<String, Values>>);

impl Vault for MemoryVault {
    fn entries(&self, prefix: &str) -> Result<Vec<String>, String> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect())
    }
    fn load(&self, set_id: &str) -> Result<Option<Values>, String> {
        Ok(self.0.lock().unwrap().get(set_id).cloned())
    }
    fn save(&self, set_id: &str, values: &Values) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .insert(set_id.to_string(), values.clone());
        Ok(())
    }
    fn delete(&self, set_id: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(set_id);
        Ok(())
    }
}

/// Returns `true` when a `FieldKind::File` value holds pasted file contents
/// (PEM block, JSON object, or multi-line text) rather than a filesystem path.
pub fn is_inline_file_content(s: &str) -> bool {
    let t = s.trim();
    t.starts_with("-----BEGIN ")
        || (t.starts_with('{') && t.ends_with('}'))
        || t.contains('\n')
        || t.contains('\r')
}

/// Check values against a set's fields: trims them and reports what's missing.
pub fn validate(set_id: &str, values: &Values) -> Result<Values, Vec<&'static str>> {
    let Some(set) = set(set_id) else {
        return Err(vec![]);
    };
    let mut out = Values::new();
    let mut missing = vec![];
    for f in &set.fields {
        let v = values.get(f.key).map(|v| v.trim()).unwrap_or("");
        if v.is_empty() {
            if f.required {
                missing.push(f.key);
            }
        } else {
            out.insert(f.key.to_string(), v.to_string());
        }
    }
    if missing.is_empty() {
        Ok(out)
    } else {
        Err(missing)
    }
}

/// Replace every secret value found in `text` with `***`.
pub fn redact(text: &str, values: &Values) -> String {
    // Authentication headers, temporary grants and signed upload URLs can
    // contain values issued by a store that are absent from the local vault.
    let lower=text.to_ascii_lowercase();
    if ["authorization:", "authorization=", "bearer ", "basic ", "-----begin ", "access_token", "access_token=", "access-token:", "refresh_token", "private_key", "client_secret", "password=", "password:", "password\"", "set-cookie:", "cookie:", "x-amz-", "x-goog-", "signature=", "token=", "apikey=", "api_key=", "secret=", "sig=", "key="]
        .iter().any(|key|lower.contains(key)) ||
        lower.split_whitespace().any(|w|w.contains("://") && (w.contains('?') || w.contains('@'))) {
        return "***".into();
    }
    let mut out = text.to_string();
    let mut longest: Vec<_> = values.values().collect();
    longest.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for v in longest {
        if !v.is_empty() {
            out = out.replace(v.as_str(), "***");
        }
    }
    out
}

/// Configured or not, per set. Never includes values.
#[derive(Debug, Clone, Serialize)]
pub struct SetStatus {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub configured: bool,
    /// Set when the local secrets file could not be read.
    pub error: Option<String>,
}

pub fn statuses(vault: &dyn Vault) -> Vec<SetStatus> {
    sets()
        .into_iter()
        .map(|s| {
            let (configured, error) = match vault.load(s.id) {
                Ok(Some(v)) => (validate(s.id, &v).is_ok(), None),
                Ok(None) => (false, None),
                Err(e) => (false, Some(e)),
            };
            SetStatus {
                id: s.id,
                name_zh: s.name_zh,
                name_en: s.name_en,
                configured,
                error,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_adapter_store_has_a_set() {
        for id in [
            "huawei_android",
            "huawei_harmony",
            "honor",
            "xiaomi",
            "oppo",
            "vivo",
            "tencent",
            "meizu",
            "app_store",
            "mac_app_store",
            "google_play",
            "appgallery_global",
            "samsung",
            "microsoft",
            "amazon",
            "rustore",
        ] {
            let set_id = set_for_store(id).unwrap();
            assert!(set(set_id).is_some(), "{id}");
        }
        assert!(set_for_store("onestore").is_none());
    }

    #[test]
    fn validate_trims_and_reports_missing() {
        let mut v = Values::new();
        v.insert("client_id".into(), "  abc ".into());
        assert_eq!(validate("oppo", &v), Err(vec!["client_secret"]));
        v.insert("client_secret".into(), "s3cret-value".into());
        let ok = validate("oppo", &v).unwrap();
        assert_eq!(ok["client_id"], "abc");
    }

    #[test]
    fn redact_hides_values() {
        let mut v = Values::new();
        v.insert("client_secret".into(), "s3cret-value".into());
        assert_eq!(redact("bad key s3cret-value", &v), "bad key ***");
    }

    #[test]
    fn statuses_never_carry_values() {
        let vault = MemoryVault::default();
        let mut v = Values::new();
        v.insert("client_id".into(), "id-123456".into());
        v.insert("client_secret".into(), "s3cret-value".into());
        vault.save("oppo", &v).unwrap();
        let json = serde_json::to_string(&statuses(&vault)).unwrap();
        assert!(!json.contains("s3cret-value"));
        assert!(!json.contains("id-123456"));
        let oppo = statuses(&vault)
            .into_iter()
            .find(|s| s.id == "oppo")
            .unwrap();
        assert!(oppo.configured);
    }

    #[test]
    fn file_vault_is_private_and_atomic() {
        let dir = std::env::temp_dir().join(format!("apprecch-fv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let v = FileVault(dir.join("secrets.json"));
        assert_eq!(v.load("x").unwrap(), None);
        let vals: Values = [("k".to_string(), "v".to_string())].into();
        v.save("x", &vals).unwrap();
        v.save("y", &vals).unwrap();
        assert_eq!(v.load("x").unwrap(), Some(vals));
        v.delete("x").unwrap();
        assert_eq!(v.load("x").unwrap(), None);
        assert!(v.load("y").unwrap().is_some());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join("secrets.json")).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        }
        assert!(std::fs::read_dir(&dir).unwrap().all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp")));
    }

    #[test]
    fn headers_and_signed_links_never_survive_diagnostics() {
        for s in ["Authorization: Bearer temporary", "unavailable https://example.invalid/item?signed=temporary",
                  "https://a:temporary@example.invalid", r#"{"access_token":"temporary"}"#, "X-Amz-Signature=temporary",
                  "Cookie: temporary", "password=temporary"] {
            assert!(!redact(s,&Values::new()).contains("temporary"));
        }
        assert_eq!(redact("Missing permissions",&Values::new()),"Missing permissions");
    }

}
