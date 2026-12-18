//! One-click export and import of store credentials.
//!
//! The export is a single file encrypted with a passphrase the developer
//! chooses ([age](https://age-encryption.org) with scrypt, ASCII armored).
//! It is written only to the developer's own disk; AppRecch never uploads
//! or keeps a copy. Files a credential points at (Xiaomi's public key
//! certificate) are packed into the export so it works on a new computer.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;

use age::secrecy::SecretString;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::creds::{self, FieldKind, Values, Vault};

const FORMAT: &str = "apprecch-credentials";
pub const MIN_PASSPHRASE: usize = 8;

#[derive(Serialize, Deserialize)]
struct Payload {
    format: String,
    version: u32,
    app_version: String,
    sets: BTreeMap<String, Values>,
    /// `<set>.<field>` → base64 file contents, for File fields.
    #[serde(default)]
    files: BTreeMap<String, String>,
    /// Signing vault items: index entry, file and password.
    #[serde(default)]
    signing: Vec<crate::signing::Packed>,
    /// Extra store accounts (their sets are saved as `<set>#<id>`).
    #[serde(default)]
    accounts: Vec<crate::clients::Account>,
}

/// What an export or import touched. Ids only, never values.
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub sets: Vec<String>,
    /// Signing vault items (their labels).
    #[serde(default)]
    pub signing: Vec<String>,
    /// Files that could not be packed (export) or written (import).
    pub warnings: Vec<String>,
}

fn check_passphrase(p: &str) -> Result<(), String> {
    if p.chars().count() < MIN_PASSPHRASE {
        Err(format!(
            "passphrase must be at least {MIN_PASSPHRASE} characters"
        ))
    } else {
        Ok(())
    }
}

/// Encrypt every saved credential set. Returns the armored file contents.
pub fn export(vault: &dyn Vault, passphrase: &str) -> Result<(Vec<u8>, Summary), String> {
    export_all(vault, passphrase, None)
}

/// Like `export`, plus the signing vault in `signing_dir`.
pub fn export_all(
    vault: &dyn Vault,
    passphrase: &str,
    signing_dir: Option<&Path>,
) -> Result<(Vec<u8>, Summary), String> {
    check_passphrase(passphrase)?;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut payload = Payload {
        format: FORMAT.into(),
        version: 1,
        app_version: crate::VERSION.into(),
        sets: BTreeMap::new(),
        files: BTreeMap::new(),
        signing: vec![],
        accounts: vec![],
    };
    let mut warnings = vec![];
    // The signing vault sits in the client's folder, next to its extra
    // store accounts.
    if let Some(dir) = signing_dir.and_then(Path::parent) {
        payload.accounts = crate::clients::accounts(dir);
    }
    if let Some(d) = signing_dir {
        let (packed, w) = crate::signing::pack(d, vault);
        payload.signing = packed;
        warnings.extend(w);
    }
    let keys: Vec<(String, creds::CredentialSet)> = creds::sets()
        .into_iter()
        .map(|s| (s.id.to_string(), s.clone()))
        .chain(payload.accounts.iter().filter_map(|a| Some((a.key(), creds::set(&a.set)?))))
        .collect();
    for (key, set) in keys {
        let Some(values) = vault.load(&key)? else {
            continue;
        };
        for f in set
            .fields
            .iter()
            .filter(|f| matches!(f.kind, FieldKind::File))
        {
            if let Some(path) = values.get(f.key) {
                if creds::is_inline_file_content(path) {
                    continue;
                }
                match std::fs::read(path) {
                    Ok(bytes) => {
                        payload
                            .files
                            .insert(format!("{key}.{}", f.key), b64.encode(bytes));
                    }
                    Err(e) => warnings.push(format!("{key}.{}: {e}", f.key)),
                }
            }
        }
        payload.sets.insert(key, values);
    }
    if payload.sets.is_empty() && payload.signing.is_empty() {
        return Err("no credentials saved yet".into());
    }
    let summary = Summary {
        sets: payload.sets.keys().cloned().collect(),
        signing: payload
            .signing
            .iter()
            .map(|p| p.item.label.clone())
            .collect(),
        warnings,
    };
    let plain = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;

    let enc = age::Encryptor::with_user_passphrase(SecretString::from(passphrase.to_owned()));
    let mut out = vec![];
    let armor = age::armor::ArmoredWriter::wrap_output(&mut out, age::armor::Format::AsciiArmor)
        .map_err(|e| e.to_string())?;
    let mut w = enc.wrap_output(armor).map_err(|e| e.to_string())?;
    w.write_all(&plain).map_err(|e| e.to_string())?;
    w.finish()
        .and_then(|armor| armor.finish())
        .map_err(|e| e.to_string())?;
    Ok((out, summary))
}

