//! The signing vault: a local inventory of the files apps are signed and
//! published with — Android keystores (JKS or PKCS#12), iOS .p12
//! certificates and provisioning profiles, App Store Connect .p8 keys and
//! Google Play service-account JSON.
//!
//! Each file is copied into AppRecch's data folder on this computer (owner
//! read/write only) so a backup can include it; passwords go to the local
//! secrets file. The index (`signing.json`) holds only what is safe to show:
//! aliases, certificate subjects, fingerprints, expiry dates, key ids.
//! No function here returns key material or passwords.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use x509_cert::der::Decode;

use crate::creds::{Values, Vault};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Android keystore (JKS or PKCS#12 .jks/.keystore).
    Keystore,
    /// PKCS#12 certificate with its key (.p12/.pfx), e.g. iOS distribution.
    Pkcs12,
    /// iOS/macOS provisioning profile.
    Profile,
    /// App Store Connect API key (.p8).
    AppleKey,
    /// Google Play service account (.json).
    PlayServiceAccount,
    /// A certificate on its own (.cer/.crt/.pem/.der).
    Certificate,
}

/// One certificate in a keystore or .p12.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Cert {
    pub alias: String,
    pub subject: String,
    pub issuer: String,
    /// Upper-case hex with colons, as keytool and the store consoles show.
    pub sha256: String,
    pub sha1: String,
    pub md5: String,
    /// ISO 8601 (UTC).
    pub not_before: String,
    pub not_after: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    /// The developer's own label.
    pub label: String,
    pub file_name: String,
    /// File format detail: `jks`, `pkcs12`, `pem`, …
    pub format: String,
    #[serde(default)]
    pub certs: Vec<Cert>,
    /// Profile: name, kind (app_store, ad_hoc, …), team; key: key id.
    #[serde(default)]
    pub team_id: Option<String>,
    #[serde(default)]
    pub profile_name: Option<String>,
    #[serde(default)]
    pub profile_kind: Option<String>,
    #[serde(default)]
    pub app_id: Option<String>,
    #[serde(default)]
    pub key_id: Option<String>,
    #[serde(default)]
    pub client_email: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    /// ISO 8601: the earliest of the certificates' and profile's expiry.
    #[serde(default)]
    pub expires: Option<String>,
    /// A password is saved in the local secrets file for this file.
    #[serde(default)]
    pub has_password: bool,
    /// SHA-256 of the file itself, lower-case hex (to spot duplicates).
    pub file_sha256: String,
    pub added_at: u64,
}

impl Item {
    /// Days until `expires` (negative once expired).
    pub fn days_left(&self, now: u64) -> Option<i64> {
        let e = parse_iso(self.expires.as_deref()?)?;
        Some((e as i64 - now as i64).div_euclid(86_400))
    }
}

/// The active client's signing vault.
pub fn default_dir() -> PathBuf {
    crate::clients::active_dir().join("signing")
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("signing.json")
}

pub(crate) fn secret_id(id: &str) -> String {
    format!("signing.{id}")
}

