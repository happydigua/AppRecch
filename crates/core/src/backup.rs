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
    #[serde(default)]
    workspace: BTreeMap<String, String>,
    #[serde(default)]
    auxiliary: BTreeMap<String, Values>,
}

/// What an export or import touched. Ids only, never values.
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub sets: Vec<String>,
    pub workspace_files: usize,
    pub auxiliary_entries: usize,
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
        workspace: BTreeMap::new(),
        auxiliary: BTreeMap::new(),
    };
    let mut warnings = vec![];
    // The signing vault sits in the client's folder, next to its extra
    // store accounts.
    if let Some(dir) = signing_dir.and_then(Path::parent) {
        payload.accounts = crate::clients::accounts(dir);
        pack_workspace(dir, vault, &mut payload)?;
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
        let Some(values) = vault.stored(&key)? else {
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
                match crate::protection::read(Path::new(path)) {
                    Ok(bytes) => {
                        payload
                            .files
                            .insert(format!("{key}.{}", f.key), b64.encode(bytes));
                    }
                    Err(_) => return Err(format!("Cannot back up referenced credential file {key}.{}", f.key)),
                }
            }
        }
        payload.sets.insert(key, values);
    }
    if payload.sets.is_empty() && payload.signing.is_empty() && payload.workspace.is_empty() && payload.auxiliary.is_empty()
    {
        return Err("no credentials saved yet".into());
    }
    let summary = Summary {
        sets: payload.sets.keys().cloned().collect(),
        workspace_files: payload.workspace.len(),
        auxiliary_entries: payload.auxiliary.len(),
        signing: payload.signing.iter().map(|p| p.item.label.clone()).collect(),
        warnings,
    };
    let plain = serde_json::to_vec(&payload).map_err(|e| e.to_string())?;

    if plain.len() > 512 * 1024 * 1024 {
        return Err("Backup exceeds the 512 MiB limit".into());
    }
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