/// Decrypt an export and save its sets, replacing sets with the same id.
/// Packed files are written under `files_dir` and their fields pointed there.
pub fn import(
    vault: &dyn Vault,
    data: &[u8],
    passphrase: &str,
    files_dir: &Path,
) -> Result<Summary, String> {
    import_all(vault, data, passphrase, files_dir, None)
}

/// Like `import`, and restores signing vault items into `signing_dir`.
pub fn import_all(
    vault: &dyn Vault,
    data: &[u8],
    passphrase: &str,
    files_dir: &Path,
    signing_dir: Option<&Path>,
) -> Result<Summary, String> {
    let reader = age::armor::ArmoredReader::new(data);
    let dec = age::Decryptor::new(reader)
        .map_err(|_| "not an AppRecch credentials export".to_string())?;
    let id = age::scrypt::Identity::new(SecretString::from(passphrase.to_owned()));
    let mut r = dec
        .decrypt(std::iter::once(&id as &dyn age::Identity))
        .map_err(|_| "wrong passphrase or damaged file".to_string())?;
    let mut plain = vec![];
    r.read_to_end(&mut plain).map_err(|e| e.to_string())?;
    let mut payload: Payload = serde_json::from_slice(&plain)
        .map_err(|_| "not an AppRecch credentials export".to_string())?;
    if payload.format != FORMAT {
        return Err("not an AppRecch credentials export".into());
    }

    let b64 = base64::engine::general_purpose::STANDARD;
    let mut summary = Summary {
        sets: vec![],
        signing: vec![],
        warnings: vec![],
    };
    if let Some(d) = signing_dir {
        let (done, w) = crate::signing::unpack(d, vault, std::mem::take(&mut payload.signing));
        summary.signing = done;
        summary.warnings.extend(w);
    }
    // Extra accounts: reuse the id when it's free here, else add a new one.
    let mut remap: BTreeMap<String, String> = BTreeMap::new();
    if let Some(dir) = signing_dir.and_then(Path::parent) {
        let have = crate::clients::accounts(dir);
        for a in &payload.accounts {
            if let Some(h) = have.iter().find(|h| h.set == a.set && h.label == a.label) {
                remap.insert(a.key(), h.key());
            } else if let Ok(n) = crate::clients::add_account(dir, &a.set, &a.label) {
                remap.insert(a.key(), n.key());
            }
        }
    }
    for (key, mut values) in payload.sets {
        let set_id = key.split('#').next().unwrap_or(&key).to_string();
        let target = if key.contains('#') {
            match remap.get(&key) {
                Some(t) => t.clone(),
                None => {
                    summary.warnings.push(format!("{key}: account list missing, skipped"));
                    continue;
                }
            }
        } else {
            key.clone()
        };
        let Some(set) = creds::set(&set_id) else {
            summary
                .warnings
                .push(format!("{set_id}: unknown set, skipped"));
            continue;
        };
        for f in set
            .fields
            .iter()
            .filter(|f| matches!(f.kind, FieldKind::File))
        {
            let fkey = format!("{key}.{}", f.key);
            let Some(content) = payload.files.get(&fkey) else {
                continue;
            };
            let written = b64
                .decode(content)
                .map_err(|e| e.to_string())
                .and_then(|bytes| {
                    std::fs::create_dir_all(files_dir).map_err(|e| e.to_string())?;
                    let ext = values
                        .get(f.key)
                        .and_then(|p| Path::new(p).extension())
                        .and_then(|e| e.to_str())
                        .unwrap_or("bin")
                        .to_string();
                    let path = files_dir.join(format!("{}-{}.{ext}", target.replace('#', "-"), f.key));
                    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
                    Ok(path)
                });
            match written {
                Ok(path) => {
                    values.insert(f.key.to_string(), path.display().to_string());
                }
                Err(e) => summary.warnings.push(format!("{fkey}: {e}")),
            }
        }
        let values = match creds::validate(&set_id, &values) {
            Ok(v) => v,
            Err(missing) => {
                summary
                    .warnings
                    .push(format!("{key}: missing {}, skipped", missing.join(", ")));
                continue;
            }
        };
        vault.save(&target, &values)?;
        summary.sets.push(target);
    }
    Ok(summary)
}

/// Where imported files (e.g. certificates) are written.
pub fn default_files_dir() -> std::path::PathBuf {
    dirs::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("AppRecch")
        .join("credential-files")
}