/// Where the vault keeps its copy of an item's file.
pub fn stored_file(dir: &Path, item: &Item) -> PathBuf {
    let ext = Path::new(&item.file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bin");
    dir.join("files").join(format!("{}.{ext}", item.id))
}

pub fn list(dir: &Path) -> Vec<Item> {
    std::fs::read_to_string(index_path(dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_index(dir: &Path, items: &[Item]) -> Result<(), String> {
    crate::private::write(&index_path(dir),&serde_json::to_vec_pretty(items).map_err(|e|e.to_string())?)
}

/// Reads a signing file without saving anything. Keystores in PKCS#12
/// format and .p12 files need their password to show certificates; JKS
/// certificates are readable without one (a given password is checked).
pub fn inspect(path: &Path, password: Option<&str>) -> Result<Item, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();
    inspect_bytes(&file_name, &bytes, password)
}

pub fn inspect_bytes(
    file_name: &str,
    bytes: &[u8],
    password: Option<&str>,
) -> Result<Item, String> {
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let password = password.filter(|p| !p.is_empty());
    let mut item = Item {
        id: String::new(),
        kind: Kind::Certificate,
        label: Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(file_name)
            .to_string(),
        file_name: file_name.to_string(),
        format: String::new(),
        certs: vec![],
        team_id: None,
        profile_name: None,
        profile_kind: None,
        app_id: None,
        key_id: None,
        client_email: None,
        project_id: None,
        expires: None,
        has_password: password.is_some(),
        file_sha256: hex::encode(Sha256::digest(bytes)),
        added_at: crate::cache::now(),
    };
    let text = std::str::from_utf8(bytes).ok();

    if bytes.starts_with(&[0xFE, 0xED, 0xFE, 0xED]) {
        item.kind = Kind::Keystore;
        item.format = "jks".into();
        item.certs = jks_certs(bytes, password)?;
    } else if ext == "mobileprovision" || ext == "provisionprofile" {
        let (p, cert) = crate::package::provision(bytes).ok_or("not a provisioning profile")?;
        item.kind = Kind::Profile;
        item.format = "mobileprovision".into();
        item.team_id = Some(p.team_id).filter(|t| !t.is_empty());
        item.profile_name = Some(p.name);
        item.profile_kind = Some(p.kind);
        item.app_id = profile_app_id(bytes);
        item.expires = Some(p.expires);
        if let Some(der) = cert {
            item.certs.push(cert_info("", &der)?);
        }
    } else if ext == "p7b" {
        parse_harmony_p7b(bytes, &mut item)?;
    } else if text.is_some_and(|t| t.trim_start().starts_with("-----BEGIN PRIVATE KEY-----")) {
        item.kind = Kind::AppleKey;
        item.format = "p8".into();
        // App Store Connect names it AuthKey_<KEY ID>.p8.
        item.key_id = Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix("AuthKey_"))
            .map(String::from);
    } else if let Some(j) = text
        .and_then(|t| serde_json::from_str::<serde_json::Value>(t).ok())
        .filter(|j| j["type"] == "service_account")
    {
        item.kind = Kind::PlayServiceAccount;
        item.format = "json".into();
        item.client_email = j["client_email"].as_str().map(String::from);
        item.project_id = j["project_id"].as_str().map(String::from);
        item.key_id = j["private_key_id"].as_str().map(String::from);
    } else if let Some(t) = text.filter(|t| t.contains("-----BEGIN CERTIFICATE-----")) {
        item.format = "pem".into();
        for block in t.split("-----BEGIN CERTIFICATE-----").skip(1) {
            let b64: String = block
                .split("-----END CERTIFICATE-----")
                .next()
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect();
            use base64::Engine;
            let der = base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|_| "bad PEM certificate")?;
            item.certs.push(cert_info("", &der)?);
        }
    } else if matches!(ext.as_str(), "cer" | "crt" | "der")
        && x509_cert::Certificate::from_der(bytes).is_ok()
    {
        item.format = "der".into();
        item.certs.push(cert_info("", bytes)?);
    } else if bytes.first() == Some(&0x30) {
        // PKCS#12: .p12/.pfx, or an Android keystore made by Java 9+.
        item.kind = if matches!(ext.as_str(), "p12" | "pfx") {
            Kind::Pkcs12
        } else {
            Kind::Keystore
        };
        item.format = "pkcs12".into();
        let Some(pw) = password else {
            return Err("needs_password".into());
        };
        let ks = p12_keystore::KeyStore::from_pkcs12(
            bytes,
            pw,
            p12_keystore::Pkcs12ImportPolicy::Relaxed,
        )
        .map_err(|_| "wrong password, or not a keystore".to_string())?;
        for (alias, e) in ks.entries() {
            match e {
                p12_keystore::KeyStoreEntry::PrivateKeyChain(c) => {
                    if let Some(first) = c.certs().first() {
                        item.certs.push(cert_info(alias, first.as_der())?);
                    }
                }
                p12_keystore::KeyStoreEntry::Certificate(c) => {
                    item.certs.push(cert_info(alias, c.as_der())?)
                }
                _ => {}
            }
        }
    } else {
        return Err("not a keystore, .p12, provisioning profile, .p8 key, service account JSON or certificate".into());
    }
    if item.kind != Kind::Profile {
        item.expires = item.certs.iter().map(|c| c.not_after.clone()).min();
    } else if let Some(c) = item.certs.first() {
        if c.not_after < *item.expires.as_ref().unwrap() {
            item.expires = Some(c.not_after.clone());
        }
    }
    Ok(item)
}

fn profile_app_id(cms: &[u8]) -> Option<String> {
    let start = cms.windows(5).position(|w| w == b"<?xml")?;
    let end = cms.windows(8).rposition(|w| w == b"</plist>")? + 8;
    let v = plist::Value::from_reader_xml(&cms[start..end]).ok()?;
    let e = v.as_dictionary()?.get("Entitlements")?.as_dictionary()?;
    e.get("application-identifier")
        .or_else(|| e.get("com.apple.application-identifier"))?
        .as_string()
        .map(String::from)
}

fn colon_hex(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn cert_info(alias: &str, der: &[u8]) -> Result<Cert, String> {
    let c = x509_cert::Certificate::from_der(der).map_err(|_| "unreadable certificate")?;
    let v = &c.tbs_certificate.validity;
    let iso = |t: &x509_cert::time::Time| {
        let s = t.to_unix_duration().as_secs();
        let (y, m, d) = crate::backup::civil_from_days((s / 86_400) as i64);
        let r = s % 86_400;
        format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
            r / 3600,
            r / 60 % 60,
            r % 60
        )
    };
    Ok(Cert {
        alias: alias.to_string(),
        subject: c.tbs_certificate.subject.to_string(),
        issuer: c.tbs_certificate.issuer.to_string(),
        sha256: colon_hex(&Sha256::digest(der)),
        sha1: colon_hex(&Sha1::digest(der)),
        md5: colon_hex(&md5::Md5::digest(der)),
        not_before: iso(&v.not_before),
        not_after: iso(&v.not_after),
    })
}

/// Seconds since the epoch for `YYYY-MM-DDTHH:MM:SSZ`.
fn parse_iso(s: &str) -> Option<u64> {
    let (date, time) = s.trim_end_matches('Z').split_once('T')?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':').map(|x| x.parse::<i64>().ok());
    let (hh, mm, ss) = (t.next()??, t.next()??, t.next().flatten().unwrap_or(0));
    // days_from_civil (Howard Hinnant)
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3600 + mm * 60 + ss).ok()
}