/// Keep the index locks until commit or rollback. Account numbers stay reserved
/// even on failure so a future import cannot reuse an abandoned binding.
#[derive(Default)]
struct RestoreFiles {
    created: Vec<std::path::PathBuf>,
    indexes: Vec<(std::path::PathBuf, Option<Vec<u8>>)>,
    locks: Vec<std::fs::File>,
}
impl RestoreFiles {
    fn watch<T: serde::de::DeserializeOwned>(&mut self, dir: &Path, lock: &str, name: &str) -> Result<(), String> {
        self.locks.push(crate::private::lock(&dir.join(lock), true)?);
        let path = dir.join(name);
        if path.is_symlink() {
            return Err("Cannot restore through a symbolic link".into());
        }
        let original = match std::fs::read(&path) {
            Ok(v) => {
                serde_json::from_slice::<Vec<T>>(&v).map_err(|_| "Invalid client index")?;
                Some(v)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        self.indexes.push((path, original));
        Ok(())
    }
    fn commit(mut self) {
        self.created.clear();
        self.indexes.clear();
    }
}
impl Drop for RestoreFiles {
    fn drop(&mut self) {
        for file in self.created.iter().rev() {
            let _ = std::fs::remove_file(file);
        }
        for (path, old) in self.indexes.iter().rev() {
            if let Some(bytes) = old {
                let _ = crate::private::write(path, bytes);
            } else {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

/// Like `import`, and restores signing vault items into `signing_dir`.
pub fn import_all(
    vault: &dyn Vault,
    data: &[u8],
    passphrase: &str,
    files_dir: &Path,
    signing_dir: Option<&Path>,
) -> Result<Summary, String> {
    let mut payload = decode(data, passphrase)?;
    let restore_dir = signing_dir.and_then(Path::parent);
    let _lock = crate::private::lock(&files_dir.join(".restore.lock"), false)?;
    let mut pending = BTreeMap::new();
    let mut changes = RestoreFiles::default();
    if let Some(dir) = restore_dir {
        check_paths(dir, &payload)?;
    }
    let files = validated_workspace(&payload)?;
    if !files.is_empty() || !payload.auxiliary.is_empty() {
        let dir = restore_dir.ok_or("Choose a client to restore this backup")?;
        if files.iter().any(|(rel, _)| dir.join(rel).exists())
            || payload
                .auxiliary
                .keys()
                .any(|k| vault.stored(k).map_or(true, |v| v.is_some()))
        {
            return Err("Workspace conflict. Restore into an empty client to keep both copies.".into());
        }
    }
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut summary = Summary {
        sets: vec![],
        workspace_files: payload.workspace.len(),
        auxiliary_entries: payload.auxiliary.len(),
        signing: vec![],
        warnings: vec![],
    };
    if let Some(d) = signing_dir.filter(|_| !payload.signing.is_empty()) {
        changes.watch::<crate::signing::Item>(d, ".signing.lock", "signing.json")?;
        let signing_keys = creds::MemoryVault::default();
        let (done, w) = crate::signing::unpack(d, &signing_keys, std::mem::take(&mut payload.signing), &mut changes.created);
        pending.extend(signing_keys.0.into_inner().map_err(|_| "Cannot stage signing credentials")?);
        summary.signing = done;
        if !w.is_empty() {
            return Err("Unable to restore all signing items. Check the signature vault.".into());
        }
    }
    // Extra accounts: reuse the id when it's free here, else add a new one.
    let mut remap: BTreeMap<String, String> = BTreeMap::new();
    if let Some(dir) = restore_dir.filter(|_| !payload.accounts.is_empty()) {
        changes.watch::<crate::clients::Account>(dir, ".account-create.lock", "accounts.json")?;
        let have = crate::clients::accounts(dir);
        for a in &payload.accounts {
            let mut prior = have
                .iter()
                .filter(|h| h.set == a.set && !a.label.is_empty() && h.label == a.label);
            let target = match prior.next() {
                Some(h) if prior.next().is_none() => h.key(),
                Some(_) => return Err("Ambiguous account label in target client".into()),
                None => crate::clients::add_account_locked(dir, &a.set, &a.label)?.key(),
            };
            if remap.values().any(|t| t == &target) || remap.insert(a.key(), target).is_some() {
                return Err("Duplicate account binding in backup".into());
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
        let checkpoint = changes.created.len();
        for f in set.fields.iter().filter(|f| matches!(f.kind, FieldKind::File)) {
            let fkey = format!("{key}.{}", f.key);
            let Some(content) = payload.files.get(&fkey) else {
                continue;
            };
            let written = b64.decode(content).map_err(|e| e.to_string()).and_then(|bytes| {
                let dir = files_dir.join(target.replace('#', "-"));
                crate::private::protect(&dir)?;
                let ext = values
                    .get(f.key)
                    .and_then(|p| Path::new(p).extension())
                    .and_then(|e| e.to_str())
                    .unwrap_or("bin")
                    .to_string();
                let ext = if ext.len() <= 12 && ext.bytes().all(|c| c.is_ascii_alphanumeric()) {
                    ext.as_str()
                } else {
                    "bin"
                };
                let path = dir.join(format!("{}-{}.{ext}", f.key, crate::private::id()));
                crate::protection::export(&path, &bytes)?;
                Ok(path)
            });
            match written {
                Ok(path) => {
                    changes.created.push(path.clone());
                    values.insert(f.key.to_string(), path.display().to_string());
                }
                Err(e) => return Err(format!("{fkey}: {e}")),
            }
        }
        let values = match creds::validate(&set_id, &values) {
            Ok(v) => v,
            Err(missing) => {
                for file in changes.created.drain(checkpoint..) {
                    let _ = std::fs::remove_file(file);
                }
                summary
                    .warnings
                    .push(format!("{key}: missing {}, skipped", missing.join(", ")));
                continue;
            }
        };
        pending.insert(target.clone(), values);
        summary.sets.push(target);
    }
    if let Some(dir) = restore_dir {
        // A key may be portable. Authorization to upload from this device
        // via MCP must always be granted in the destination desktop UI.
        for (k,mut values) in payload.auxiliary {
            if k.starts_with("mp:") {values.remove("mcp_upload");}
            pending.insert(k,values);
        }
        let mut files = files;
        // Publish the app index last, after its referenced workspace files.
        files.sort_by_key(|(rel, _)| rel == "apps.json");
        for (rel, mut bytes) in files {
            if rel == "apps.json" {
                let mut lib: crate::apps::Library = serde_json::from_slice(&bytes).map_err(|_| "Invalid app library")?;
                for app in &mut lib.apps {
                    for (set, account) in &mut app.accounts {
                        if let Some(target) = remap.get(&format!("{set}#{account}")) {
                            if let Some((_, new_id)) = target.split_once('#') {
                                *account = new_id.to_string();
                            }
                        }
                    }
                }
                bytes = serde_json::to_vec_pretty(&lib).map_err(|e| e.to_string())?;
            }
            let path = dir.join(rel);
            crate::private::export(&path, &bytes)?;
            changes.created.push(path);
        }
    }
    vault.save_many(&pending)?;
    changes.commit();
    Ok(summary)
}

fn decode(data: &[u8], passphrase: &str) -> Result<Payload, String> {
    let reader = age::armor::ArmoredReader::new(data);
    let dec = age::Decryptor::new(reader).map_err(|_| "not an AppRecch credentials export".to_string())?;
    let id = age::scrypt::Identity::new(SecretString::from(passphrase.to_owned()));
    let r = dec
        .decrypt(std::iter::once(&id as &dyn age::Identity))
        .map_err(|_| "wrong passphrase or damaged file".to_string())?;
    let mut plain = vec![];
    const MAX_BYTES: u64 = 512 * 1024 * 1024;
    r.take(MAX_BYTES + 1).read_to_end(&mut plain).map_err(|e| e.to_string())?;
    if plain.len() as u64 > MAX_BYTES {
        return Err("Backup exceeds the 512 MiB limit".into());
    }
    let payload: Payload = serde_json::from_slice(&plain).map_err(|_| "not an AppRecch credentials export".to_string())?;
    if payload.format != FORMAT {
        return Err("not an AppRecch credentials export".into());
    }

    if !matches!(payload.version, 1 | 2) {
        return Err("Unsupported backup version".into());
    }
    Ok(payload)
}

// Mini program management was removed. Its saved file and "mp:" keys still travel
// with backups, so existing data is kept and older archives stay restorable.
const PORTABLE: &[&str] = &["apps.json", "miniprograms.json", "releases.json"];
const AUX: &[&str] = &["review.", "push.", "mp:"];

fn pack_workspace(dir: &Path, vault: &dyn Vault, p: &mut Payload) -> Result<(), String> {
    let b64 = base64::engine::general_purpose::STANDARD;
    for name in PORTABLE {
        let path = dir.join(name);
        if path.is_file() && !path.is_symlink() {
            if *name == "apps.json" {
                crate::apps::load(&path)?;
            }
            p.workspace
                .insert(name.to_string(), b64.encode(std::fs::read(path).map_err(|e| e.to_string())?));
        }
    }
    let mut pending = vec![dir.join("metadata")];
    while let Some(path) = pending.pop() {
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
                pending.push(entry.map_err(|e| e.to_string())?.path());
            }
        } else if path.is_file() {
            let rel = path
                .strip_prefix(dir)
                .map_err(|_| "Invalid media folder")?
                .to_str()
                .ok_or("Invalid filename")?
                .replace('\\', "/");
            if !portable_path(&rel) {
                return Err("Unsupported media filename".into());
            }
            p.workspace
                .insert(rel, b64.encode(std::fs::read(path).map_err(|e| e.to_string())?));
        }
    }
    for prefix in AUX {
        for k in vault.entries(prefix)? {
            if let Some(mut values) = vault.stored(&k)? {
                if k.starts_with("mp:") {values.remove("mcp_upload");}
                if k.starts_with("mp:") || k.starts_with("push.") {
                    for (name, v) in values.iter_mut() {
                        if [
                            "private_key",
                            "key_file",
                            "service_account",
                            "service_account_json",
                            "p8_file",
                            "p8_key",
                        ]
                        .contains(&name.as_str())
                            && !creds::is_inline_file_content(v)
                            && Path::new(v).is_file()
                        {
                            *v = String::from_utf8(crate::protection::read(Path::new(&*v))?).map_err(|_| "Unable to include a referenced key file")?;
                        }
                    }
                }
                p.auxiliary.insert(k, values);
            }
        }
    }
    if !p.workspace.is_empty() || !p.auxiliary.is_empty() {
        p.version = 2;
    }
    Ok(())
}

fn portable_path(rel: &str) -> bool {
    PORTABLE.contains(&rel)
        || (rel.starts_with("metadata/")
            && rel.split('/').all(|part| {
                !part.is_empty()
                    && !matches!(part, "." | "..")
                    && !part.contains([':', '\\', '\0'])
                    && !part.ends_with([' ', '.'])
            }))
}

fn check_paths(dir: &Path, p: &Payload) -> Result<(), String> {
    for name in p
        .workspace
        .keys()
        .map(String::as_str)
        .chain(["credential-files", "signing/files"])
    {
        let mut path = dir.to_owned();
        for part in name.split('/') {
            path.push(part);
            if path.is_symlink() {
                return Err("Cannot restore through a symbolic link".into());
            }
        }
    }
    Ok(())
}

fn validated_workspace(p: &Payload) -> Result<Vec<(String, Vec<u8>)>, String> {
    for a in &p.accounts {
        if creds::set(&a.set).is_none()
            || a.id.is_empty()
            || !a.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err("Invalid account id".into());
        }
    }
    for (key, v) in &p.sets {
        if let Some(set) = creds::set(key.split('#').next().unwrap_or(key)) {
            for field in set.fields.iter().filter(|f| matches!(f.kind, FieldKind::File)) {
                let Some(raw) = v.get(field.key) else { continue };
                if !raw.is_empty() && !creds::is_inline_file_content(raw) {
                    let packed = p
                        .files
                        .get(&format!("{key}.{}", field.key))
                        .ok_or("Missing referenced credential file")?;
                    base64::engine::general_purpose::STANDARD
                        .decode(packed)
                        .map_err(|_| "Damaged credential file")?;
                }
            }
        }
    }
    if p.auxiliary.keys().any(|k| !AUX.iter().any(|prefix| k.starts_with(prefix))) {
        return Err("Invalid auxiliary key".into());
    }
    p.workspace
        .iter()
        .map(|(rel, data)| {
            if !portable_path(rel) {
                return Err("Invalid backup path".into());
            }
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| "Invalid backup data")?;
            if rel == "apps.json" {
                let lib: crate::apps::Library = serde_json::from_slice(&bytes).map_err(|_| "Invalid app library")?;
                if lib
                    .apps
                    .iter()
                    .any(|a| a.id.is_empty() || !a.id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
                {
                    return Err("Invalid app id".into());
                }
            }
            Ok((rel.clone(), bytes))
        })
        .collect()
}

#[derive(Serialize)]
pub struct Preview {
    pub accounts: usize,
    pub signing: usize,
    pub files: usize,
    pub extra: usize,
    pub conflicts: usize,
    /// Import would refuse: it never overwrites workspace files or auxiliary entries.
    pub blocked: bool,
}

pub fn preview(v: &dyn Vault, data: &[u8], pass: &str, dir: &Path) -> Result<Preview, String> {
    let p = decode(data, pass)?;
    let files = validated_workspace(&p)?;
    check_paths(dir, &p)?;
    let have = crate::signing::list(&dir.join("signing"));
    let signing_conflicts = p
        .signing
        .iter()
        .filter(|item| have.iter().any(|s| s.file_sha256 == item.item.file_sha256))
        .count();
    let file_conflicts = files.iter().filter(|(rel, _)| dir.join(rel).exists()).count();
    let mut blocked = file_conflicts > 0;
    for k in p.auxiliary.keys() {
        blocked |= v.stored(k)?.is_some();
    }
    let mut conflicts = signing_conflicts + file_conflicts;
    for k in p.sets.keys().chain(p.auxiliary.keys()) {
        if v.stored(k)?.is_some() {
            conflicts += 1;
        }
    }
    Ok(Preview {
        accounts: p.sets.len(),
        signing: p.signing.len(),
        files: files.len() + p.files.len(),
        extra: p.auxiliary.len(),
        conflicts,
        blocked,
    })
}

/// Where imported files (e.g. certificates) are written.
pub fn default_files_dir() -> std::path::PathBuf {
    crate::clients::active_dir().join("credential-files")
}

/// Default export file name, e.g. `AppRecch-credentials-20261214.age`.
pub fn default_file_name() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0);
    let (y, m, d) = civil_from_days(days);
    format!(
        "AppRecch-credentials-{y:04}{m:02}{d:02}-{}-{}.age",
        crate::clients::active(),
        crate::private::id()
    )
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
    fn saved_mini_program_keys_survive_backup_without_upload_access() {
        let tmp = tempfile::tempdir().unwrap();
        let from = MemoryVault::default();
        let values = Values::from([("private_key".into(),"mock-only".into()),("mcp_upload".into(),"1".into())]);
        from.save("mp:demo", &values).unwrap();
        let pass = "demo backup";
        let (file, _) = export_all(&from, pass, Some(&tmp.path().join("signing"))).unwrap();
        let decoded = decode(&file, pass).unwrap();
        assert!(!decoded.auxiliary["mp:demo"].contains_key("mcp_upload"));
        let to = MemoryVault::default();
        import_all(&to, &file, pass, &tmp.path().join("files"), Some(&tmp.path().join("restored/signing"))).unwrap();
        let restored = to.load("mp:demo").unwrap().unwrap();
        assert!(restored.contains_key("private_key") && !restored.contains_key("mcp_upload"));
    }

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