/// Default export file name, e.g. `AppRecch-credentials-20261214.age`.
pub fn default_file_name() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(days);
    format!("AppRecch-credentials-{y:04}{m:02}{d:02}.age")
}

/// Days since 1970-01-01 to a calendar date (Howard Hinnant's algorithm).
pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;

    #[test]
    fn date() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_436), (2025, 12, 14));
    }

    #[test]
    fn round_trip_with_cert_file() {
        let tmp = std::env::temp_dir().join(format!("apprecch-test-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let cert = tmp.join("mi.cer");
        std::fs::write(&cert, b"CERT").unwrap();

        let a = MemoryVault::default();
        let mut oppo = Values::new();
        oppo.insert("client_id".into(), "cid".into());
        oppo.insert("client_secret".into(), "very-secret-1".into());
        a.save("oppo", &oppo).unwrap();
        let mut mi = Values::new();
        mi.insert("email".into(), "dev@example.com".into());
        mi.insert("private_key".into(), "mi-private".into());
        mi.insert("cert_file".into(), cert.display().to_string());
        a.save("xiaomi", &mi).unwrap();

        let (file, s) = export(&a, "correct horse").unwrap();
        assert_eq!(s.sets, vec!["oppo", "xiaomi"]);
        let text = String::from_utf8(file.clone()).unwrap();
        assert!(text.starts_with("-----BEGIN AGE ENCRYPTED FILE-----"));
        assert!(!text.contains("very-secret-1"));

        assert!(import(&MemoryVault::default(), &file, "wrong pass", &tmp).is_err());

        let b = MemoryVault::default();
        let out = tmp.join("imported");
        let s = import(&b, &file, "correct horse", &out).unwrap();
        assert_eq!(s.sets, vec!["oppo", "xiaomi"]);
        assert_eq!(b.load("oppo").unwrap().unwrap(), oppo);
        let mi2 = b.load("xiaomi").unwrap().unwrap();
        assert_eq!(std::fs::read(&mi2["cert_file"]).unwrap(), b"CERT");
        std::fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn short_passphrase_and_empty_vault() {
        assert!(export(&MemoryVault::default(), "short").is_err());
        assert!(export(&MemoryVault::default(), "long enough pass").is_err());
    }

    #[test]
    fn signing_vault_travels_with_the_backup() {
        let base = std::env::temp_dir().join(format!("apprecch-bk-sign-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let a = MemoryVault::default();
        let jks = include_bytes!("testdata/signing-test.jks");
        crate::signing::add_bytes(
            &base.join("a"),
            &a,
            "upload.jks",
            jks,
            Some("testpass"),
            None,
        )
        .unwrap();
        let (file, s) = export_all(&a, "correct horse", Some(&base.join("a"))).unwrap();
        assert_eq!(s.signing, vec!["upload"]);
        let text = String::from_utf8(file.clone()).unwrap();
        assert!(!text.contains("testpass"));
        let b = MemoryVault::default();
        let s = import_all(
            &b,
            &file,
            "correct horse",
            &base.join("files"),
            Some(&base.join("b")),
        )
        .unwrap();
        assert_eq!(s.signing, vec!["upload"]);
        assert_eq!(crate::signing::list(&base.join("b")).len(), 1);
    }

    #[test]
    fn extra_accounts_travel_with_the_backup() {
        let base = std::env::temp_dir().join(format!("apprecch-bk-acc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (from, to) = (base.join("c1"), base.join("c2"));
        let a = MemoryVault::default();
        let acc = crate::clients::add_account(&from, "oppo", "海外主体").unwrap();
        let mut v = Values::new();
        v.insert("client_id".into(), "second".into());
        v.insert("client_secret".into(), "s2".into());
        a.save(&acc.key(), &v).unwrap();
        let (file, s) = export_all(&a, "correct horse", Some(&from.join("signing"))).unwrap();
        assert_eq!(s.sets, vec!["oppo#a2"]);
        // The other side already has an "a2" with another label.
        crate::clients::add_account(&to, "oppo", "别的").unwrap();
        let b = MemoryVault::default();
        let s = import_all(&b, &file, "correct horse", &base.join("f"), Some(&to.join("signing"))).unwrap();
        assert_eq!(s.sets, vec!["oppo#a3"]);
        assert_eq!(b.load("oppo#a3").unwrap().unwrap()["client_id"], "second");
        assert_eq!(crate::clients::accounts(&to)[1].label, "海外主体");
        std::fs::remove_dir_all(&base).ok();
    }
}