/// Certificates in a JKS keystore. Certificates are not encrypted in JKS;
/// with a password the file's integrity digest is checked too.
fn jks_certs(b: &[u8], password: Option<&str>) -> Result<Vec<Cert>, String> {
    let bad = || "damaged JKS keystore".to_string();
    let mut p = 4usize;
    let u32_at = |p: &mut usize| -> Result<u32, String> {
        let v = b.get(*p..*p + 4).ok_or_else(bad)?;
        *p += 4;
        Ok(u32::from_be_bytes(v.try_into().unwrap()))
    };
    let utf = |p: &mut usize| -> Result<String, String> {
        let l = b.get(*p..*p + 2).ok_or_else(bad)?;
        let l = u16::from_be_bytes([l[0], l[1]]) as usize;
        let s = b.get(*p + 2..*p + 2 + l).ok_or_else(bad)?;
        *p += 2 + l;
        Ok(String::from_utf8_lossy(s).into_owned())
    };
    let version = u32_at(&mut p)?;
    let count = u32_at(&mut p)?;
    let mut out = vec![];
    for _ in 0..count {
        let tag = u32_at(&mut p)?;
        let alias = utf(&mut p)?;
        p += 8; // timestamp
        let read_cert = |p: &mut usize| -> Result<Vec<u8>, String> {
            if version == 2 {
                utf(p)?; // "X.509"
            }
            let l = u32_at(p)? as usize;
            let der = b.get(*p..*p + l).ok_or_else(bad)?.to_vec();
            *p += l;
            Ok(der)
        };
        match tag {
            1 => {
                let l = u32_at(&mut p)? as usize;
                p += l; // encrypted private key: never read
                let n = u32_at(&mut p)?;
                for i in 0..n {
                    let der = read_cert(&mut p)?;
                    if i == 0 {
                        out.push(cert_info(&alias, &der)?);
                    }
                }
            }
            2 => {
                let der = read_cert(&mut p)?;
                out.push(cert_info(&alias, &der)?);
            }
            _ => return Err("unsupported JKS entry (JCEKS secret key?)".into()),
        }
    }
    if let Some(pw) = password {
        let body = b.get(..b.len().saturating_sub(20)).ok_or_else(bad)?;
        let mut h = Sha1::new();
        for u in pw.encode_utf16() {
            h.update(u.to_be_bytes());
        }
        h.update(b"Mighty Aphrodite");
        h.update(body);
        if h.finalize().as_slice() != &b[b.len() - 20..] {
            return Err("wrong password".into());
        }
    }
    Ok(out)
}

/// Copies a signing file into the vault, with its password (if any) in the
/// local secrets file. The original file is left where it is.
pub fn import(
    dir: &Path,
    vault: &dyn Vault,
    path: &Path,
    password: Option<&str>,
    label: Option<&str>,
) -> Result<Item, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
        .to_string();
    add_bytes(dir, vault, &name, &bytes, password, label)
}

