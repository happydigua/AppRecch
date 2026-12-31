//! JSON Web Tokens and RSA signatures for the stores that use them
//! (Apple: ES256; Google, Samsung: RS256; RuStore: RSA SHA-512).
//!
//! Keys are read from files the developer points at; they are never logged
//! or copied.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use rsa::pkcs1::DecodeRsaPrivateKey;
use rsa::pkcs1v15::SigningKey;
use rsa::pkcs8::DecodePrivateKey;
use rsa::signature::{SignatureEncoding, Signer};
use rsa::RsaPrivateKey;
use serde_json::Value;
use sha2::{Sha256, Sha512};

use super::{ErrorKind, StoreError};

fn local(e: impl std::fmt::Display) -> StoreError {
    StoreError::new(ErrorKind::Local, e.to_string())
}

/// Read a key file, or return the value directly when PEM/JSON content was
/// pasted inline. Errors never show key contents.
pub fn read_key_file(path: &str, what: &str) -> super::Result<String> {
    if crate::creds::is_inline_file_content(path) {
        return Ok(path.trim().to_string());
    }
    crate::protection::read(std::path::Path::new(path))
        .and_then(|bytes|String::from_utf8(bytes).map_err(|_|"invalid key file".into()))
        .map_err(|_|local(format!("Cannot read {what}")))
}

fn signing_input(header: &Value, claims: &Value) -> String {
    format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    )
}

fn rsa_key(pem: &str) -> super::Result<RsaPrivateKey> {
    let pem = pem.trim();
    RsaPrivateKey::from_pkcs8_pem(pem)
        .or_else(|_| RsaPrivateKey::from_pkcs1_pem(pem))
        .map_err(|_| local("private key is not an RSA key in PEM format"))
}

/// The bare base64 body of a PEM block, or a raw base64 key, as DER bytes.
fn der_of(text: &str) -> Option<Vec<u8>> {
    let body: String = text
        .lines()
        .filter(|l| !l.starts_with("-----"))
        .flat_map(|l| l.chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    STANDARD.decode(body).ok()
}

/// An RSA key given as PEM or as the bare base64 that some consoles show.
fn rsa_key_any(text: &str) -> super::Result<RsaPrivateKey> {
    if text.trim_start().starts_with("-----") {
        return rsa_key(text);
    }
    let der = der_of(text).ok_or_else(|| local("private key is not valid base64"))?;
    RsaPrivateKey::from_pkcs8_der(&der)
        .or_else(|_| RsaPrivateKey::from_pkcs1_der(&der))
        .map_err(|_| local("private key is not an RSA key"))
}

/// A signed RS256 token. The header gets `alg` and `typ` added.
pub fn rs256(mut header: Value, claims: &Value, pem: &str) -> super::Result<String> {
    header["alg"] = "RS256".into();
    header["typ"] = "JWT".into();
    let input = signing_input(&header, claims);
    let key = SigningKey::<Sha256>::new(rsa_key_any(pem)?);
    let sig = key.sign(input.as_bytes()).to_vec();
    Ok(format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig)))
}

/// A signed ES256 token (P-256, raw r||s signature as JWS requires).
pub fn es256(mut header: Value, claims: &Value, pem: &str) -> super::Result<String> {
    use p256::ecdsa::{Signature, SigningKey as EcKey};
    use p256::pkcs8::DecodePrivateKey as _;
    header["alg"] = "ES256".into();
    header["typ"] = "JWT".into();
    let input = signing_input(&header, claims);
    let key = EcKey::from_pkcs8_pem(pem.trim())
        .map_err(|_| local("private key is not a P-256 key in PKCS#8 PEM format (.p8)"))?;
    let sig: Signature = key.sign(input.as_bytes());
    Ok(format!(
        "{input}.{}",
        URL_SAFE_NO_PAD.encode(sig.to_bytes())
    ))
}

/// RSA PKCS#1 v1.5 with SHA-512 over `data`, standard base64.
pub fn rsa_sha512_b64(data: &str, key_text: &str) -> super::Result<String> {
    let key = SigningKey::<Sha512>::new(rsa_key_any(key_text)?);
    Ok(STANDARD.encode(key.sign(data.as_bytes()).to_vec()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rsa::pkcs1v15::{Signature as RsaSig, VerifyingKey};
    use rsa::pkcs8::{EncodePrivateKey, LineEnding};
    use rsa::signature::Verifier;
    use serde_json::json;

    /// A throwaway RSA key for adapter tests (small, so tests stay fast).
    pub fn test_rsa_pem() -> String {
        let key = RsaPrivateKey::new(&mut rand::thread_rng(), 1024).unwrap();
        key.to_pkcs8_pem(LineEnding::LF).unwrap().to_string()
    }

    pub fn test_p8() -> String {
        use p256::pkcs8::EncodePrivateKey as _;
        let key = p256::SecretKey::random(&mut rand::thread_rng());
        key.to_pkcs8_pem(LineEnding::LF).unwrap().to_string()
    }

    fn parts(jwt: &str) -> (Value, Value, Vec<u8>) {
        let p: Vec<&str> = jwt.split('.').collect();
        assert_eq!(p.len(), 3);
        let h = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(p[0]).unwrap()).unwrap();
        let c = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(p[1]).unwrap()).unwrap();
        (h, c, URL_SAFE_NO_PAD.decode(p[2]).unwrap())
    }

    #[test]
    fn es256_signs_and_verifies() {
        use p256::ecdsa::{signature::Verifier as _, Signature, SigningKey as EcKey};
        use p256::pkcs8::DecodePrivateKey as _;
        let pem = test_p8();
        let jwt = es256(json!({"kid": "K1"}), &json!({"iss": "x"}), &pem).unwrap();
        let (h, c, sig) = parts(&jwt);
        assert_eq!(h["alg"], "ES256");
        assert_eq!(h["kid"], "K1");
        assert_eq!(c["iss"], "x");
        assert_eq!(sig.len(), 64, "raw r||s, not DER");
        let vk = *EcKey::from_pkcs8_pem(&pem).unwrap().verifying_key();
        let input = jwt.rsplit_once('.').unwrap().0;
        vk.verify(input.as_bytes(), &Signature::from_slice(&sig).unwrap())
            .unwrap();
    }

    #[test]
    fn rs256_signs_and_verifies() {
        let pem = test_rsa_pem();
        let jwt = rs256(json!({}), &json!({"iss": "a@b"}), &pem).unwrap();
        let (h, _, sig) = parts(&jwt);
        assert_eq!(h["alg"], "RS256");
        let key = rsa_key(&pem).unwrap();
        let vk = VerifyingKey::<Sha256>::new(key.to_public_key());
        let input = jwt.rsplit_once('.').unwrap().0;
        vk.verify(input.as_bytes(), &RsaSig::try_from(sig.as_slice()).unwrap())
            .unwrap();
    }

    #[test]
    fn bare_base64_key_is_accepted() {
        let pem = test_rsa_pem();
        let bare: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
        assert!(rsa_sha512_b64("abc", &bare).is_ok());
    }

    #[test]
    fn bad_key_never_echoes_it() {
        let e = es256(json!({}), &json!({}), "not-a-key-secret").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Local);
        assert!(!e.detail.contains("not-a-key-secret"));
    }
}
