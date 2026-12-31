//! Local-only encryption. An age passphrase identity protects a random age key.
//! The key is process-local. A partial migration resumes on the next unlock.
use crate::{creds::Values, private};
use age::{
    secrecy::{ExposeSecret, SecretString},
    x25519::Identity,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

const LOCKED: &str = "vault_locked";
const DAMAGED: &str = "vault_damaged";
const KEY: &str = "vault-key.age";
const FORMAT: &[u8] = b"age-encryption.org/v1\n";
const TTL: Duration = Duration::from_secs(30 * 60);
#[derive(Default)]
struct State {
    key: Option<(Vec<u8>, Identity)>,
    temporary: BTreeMap<String, (Instant, Values)>,
    expired: BTreeSet<String>,
    epoch: u64,
}
static STATES: LazyLock<Mutex<BTreeMap<PathBuf, State>>> = LazyLock::new(Default::default);

fn state<T>(root: &Path, f: impl FnOnce(&mut State) -> Result<T, String>) -> Result<T, String> {
    let mut all = STATES.lock().map_err(|_| LOCKED)?;
    let s = all.entry(root.to_owned()).or_default();
    s.temporary.retain(|k, (start, _)| {
        if start.elapsed() < TTL {
            return true;
        }
        s.expired.insert(k.clone());
        false
    });
    f(s)
}

fn wrapped(root: &Path) -> Result<Option<Vec<u8>>, String> {
    let path = root.join(KEY);
    if path.is_symlink() {
        return Err(DAMAGED.into());
    }
    match fs::read(path) {
        Ok(b) if b.starts_with(FORMAT) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => Err(DAMAGED.into()),
    }
}
fn with_key<T>(
    root: &Path,
    f: impl FnOnce(Option<&Identity>) -> Result<T, String>,
) -> Result<T, String> {
    state(root, |s| match (&s.key, wrapped(root)?) {
        (Some((known, id)), Some(b)) if *known == b => f(Some(id)),
        (None, None) => f(None),
        _ => Err(LOCKED.into()),
    })
}
pub fn locked() -> bool {
    with_key(&crate::clients::root(), |_| Ok(())).is_err()
}
pub fn encrypted() -> bool {
    !matches!(wrapped(&crate::clients::root()), Ok(None))
}
pub fn lock() {
    clear(&crate::clients::root(), true);
}
pub fn clear_session() {
    clear(&crate::clients::root(), false);
}
fn clear(root: &Path, lock: bool) {
    let _ = state(root, |s| {
        s.epoch = s.epoch.wrapping_add(1);
        s.temporary.clear();
        s.expired.clear();
        if lock {
            s.key = None;
        }
        Ok(())
    });
}
pub fn epoch() -> Result<u64, String> {
    state(&crate::clients::root(), |s| Ok(s.epoch))
}
pub fn session_keys() -> Vec<String> {
    let prefix = crate::clients::namespaced(&crate::clients::active(), "");
    state(&crate::clients::root(), |s| {
        Ok(s.temporary
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
            .collect())
    })
    .unwrap_or_default()
}
pub fn remember(epoch: u64, id: &str, v: &Values) -> Result<(), String> {
    let client = crate::clients::active();
    if client == "_unavailable" || crate::creds::set(id.split('#').next().unwrap_or("")).is_none() {
        return Err("Invalid account".into());
    }
    let key = crate::clients::namespaced(&client, id);
    temporary(&crate::clients::root(), epoch, key, v)
}
fn temporary(root: &Path, epoch: u64, key: String, v: &Values) -> Result<(), String> {
    state(root, |s| {
        if s.epoch != epoch {
            return Err("session_changed".into());
        }
        s.expired.remove(&key);
        s.temporary.insert(key, (Instant::now(), v.clone()));
        Ok(())
    })
}
pub(crate) fn lookup(key: &str) -> Result<Option<Values>, String> {
    state(&crate::clients::root(), |s| {
        // Never fall back to a different saved account when a temporary override expires.
        if s.expired.contains(key) {
            return Err("session_changed".into());
        }
        Ok(s.temporary.get(key).map(|(_, v)| v.clone()))
    })
}
pub(crate) fn forget(key: &str) -> Result<bool, String> {
    state(&crate::clients::root(), |s| {
        Ok(s.expired.remove(key) || s.temporary.remove(key).is_some())
    })
}

fn encode(id: &Identity, plain: &[u8]) -> Result<Vec<u8>, String> {
    let out = age::encrypt(&id.to_public(), plain).map_err(|_| DAMAGED)?;
    if age::decrypt(id, &out).map_err(|_| DAMAGED)? != plain {
        return Err(DAMAGED.into());
    }
    Ok(out)
}
pub(crate) fn encode_json(root: &Path, plain: &[u8]) -> Result<Vec<u8>, String> {
    with_key(root, |id| match id {
        Some(id) => encode(id, plain),
        None => Ok(plain.to_owned()),
    })
}
pub(crate) fn decode_json(root: &Path, bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    with_key(root, |id| match id {
        Some(id) => age::decrypt(id, &bytes).map_err(|_| DAMAGED.into()),
        None if bytes.starts_with(FORMAT) => Err(DAMAGED.into()),
        None => Ok(bytes),
    })
}
fn managed_root(path: &Path) -> Option<&Path> {
    let base = path.ancestors().find(|p| {
        matches!(
            p.file_name().and_then(|n| n.to_str()),
            Some("credential-files" | "signing")
        )
    })?;
    let clients = base.parent()?.parent()?;
    if clients.file_name()? != "clients" {
        return None;
    }
    clients.parent()
}
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    match managed_root(path) {
        Some(root) => decode_json(root, bytes),
        None => Ok(bytes),
    }
}
pub(crate) fn export(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(root) = managed_root(path) {
        let _lock = private::lock(&root.join("secrets.lock"), true)?;
        return private::export(path, &encode_json(root, bytes)?);
    }
    private::export(path, bytes)
}
fn children(dir: &Path) -> Result<Vec<PathBuf>, String> {
    if dir.is_symlink() {
        return Err(DAMAGED.into());
    }
    if !dir.try_exists().map_err(|_| DAMAGED)? {
        return Ok(vec![]);
    }
    let mut paths = vec![];
    for e in fs::read_dir(dir).map_err(|_| DAMAGED)? {
        let p = e.map_err(|_| DAMAGED)?.path();
        if p.is_symlink() {
            return Err(DAMAGED.into());
        }
        paths.push(p);
    }
    Ok(paths)
}
fn inventory(root: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = vec![];
    let secrets = root.join("secrets.json");
    if secrets.is_symlink() {
        return Err(DAMAGED.into());
    }
    if secrets.try_exists().map_err(|_| DAMAGED)? {
        files.push(secrets)
    }
    for client in children(&root.join("clients"))?
        .into_iter()
        .filter(|p| p.is_dir())
    {
        let signing = client.join("signing");
        if signing.is_symlink() {
            return Err(DAMAGED.into());
        }
        files.extend(children(&signing.join("files"))?);
        files.extend(
            children(&signing.join("harmony_csr"))?
                .into_iter()
                .filter(|p| p.to_string_lossy().ends_with(".key.pem")),
        );
        for d in children(&client.join("credential-files"))?
            .into_iter()
            .filter(|p| p.is_dir())
        {
            files.extend(children(&d)?);
        }
    }
    if files.iter().any(|p| !p.is_file()) {
        return Err(DAMAGED.into());
    }
    Ok(files)
}
pub fn unlock(password: String, enable: bool) -> Result<(), String> {
    let root = crate::clients::root();
    if enable {
        crate::clients::list(&root)?;
    }
    unlock_in(&root, password, enable)
}
fn unlock_in(root: &Path, password: String, enable: bool) -> Result<(), String> {
    if enable && password.trim().chars().count() < 12 {
        return Err("passphrase_short".into());
    }
    let password = SecretString::from(password);
    let epoch = state(root, |s| Ok(s.epoch))?;
    private::protect(root)?;
    let _lock = private::lock(&root.join("secrets.lock"), true)?;
    let blob = match (wrapped(root)?, enable) {
        (None, true) => {
            let secret = Identity::generate().to_string();
            let receiver = age::scrypt::Recipient::new(password.clone());
            age::encrypt(&receiver, secret.expose_secret().as_bytes()).map_err(|_| DAMAGED)?
        }
        (Some(b), false) => b,
        _ => return Err("vault_changed".into()),
    };
    let id = age::scrypt::Identity::new(password);
    let raw = age::secrecy::SecretBox::new(Box::new(
        age::decrypt(&id, &blob).map_err(|_| "unlock_failed")?,
    ));
    let id: Identity = std::str::from_utf8(raw.expose_secret())
        .map_err(|_| DAMAGED)?
        .parse()
        .map_err(|_| DAMAGED)?;
    let pending = root.join("vault-migration.pending");
    let resume = enable || pending.try_exists().map_err(|_| DAMAGED)?;
    let mut writes = vec![];
    for path in inventory(root)? {
        let data = fs::read(&path).map_err(|_| DAMAGED)?;
        let plain = if data.starts_with(FORMAT) {
            age::decrypt(&id, &data).map_err(|_| DAMAGED)?
        } else if resume {
            writes.push((path.clone(), encode(&id, &data)?));
            data
        } else {
            return Err(DAMAGED.into());
        };
        if path == root.join("secrets.json") {
            serde_json::from_slice::<BTreeMap<String, Values>>(&plain).map_err(|_| DAMAGED)?;
        }
    }
    if enable {
        private::write(&pending, b"1")?;
        private::export(&root.join(KEY), &blob)?;
    }
    // Retain the protected key before switching any file. A failed write
    // leaves each original or a verified encrypted copy, never a plaintext backup.
    for (p, b) in writes {
        private::write(&p, &b)?;
    }
    if resume {
        fs::remove_file(&pending).map_err(|_| DAMAGED)?;
    }
    state(root, |s| {
        if s.epoch != epoch {
            return Err("session_changed".into());
        }
        s.key = Some((blob, id));
        Ok(())
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::{FileVault, Vault};
    #[test]
    fn verifies_migration_blocks_wrong_password_and_resumes() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let file = root.join("secrets.json");
        let vault = FileVault(file.clone());
        let stored = Values::from([("password".to_owned(), "synthetic-existing".to_owned())]);
        vault.save("client.one.review.demo", &stored).unwrap();
        let key = root.join("clients/one/signing/files/sig-demo.p8");
        let extra = root.join("clients/two/credential-files/store/restored.json");
        let pw = "synthetic migration passphrase";
        export(&key, b"synthetic signing").unwrap();
        export(&extra, b"synthetic restored").unwrap();
        assert!(unlock_in(root, "short".into(), true).is_err());
        unlock_in(root, pw.into(), true).unwrap();
        for p in [&file, &key, &extra] {
            assert!(fs::read(p).unwrap().starts_with(FORMAT));
        }
        let another = key.with_extension("p12");
        export(&another, b"new").unwrap();
        assert!(fs::read(&another).unwrap().starts_with(FORMAT));
        assert_eq!(read(&key).unwrap(), b"synthetic signing");
        assert_eq!(read(&extra).unwrap(), b"synthetic restored");
        assert_eq!(
            vault.load("client.one.review.demo").unwrap(),
            Some(stored.clone())
        );
        vault.save("client.two.store", &stored).unwrap();
        let before = fs::read(&file).unwrap();
        clear(root, true);
        assert!(read(&key).is_err() && vault.load("client.two.store").is_err());
        assert!(
            vault.save("attempt", &stored).is_err() && vault.delete("client.two.store").is_err()
        );
        assert!(unlock_in(root, "wrong".into(), false).is_err());
        assert_eq!(before, fs::read(&file).unwrap());
        fs::write(root.join("vault-migration.pending"), b"1").unwrap();
        fs::write(&extra, b"unfinished").unwrap();
        unlock_in(root, pw.into(), false).unwrap();
        assert_eq!(read(&extra).unwrap(), b"unfinished");
        assert!(fs::read(&extra).unwrap().starts_with(FORMAT));
        let mut damaged = before;
        damaged.pop();
        fs::write(&file, &damaged).unwrap();
        assert!(vault.save("attempt", &stored).is_err());
        clear(root, true);
        assert!(unlock_in(root, pw.into(), false).is_err());
        assert_eq!(fs::read(&file).unwrap(), damaged);
    }

    #[test]
    fn malformed_legacy_or_partial_state_is_not_overwritten() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path();
        let f = root.join("secrets.json");
        fs::write(&f, b"{broken").unwrap();
        assert!(unlock_in(root, "synthetic migration passphrase".into(), true).is_err());
        assert_eq!(fs::read(f).unwrap(), b"{broken");
        assert!(!root.join(KEY).exists());
    }

    #[test]
    fn session_has_no_files_and_expires_or_cancels_on_switch() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let v = Values::from([("field".into(), "example".into())]);
        temporary(r, 0, "one".into(), &v).unwrap();
        state(r, |s| {
            assert!(s.temporary.contains_key("one") && !s.temporary.contains_key("two"));
            s.temporary.get_mut("one").unwrap().0 -= TTL;
            Ok(())
        })
        .unwrap();
        assert!(state(r, |s| Ok(
            s.temporary.is_empty() && s.expired.contains("one")
        ))
        .unwrap());
        clear(r, false);
        assert!(temporary(r, 0, "one".into(), &v).is_err());
        assert!(FileVault(r.join("secrets.json"))
            .stored("one")
            .unwrap()
            .is_none());
        assert_eq!(fs::read_dir(r).unwrap().count(), 0);
    }
}