pub fn add_bytes(
    dir: &Path,
    vault: &dyn Vault,
    file_name: &str,
    bytes: &[u8],
    password: Option<&str>,
    label: Option<&str>,
) -> Result<Item, String> {
    let mut item = inspect_bytes(file_name, bytes, password)?;
    let _lock = crate::private::lock(&dir.join(".signing.lock"), true)?;
    let mut items = list(dir);
    if let Some(old) = items.iter().find(|i| i.file_sha256 == item.file_sha256) {
        return Err(format!("already in the vault as \"{}\"", old.label));
    }
    item.id = format!("sig-{}", &item.file_sha256[..12]);
    if let Some(l) = label.map(str::trim).filter(|l| !l.is_empty()) {
        item.label = l.to_string();
    }
    let file=stored_file(dir,&item);
    crate::private::export(&file,bytes)?;
    if let Some(pw) = password.filter(|p| !p.is_empty()) {
        let mut v = Values::new();
        v.insert("password".into(), pw.to_string());
        if let Err(e)=vault.save(&secret_id(&item.id),&v){
            let _=std::fs::remove_file(file);
            return Err(e);
        }
    }
    items.push(item.clone());
    if let Err(e)=write_index(dir,&items){
        let _=std::fs::remove_file(file);
        let _=vault.delete(&secret_id(&item.id));
        return Err(e);
    }
    Ok(item)
}

pub fn rename(dir: &Path, id: &str, label: &str) -> Result<Vec<Item>, String> {
    let _lock = crate::private::lock(&dir.join(".signing.lock"), true)?;
    let mut items = list(dir);
    let it = items
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or("no such item")?;
    it.label = label.trim().to_string();
    write_index(dir, &items)?;
    Ok(items)
}

pub fn stored_path(dir: &Path, item: &Item) -> PathBuf {
    stored_file(dir, item)
}

/// Returns the saved password for a signing item, if one was stored.
pub fn get_password(vault: &dyn Vault, id: &str) -> Result<Option<String>, String> {
    let vals = vault.load(&secret_id(id))?;
    Ok(vals.and_then(|v| v.get("password").cloned()).filter(|s| !s.is_empty()))
}

/// Validates (for keystores/pkcs12) and saves/updates the password for an existing signing item.
pub fn set_password(dir: &Path, vault: &dyn Vault, id: &str, password: &str) -> Result<Vec<Item>, String> {
    let pw = password.trim();
    if pw.is_empty() {
        return Err("password cannot be empty".into());
    }
    let _lock = crate::private::lock(&dir.join(".signing.lock"), true)?;
    let mut items = list(dir);
    let it = items.iter_mut().find(|i| i.id == id).ok_or("no such item")?;
    let path = stored_file(dir, it);
    if path.is_file() && matches!(it.kind, Kind::Keystore | Kind::Pkcs12) {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let checked = inspect_bytes(&it.file_name, &bytes, Some(pw))?;
        if !checked.certs.is_empty() {
            it.certs = checked.certs;
            it.expires = checked.expires;
        }
    }
    let mut v = Values::new();
    v.insert("password".into(), pw.to_string());
    vault.save(&secret_id(id), &v)?;
    it.has_password = true;
    write_index(dir, &items)?;
    Ok(items)
}

/// Removes the vault's copy and the saved password. The original file, if
/// it still exists where it was imported from, is not touched.
pub fn remove(dir: &Path, vault: &dyn Vault, id: &str) -> Result<Vec<Item>, String> {
    let _lock = crate::private::lock(&dir.join(".signing.lock"), true)?;
    let mut items = list(dir);
    let Some(i) = items.iter().position(|x| x.id == id) else {
        return Err("no such item".into());
    };
    let it = items.remove(i);
    for path in [stored_file(dir,&it), dir.join("files").join(format!("{}.key.pem",it.id))] {
        if let Err(e)=std::fs::remove_file(path){if e.kind()!=std::io::ErrorKind::NotFound{return Err(e.to_string());}}
    }
    vault.delete(&secret_id(id))?;
    write_index(dir, &items)?;
    Ok(items)
}

/// What a backup carries for one item: the index entry, the file and
/// the password.
#[derive(Serialize, Deserialize)]
pub(crate) struct Packed {
    pub item: Item,
    pub file: String,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub legacy_pair:Option<String>,
}

pub(crate) fn pack(dir: &Path, vault: &dyn Vault) -> (Vec<Packed>, Vec<String>) {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut out = vec![];
    let mut warnings = vec![];
    for item in list(dir) {
        match std::fs::read(stored_file(dir, &item)) {
            Ok(bytes) => {
                let password = vault
                    .stored(&secret_id(&item.id))
                    .ok()
                    .flatten()
                    .and_then(|v| v.get("password").cloned());
                let pair=dir.join("files").join(format!("{}.key.pem",item.id));
                let legacy_pair=if pair.is_file(){
                    match std::fs::read(pair){Ok(bytes)=>Some(b64.encode(bytes)),Err(_)=>{ warnings.push("Unable to include legacy key pair".into());continue;}}
                } else {None};
                out.push(Packed {
                    legacy_pair,
                    item,
                    file: b64.encode(bytes),
                    password,
                });
            }
            Err(e) => warnings.push(format!("signing {}: {e}", item.label)),
        }
    }
    (out, warnings)
}

