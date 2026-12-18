//! The parts of a store account that aren't secret (client ids, e-mail,
//! certificate paths), kept from an import whose secret was left blank, so
//! the developer only has to type the secret. Never holds a secret.

use std::collections::BTreeMap;
use std::path::Path;

use crate::creds::{self, FieldKind, Values};

const FILE: &str = "account-drafts.json";

pub type Drafts = BTreeMap<String, Values>;

pub fn load(dir: &Path) -> Drafts {
    std::fs::read_to_string(dir.join(FILE)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn write(dir: &Path, d: &Drafts) -> Result<(), String> {
    if d.is_empty() {
        let _ = std::fs::remove_file(dir.join(FILE));
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(FILE), serde_json::to_string_pretty(d).unwrap()).map_err(|e| e.to_string())
}

/// Saves the non-secret fields of `values` (secret ones are dropped).
pub fn put(dir: &Path, set_id: &str, values: &Values) -> Result<(), String> {
    let Some(set) = creds::set(set_id) else { return Ok(()) };
    let public: Values = values
        .iter()
        .filter(|(k, v)| set.fields.iter().any(|f| f.key == k.as_str() && !matches!(f.kind, FieldKind::Secret) && !(matches!(f.kind, FieldKind::File) && creds::is_inline_file_content(v))))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut d = load(dir);
    if public.is_empty() {
        d.remove(set_id);
    } else {
        d.insert(set_id.to_string(), public);
    }
    write(dir, &d)
}

/// Drops a draft once the account is saved.
pub fn remove(dir: &Path, set_id: &str) -> Result<(), String> {
    let mut d = load(dir);
    if d.remove(set_id).is_some() {
        write(dir, &d)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_never_kept() {
        let dir = std::env::temp_dir().join(format!("apprecch-drafts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let v: Values = [("client_id".to_string(), "123".to_string()), ("client_secret".to_string(), "s3cret".to_string())].into();
        put(&dir, "oppo", &v).unwrap();
        let d = load(&dir);
        assert_eq!(d["oppo"].get("client_id").map(String::as_str), Some("123"));
        assert!(!std::fs::read_to_string(dir.join(FILE)).unwrap().contains("s3cret"));
        remove(&dir, "oppo").unwrap();
        assert!(load(&dir).is_empty());
    }
}
