//! Request signing shared by OPPO and vivo.

use hmac::{Hmac, Mac};
use sha2::Sha256;

/// HMAC-SHA256 over `k1=v1&k2=v2…` with keys in ASCII order, `skip` left
/// out, as lowercase hex.
pub fn hmac_sorted(params: &[(String, String)], skip: &str, secret: &str) -> String {
    let mut sorted: Vec<&(String, String)> = params.iter().filter(|(k, _)| k != skip).collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let text = sorted
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(text.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

pub fn unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn unix_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_and_skipped() {
        let p = vec![
            ("b".to_string(), "2".to_string()),
            ("a".to_string(), "1".to_string()),
            ("sign".to_string(), "x".to_string()),
        ];
        // HMAC-SHA256("key", "a=1&b=2")
        let mut mac = Hmac::<Sha256>::new_from_slice(b"key").unwrap();
        mac.update(b"a=1&b=2");
        let want = hex::encode(mac.finalize().into_bytes());
        assert_eq!(hmac_sorted(&p, "sign", "key"), want);
        assert_eq!(want.len(), 64);
    }
}