pub(crate) fn unpack(
    dir: &Path,
    vault: &dyn Vault,
    packed: Vec<Packed>,
    created: &mut Vec<PathBuf>,
) -> (Vec<String>, Vec<String>) {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut done = vec![];
    let mut warnings = vec![];
    let mut items = list(dir);
    for p in packed {
        if p.item.id.len()!=16 || !p.item.id.starts_with("sig-") || !p.item.id[4..].bytes().all(|b|b.is_ascii_hexdigit()) {
            warnings.push("Invalid signing identifier".into());continue;
        }
        if items.iter().any(|i| i.file_sha256 == p.item.file_sha256) {
            done.push(p.item.label);
            continue;
        }
        let r = b64
            .decode(&p.file)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                let digest = hex::encode(Sha256::digest(&bytes));
                if digest != p.item.file_sha256 || !digest.starts_with(&p.item.id[4..]) {
                    return Err("Signing file mismatch".into());
                }
                if let Some(pair) = p.legacy_pair {
                    let file = dir.join("files").join(format!("{}.key.pem", p.item.id));
                    crate::private::export(&file, &b64.decode(pair).map_err(|_| "Invalid key pair")?)?;
                    created.push(file);
                }
                let file = stored_file(dir, &p.item);
                crate::private::export(&file, &bytes)?;
                created.push(file);
                Ok(())
            })
            .and_then(|_| match &p.password {
                Some(pw) => {
                    let mut v = Values::new();
                    v.insert("password".into(), pw.clone());
                    vault.save(&secret_id(&p.item.id), &v)
                }
                None => Ok(()),
            });
        match r {
            Ok(()) => {
                done.push(p.item.label.clone());
                items.push(p.item);
            }
            Err(e) => warnings.push(format!("signing {}: {e}", p.item.label)),
        }
    }
    if let Err(e) = write_index(dir, &items) {
        warnings.push(format!("signing index: {e}"));
    }
    (done, warnings)
}

/// Items expired or expiring within `days`, soonest first.
pub fn expiring(items: &[Item], now: u64, days: i64) -> Vec<(Item, i64)> {
    let mut v: Vec<_> = items
        .iter()
        .filter_map(|i| Some((i.clone(), i.days_left(now)?)))
        .filter(|(_, d)| *d <= days)
        .collect();
    v.sort_by_key(|(_, d)| *d);
    v
}

/// Parses a Huawei HarmonyOS `.p7b` provisioning profile (CMS envelope
/// containing a UTF-8 JSON payload with `bundle-info`, `validity`, `type`
/// and embedded PEM certificate).
fn parse_harmony_p7b(bytes: &[u8], item: &mut Item) -> Result<(), String> {
    let text = String::from_utf8_lossy(bytes);
    let start = text
        .find("{\"")
        .ok_or("not a HarmonyOS .p7b provisioning profile")?;
    let slice = &text[start..];
    // Find matching closing brace of the top-level JSON object.
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut end = None;
    for (idx, ch) in slice.char_indices() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(idx + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let json_str = &slice[..end.ok_or("unterminated JSON in .p7b profile")?];
    let v: serde_json::Value =
        serde_json::from_str(json_str).map_err(|_| "invalid JSON in .p7b profile")?;

    item.kind = Kind::Profile;
    item.format = "p7b".into();
    let ptype = v["type"].as_str().unwrap_or("release");
    item.profile_kind = Some(format!("harmony_{ptype}"));
    item.profile_name = v["app-distribution-type"]
        .as_str()
        .map(|s| format!("HarmonyOS {ptype} ({s})"))
        .or_else(|| Some(format!("HarmonyOS {ptype}")));
    item.app_id = v["bundle-info"]["bundle-name"].as_str().map(String::from);
    item.team_id = v["bundle-info"]["developer-id"].as_str().map(String::from);

    if let Some(ts) = v["validity"]["not-after"].as_i64() {
        let secs = if ts > 10_000_000_000 { (ts / 1000) as u64 } else { ts.max(0) as u64 };
        let (y, m, d) = crate::backup::civil_from_days((secs / 86_400) as i64);
        let r = secs % 86_400;
        item.expires = Some(format!(
            "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
            r / 3600,
            r / 60 % 60,
            r % 60
        ));
    }

    for key in ["distribution-certificate", "development-certificate"] {
        if let Some(pem) = v["bundle-info"][key].as_str() {
            if pem.contains("-----BEGIN CERTIFICATE-----") {
                let b64: String = pem
                    .split("-----BEGIN CERTIFICATE-----")
                    .nth(1)
                    .unwrap_or("")
                    .split("-----END CERTIFICATE-----")
                    .next()
                    .unwrap_or("")
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                use base64::Engine;
                if let Ok(der) = base64::engine::general_purpose::STANDARD.decode(b64) {
                    if let Ok(ci) = cert_info(key, &der) {
                        item.certs.push(ci);
                    }
                }
            }
        }
    }
    Ok(())
}

// ---------- Pure-Rust PKCS#10 CSR builders & PKCS#12 helper ----------

fn der_len(n: usize) -> Vec<u8> {
    if n < 0x80 {
        vec![n as u8]
    } else if n < 0x100 {
        vec![0x81, n as u8]
    } else if n < 0x10000 {
        vec![0x82, (n >> 8) as u8, (n & 0xff) as u8]
    } else {
        vec![0x83, (n >> 16) as u8, ((n >> 8) & 0xff) as u8, (n & 0xff) as u8]
    }
}

fn der_tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + 4 + body.len());
    out.push(tag);
    out.extend(der_len(body.len()));
    out.extend_from_slice(body);
    out
}

fn der_seq(parts: &[&[u8]]) -> Vec<u8> {
    let body: Vec<u8> = parts.iter().flat_map(|p| p.iter().copied()).collect();
    der_tlv(0x30, &body)
}

fn der_set(inner: &[u8]) -> Vec<u8> {
    der_tlv(0x31, inner)
}

fn der_bit_string(bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(1 + bytes.len());
    body.push(0x00);
    body.extend_from_slice(bytes);
    der_tlv(0x03, &body)
}

fn der_name(rdns: &[(&[u8], &str)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (oid_tlv, val) in rdns {
        let utf8 = der_tlv(0x0C, val.as_bytes());
        let atv = der_seq(&[oid_tlv, &utf8]);
        body.extend(der_set(&atv));
    }
    der_tlv(0x30, &body)
}

fn pem_csr(der: &[u8]) -> String {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut out = String::from("-----BEGIN CERTIFICATE REQUEST-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str("-----END CERTIFICATE REQUEST-----\n");
    out
}

/// Generates a 2048-bit RSA private key (PKCS#8 PEM) and a PKCS#10 CSR (PEM)
/// for Apple Developer / App Store Connect certificate requests.
pub fn generate_rsa_csr(common_name: &str) -> Result<(Vec<u8>, String), String> {
    use rsa::pkcs1v15::SigningKey;
    use rsa::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
    use rsa::signature::{SignatureEncoding, Signer};
    use rsa::{RsaPrivateKey, RsaPublicKey};

    let priv_key = RsaPrivateKey::new(&mut rand::thread_rng(), 2048).map_err(|e| e.to_string())?;
    let pub_key = RsaPublicKey::from(&priv_key);
    let spki = pub_key.to_public_key_der().map_err(|e| e.to_string())?;
    let key_pem = priv_key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|e| e.to_string())?;

    // OID 2.5.4.3 (commonName)
    let oid_cn = [0x06, 0x03, 0x55, 0x04, 0x03];
    let subject = der_name(&[(&oid_cn, common_name)]);
    let version = [0x02, 0x01, 0x00]; // INTEGER 0
    let attrs = [0xA0, 0x00]; // [0] empty attributes
    let cri = der_seq(&[&version, &subject, spki.as_bytes(), &attrs]);

    let signer = SigningKey::<Sha256>::new(priv_key);
    let sig = signer.sign(&cri);
    // AlgorithmIdentifier: sha256WithRSAEncryption (1.2.840.113549.1.1.11) + NULL
    let sig_alg = [
        0x30, 0x0D, 0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0B, 0x05, 0x00,
    ];
    let sig_bits = der_bit_string(&sig.to_bytes());
    let csr_der = der_seq(&[&cri, &sig_alg, &sig_bits]);
    Ok((key_pem.as_bytes().to_vec(), pem_csr(&csr_der)))
}

/// Generates an ECDSA P-256 private key (PKCS#8 PEM) and a PKCS#10 CSR (PEM)
/// compatible with Huawei AppGallery Connect (HarmonyOS) signing certificates.
pub fn generate_harmony_key_and_csr(common_name: &str, org: &str) -> Result<(Vec<u8>, String), String> {
    use p256::ecdsa::signature::Signer as EcSigner;
    use p256::ecdsa::{Signature as EcSig, SigningKey as EcSigningKey};
    use p256::pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};

    let secret = p256::SecretKey::random(&mut rand::thread_rng());
    let spki = secret
        .public_key()
        .to_public_key_der()
        .map_err(|e| e.to_string())?;
    let key_pem = secret
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|e| e.to_string())?;

    let oid_cn = [0x06, 0x03, 0x55, 0x04, 0x03];
    let oid_o = [0x06, 0x03, 0x55, 0x04, 0x0A];
    let cn = if common_name.trim().is_empty() { "HarmonyOS Signing" } else { common_name.trim() };
    let mut rdns: Vec<(&[u8], &str)> = vec![(&oid_cn, cn)];
    if !org.trim().is_empty() {
        rdns.push((&oid_o, org.trim()));
    }
    let subject = der_name(&rdns);
    let version = [0x02, 0x01, 0x00];
    let attrs = [0xA0, 0x00];
    let cri = der_seq(&[&version, &subject, spki.as_bytes(), &attrs]);

    let signer = EcSigningKey::from(&secret);
    let sig: EcSig = signer.sign(&cri);
    let sig_der = sig.to_der();
    // AlgorithmIdentifier: ecdsa-with-SHA256 (1.2.840.10045.4.3.2)
    let sig_alg = [0x30, 0x0A, 0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];
    let sig_bits = der_bit_string(sig_der.as_bytes());
    let csr_der = der_seq(&[&cri, &sig_alg, &sig_bits]);
    Ok((key_pem.as_bytes().to_vec(), pem_csr(&csr_der)))
}

/// Packages a PKCS#8 PEM private key and a DER X.509 certificate into a
/// password-protected PKCS#12 in memory without child processes or temporary keys.
pub fn try_build_p12(
    key_pem: &[u8],
    cer_der: &[u8],
    password: &str,
    alias: &str,
) -> Result<Vec<u8>, String> {
    use rsa::pkcs8::{DecodePrivateKey, EncodePrivateKey};
    use p12_keystore::{KeyStore, KeyStoreEntry, PrivateKeyChain, Certificate, PrivateKey};
    if password.trim().chars().count()<12{return Err("Use at least 12 characters for PKCS#12".into());}
    let pem=std::str::from_utf8(key_pem).map_err(|_|"Invalid private key")?;
    let der=rsa::RsaPrivateKey::from_pkcs8_pem(pem).and_then(|k|k.to_pkcs8_der()).map_err(|_|"Invalid private key")?;
    let key=PrivateKey::from_der(der.as_bytes()).map_err(|_|"Invalid PKCS#8 key")?;
    let cert=Certificate::from_der(cer_der).map_err(|_|"Invalid signing certificate")?;
    let mut store=KeyStore::new();
    let chain=PrivateKeyChain::new(Sha256::digest(cer_der).to_vec(),key,[cert]);
    store.add_entry(alias,KeyStoreEntry::PrivateKeyChain(chain));
    store.writer(password).write().map_err(|_|"Could not create encrypted PKCS#12".into())
}

/// Public test key pairs are never signing identities for a submission.
pub(crate) fn public_test_certificate(fp:&str)->bool{
    [
        "FA:A2:93:10:19:B8:0F:A9:F8:D0:18:6C:77:87:BB:EB:C0:5B:1B:A8:2E:AB:76:B7:E9:CE:17:EF:D9:62:E6:FD",
        "E9:09:5D:CE:87:91:51:86:73:44:4E:BA:08:F0:58:AB:3D:46:46:CB:CA:31:55:E2:3D:50:6E:F3:07:F5:F0:C6",
    ].iter().any(|known| crate::package::same_fingerprint(known,fp))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;

    const JKS: &[u8] = include_bytes!("testdata/signing-test.jks");
    const P12: &[u8] = include_bytes!("testdata/signing-test.p12");
    // Throwaway keys made with keytool for these tests; password "testpass".
    const JKS_SHA256: &str = "FA:A2:93:10:19:B8:0F:A9:F8:D0:18:6C:77:87:BB:EB:C0:5B:1B:A8:2E:AB:76:B7:E9:CE:17:EF:D9:62:E6:FD";
    const P12_SHA256: &str = "E9:09:5D:CE:87:91:51:86:73:44:4E:BA:08:F0:58:AB:3D:46:46:CB:CA:31:55:E2:3D:50:6E:F3:07:F5:F0:C6";

    fn tmp(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("apprecch-signing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn jks_without_and_with_password() {
        let i = inspect_bytes("upload.jks", JKS, None).unwrap();
        assert_eq!(i.kind, Kind::Keystore);
        assert_eq!(i.certs[0].alias, "upload");
        assert_eq!(i.certs[0].sha256, JKS_SHA256);
        assert!(public_test_certificate(&i.certs[0].sha256));
        assert!(i.certs[0].subject.contains("AppRecch Test"));
        assert!(i.expires.is_some());
        assert!(inspect_bytes("upload.jks", JKS, Some("testpass")).is_ok());
        assert_eq!(
            inspect_bytes("upload.jks", JKS, Some("nope")).unwrap_err(),
            "wrong password"
        );
    }

    #[test]
    fn pkcs12_needs_password() {
        assert_eq!(
            inspect_bytes("dist.p12", P12, None).unwrap_err(),
            "needs_password"
        );
        assert!(inspect_bytes("dist.p12", P12, Some("nope")).is_err());
        let i = inspect_bytes("dist.p12", P12, Some("testpass")).unwrap();
        assert_eq!(i.kind, Kind::Pkcs12);
        assert_eq!(i.certs[0].sha256, P12_SHA256);
        let k = inspect_bytes("release.keystore", P12, Some("testpass")).unwrap();
        assert_eq!(k.kind, Kind::Keystore);
    }

    #[test]
    fn p8_json_and_profile() {
        let p8 = b"-----BEGIN PRIVATE KEY-----\nMIGT\n-----END PRIVATE KEY-----\n";
        let i = inspect_bytes("AuthKey_2X9R4HXF34.p8", p8, None).unwrap();
        assert_eq!(
            (i.kind, i.key_id.as_deref()),
            (Kind::AppleKey, Some("2X9R4HXF34"))
        );
        let j = br#"{"type":"service_account","project_id":"p","private_key_id":"abc","private_key":"-----BEGIN PRIVATE KEY-----x","client_email":"a@p.iam.gserviceaccount.com"}"#;
        let i = inspect_bytes("play.json", j, None).unwrap();
        assert_eq!(i.kind, Kind::PlayServiceAccount);
        assert_eq!(
            i.client_email.as_deref(),
            Some("a@p.iam.gserviceaccount.com")
        );
        let prof = br#"x<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>Name</key><string>Ledger AppStore</string>
<key>TeamIdentifier</key><array><string>ABCDE12345</string></array>
<key>Entitlements</key><dict><key>application-identifier</key><string>ABCDE12345.com.example.ledger</string></dict>
<key>ExpirationDate</key><date>2001-01-01T00:00:00Z</date></dict></plist>y"#;
        let i = inspect_bytes("Ledger.mobileprovision", prof, None).unwrap();
        assert_eq!(i.kind, Kind::Profile);
        assert_eq!(i.app_id.as_deref(), Some("ABCDE12345.com.example.ledger"));
        assert_eq!(i.profile_kind.as_deref(), Some("app_store"));
        assert!(i.days_left(crate::cache::now()).unwrap() < 0);
        assert!(inspect_bytes("notes.txt", b"hello", None).is_err());
    }

    #[test]
    fn import_list_remove_and_backup() {
        let d = tmp("vault");
        let v = MemoryVault::default();
        let it = add_bytes(
            &d,
            &v,
            "upload.jks",
            JKS,
            Some("testpass"),
            Some("Ledger upload key"),
        )
        .unwrap();
        assert_eq!(it.label, "Ledger upload key");
        assert!(add_bytes(&d, &v, "copy.jks", JKS, None, None).is_err());
        let file = stored_file(&d, &it);
        assert_eq!(std::fs::read(&file).unwrap(), JKS);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        // The index never holds the password.
        let idx = std::fs::read_to_string(d.join("signing.json")).unwrap();
        assert!(!idx.contains("testpass"));
        assert_eq!(list(&d).len(), 1);

        let (packed, w) = pack(&d, &v);
        assert!(w.is_empty());
        let d2 = tmp("vault2");
        let v2 = MemoryVault::default();
        let (done, w) = unpack(&d2, &v2, packed, &mut Vec::new());
        assert!(w.is_empty());
        assert_eq!(done, vec!["Ledger upload key"]);
        assert_eq!(
            v2.load(&secret_id(&it.id)).unwrap().unwrap()["password"],
            "testpass"
        );

        remove(&d, &v, &it.id).unwrap();
        assert!(list(&d).is_empty());
        assert!(!file.exists());
        assert!(v.load(&secret_id(&it.id)).unwrap().is_none());
    }

    #[test]
    fn iso_and_expiring() {
        assert_eq!(parse_iso("1970-01-02T00:00:00Z"), Some(86_400));
        let mut i = inspect_bytes("upload.jks", JKS, None).unwrap();
        i.expires = Some("2000-01-01T00:00:00Z".into());
        let e = expiring(&[i], crate::cache::now(), 30);
        assert_eq!(e.len(), 1);
        assert!(e[0].1 < 0);
    }
}
