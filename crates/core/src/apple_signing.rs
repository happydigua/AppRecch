//! Apple Developer cloud signing management via the App Store Connect API:
//! certificates, devices, bundle IDs and provisioning profiles.
//!
//! Works identically on macOS, Windows and Linux using pure-Rust CSR generation
//! and the existing team `.p8` API key from the `apple` credential set.

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapters::jwt::{es256, read_key_file};
use crate::adapters::sign::unix_secs;
use crate::creds::{Values, Vault};
use crate::http::{Method, Request, Response, Transport};
use crate::signing;

const API: &str = "https://api.appstoreconnect.apple.com/v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleCert {
    pub id: String,
    pub name: String,
    pub certificate_type: String,
    pub display_name: String,
    pub expiration_date: Option<String>,
    pub serial_number: Option<String>,
    pub platform: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleDevice {
    pub id: String,
    pub name: String,
    pub udid: String,
    pub platform: String,
    pub status: String,
    pub model: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleBundleId {
    pub id: String,
    pub name: String,
    pub identifier: String,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleProfile {
    pub id: String,
    pub name: String,
    pub profile_type: String,
    pub profile_state: String,
    pub expiration_date: Option<String>,
    pub uuid: Option<String>,
    pub platform: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppleSigningOverview {
    pub certificates: Vec<AppleCert>,
    pub profiles: Vec<AppleProfile>,
    pub devices: Vec<AppleDevice>,
    pub bundle_ids: Vec<AppleBundleId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatedCertResult {
    pub cert: AppleCert,
    pub vault_item_id: String,
    pub format: String,
    pub note: Option<String>,
}

fn str_of(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(String::from)
}

fn load_apple_creds(vault: &dyn Vault) -> Result<Values, String> {
    let vals = vault
        .load("apple")?
        .ok_or_else(|| "尚未配置 App Store Connect 凭据，请先在「商店账号」中配置 Apple API Key。".to_string())?;
    for k in ["issuer_id", "key_id", "key_file"] {
        if vals.get(k).map(|s| s.trim().is_empty()).unwrap_or(true) {
            return Err(format!("App Store Connect 凭据缺少字段 {k}"));
        }
    }
    Ok(vals)
}

fn bearer_token(v: &Values) -> Result<String, String> {
    let pem = read_key_file(&v["key_file"], "API key file").map_err(|e| e.detail)?;
    let now = unix_secs();
    es256(
        json!({"kid": v["key_id"]}),
        &json!({
            "iss": v["issuer_id"],
            "iat": now,
            "exp": now + 15 * 60,
            "aud": "appstoreconnect-v1",
        }),
        &pem,
    )
    .map_err(|e| e.detail)
}

fn check_resp(r: &Response, what: &str) -> Result<Value, String> {
    if r.text.trim().is_empty() && (200..300).contains(&r.status) {
        return Ok(json!({}));
    }
    let j: Value = serde_json::from_str(&r.text)
        .map_err(|_| format!("{what}: HTTP {} (invalid JSON)", r.status))?;
    if (200..300).contains(&r.status) {
        return Ok(j);
    }
    let e0 = &j["errors"][0];
    let detail = str_of(&e0["detail"])
        .or_else(|| str_of(&e0["title"]))
        .unwrap_or_else(|| format!("HTTP {}", r.status));
    Err(format!("{what}: {detail}"))
}

fn get_json(t: &dyn Transport, v: &Values, req: Request, what: &str) -> Result<Value, String> {
    let tok = bearer_token(v)?;
    let r = t.send(&req.header("Authorization", &format!("Bearer {tok}")))?;
    check_resp(&r, what)
}

fn send_json(
    t: &dyn Transport,
    v: &Values,
    method: Method,
    url: String,
    body: Option<Value>,
    what: &str,
) -> Result<Value, String> {
    let tok = bearer_token(v)?;
    let mut req = Request::with_method(method, url).header("Authorization", &format!("Bearer {tok}"));
    if let Some(b) = body {
        req = req.json(b);
    }
    let r = t.send(&req)?;
    check_resp(&r, what)
}

fn parse_cert(item: &Value) -> AppleCert {
    let a = &item["attributes"];
    AppleCert {
        id: str_of(&item["id"]).unwrap_or_default(),
        name: str_of(&a["name"]).unwrap_or_default(),
        certificate_type: str_of(&a["certificateType"]).unwrap_or_default(),
        display_name: str_of(&a["displayName"]).or_else(|| str_of(&a["name"])).unwrap_or_default(),
        expiration_date: str_of(&a["expirationDate"]),
        serial_number: str_of(&a["serialNumber"]),
        platform: str_of(&a["platform"]),
    }
}

fn parse_profile(item: &Value) -> AppleProfile {
    let a = &item["attributes"];
    AppleProfile {
        id: str_of(&item["id"]).unwrap_or_default(),
        name: str_of(&a["name"]).unwrap_or_default(),
        profile_type: str_of(&a["profileType"]).unwrap_or_default(),
        profile_state: str_of(&a["profileState"]).unwrap_or_default(),
        expiration_date: str_of(&a["expirationDate"]),
        uuid: str_of(&a["uuid"]),
        platform: str_of(&a["platform"]),
    }
}

pub fn list_overview(vault: &dyn Vault, t: &dyn Transport) -> Result<AppleSigningOverview, String> {
    let v = load_apple_creds(vault)?;

    let cj = get_json(
        t,
        &v,
        Request::get(format!("{API}/certificates"))
            .query("limit", "100")
            .query("fields[certificates]", "name,certificateType,displayName,expirationDate,serialNumber,platform"),
        "list certificates",
    )?;
    let certificates = cj["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(parse_cert)
        .collect();

    let pj = get_json(
        t,
        &v,
        Request::get(format!("{API}/profiles"))
            .query("limit", "100")
            .query("fields[profiles]", "name,profileType,profileState,expirationDate,uuid,platform"),
        "list profiles",
    )?;
    let profiles = pj["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(parse_profile)
        .collect();

    let dj = get_json(
        t,
        &v,
        Request::get(format!("{API}/devices")).query("limit", "100"),
        "list devices",
    )?;
    let devices = dj["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            let a = &d["attributes"];
            AppleDevice {
                id: str_of(&d["id"]).unwrap_or_default(),
                name: str_of(&a["name"]).unwrap_or_default(),
                udid: str_of(&a["udid"]).unwrap_or_default(),
                platform: str_of(&a["platform"]).unwrap_or_else(|| "IOS".into()),
                status: str_of(&a["status"]).unwrap_or_default(),
                model: str_of(&a["model"]),
            }
        })
        .collect();

    let bj = get_json(
        t,
        &v,
        Request::get(format!("{API}/bundleIds")).query("limit", "100"),
        "list bundleIds",
    )?;
    let bundle_ids = bj["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| {
            let a = &b["attributes"];
            AppleBundleId {
                id: str_of(&b["id"]).unwrap_or_default(),
                name: str_of(&a["name"]).unwrap_or_default(),
                identifier: str_of(&a["identifier"]).unwrap_or_default(),
                platform: str_of(&a["platform"]).unwrap_or_else(|| "IOS".into()),
            }
        })
        .collect();

    Ok(AppleSigningOverview {
        certificates,
        profiles,
        devices,
        bundle_ids,
    })
}

/// Generates a 2048-bit RSA keypair + CSR locally in pure Rust, submits it to
/// `POST /v1/certificates`, and archives the signed certificate (packaged into
/// `.p12` when OpenSSL is available, or `.cer` + `.key` fallback) into the local
/// signing vault.
pub fn create_certificate(
    vault: &dyn Vault,
    t: &dyn Transport,
    signing_dir: &std::path::Path,
    cert_type: &str,
    common_name: &str,
    p12_password: &str,
) -> Result<CreatedCertResult, String> {
    let v = load_apple_creds(vault)?;
    let cn = if common_name.trim().is_empty() {
        "AppRecch Apple Signing"
    } else {
        common_name.trim()
    };
    let (key_pem, csr_pem) = signing::generate_rsa_csr(cn)?;
    let csr_b64 = base64::engine::general_purpose::STANDARD.encode(csr_pem.as_bytes());

    let res = send_json(
        t,
        &v,
        Method::Post,
        format!("{API}/certificates"),
        Some(json!({
            "data": {
                "type": "certificates",
                "attributes": {
                    "certificateType": cert_type,
                    "csrContent": csr_b64,
                }
            }
        })),
        "create certificate",
    )?;
    let cert = parse_cert(&res["data"]);
    let content_b64 = res["data"]["attributes"]["certificateContent"]
        .as_str()
        .ok_or("create certificate: missing certificateContent")?;
    let cer_der = base64::engine::general_purpose::STANDARD
        .decode(content_b64.replace(['\r', '\n', ' '], ""))
        .map_err(|_| "create certificate: invalid base64 certificateContent")?;

    let safe_name: String = cert
        .display_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let stem = if safe_name.is_empty() { cert.id.clone() } else { safe_name };
    let pw = if p12_password.trim().is_empty() {
        "apprecch"
    } else {
        p12_password.trim()
    };

    if let Ok(p12_bytes) = signing::try_build_p12(&key_pem, &cer_der, pw, &cert.display_name) {
        let item = signing::add_bytes(
            signing_dir,
            vault,
            &format!("{stem}.p12"),
            &p12_bytes,
            Some(pw),
            Some(&cert.display_name),
        )?;
        Ok(CreatedCertResult {
            cert,
            vault_item_id: item.id,
            format: "p12".into(),
            note: None,
        })
    } else {
        let item = signing::add_bytes(
            signing_dir,
            vault,
            &format!("{stem}.cer"),
            &cer_der,
            None,
            Some(&cert.display_name),
        )?;
        let key_path = signing_dir.join("files").join(format!("{}.key.pem", item.id));
        if let Some(p) = key_path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(&key_path, &key_pem);
        Ok(CreatedCertResult {
            cert,
            vault_item_id: item.id,
            format: "cer".into(),
            note: Some(format!(
                "已保存 .cer 证书到签名库；本机未检测到 openssl，对应私钥已保存在 {}",
                key_path.display()
            )),
        })
    }
}

pub fn revoke_certificate(vault: &dyn Vault, t: &dyn Transport, cert_id: &str) -> Result<(), String> {
    let v = load_apple_creds(vault)?;
    send_json(
        t,
        &v,
        Method::Delete,
        format!("{API}/certificates/{cert_id}"),
        None,
        "revoke certificate",
    )?;
    Ok(())
}

pub fn register_device(
    vault: &dyn Vault,
    t: &dyn Transport,
    name: &str,
    udid: &str,
    platform: &str,
) -> Result<AppleDevice, String> {
    let v = load_apple_creds(vault)?;
    let plat = if platform.trim().is_empty() { "IOS" } else { platform.trim() };
    let res = send_json(
        t,
        &v,
        Method::Post,
        format!("{API}/devices"),
        Some(json!({
            "data": {
                "type": "devices",
                "attributes": {
                    "name": name.trim(),
                    "udid": udid.trim(),
                    "platform": plat,
                }
            }
        })),
        "register device",
    )?;
    let d = &res["data"];
    let a = &d["attributes"];
    Ok(AppleDevice {
        id: str_of(&d["id"]).unwrap_or_default(),
        name: str_of(&a["name"]).unwrap_or_else(|| name.trim().into()),
        udid: str_of(&a["udid"]).unwrap_or_else(|| udid.trim().into()),
        platform: str_of(&a["platform"]).unwrap_or_else(|| plat.into()),
        status: str_of(&a["status"]).unwrap_or_else(|| "ENABLED".into()),
        model: str_of(&a["model"]),
    })
}

pub fn register_bundle_id(
    vault: &dyn Vault,
    t: &dyn Transport,
    name: &str,
    identifier: &str,
    platform: &str,
) -> Result<AppleBundleId, String> {
    let v = load_apple_creds(vault)?;
    let name = name.trim();
    let identifier = identifier.trim();
    if name.is_empty() {
        return Err("请填写 Bundle ID 名称".into());
    }
    if identifier.is_empty() {
        return Err("请填写 Bundle ID 标识符（例如 com.example.app）".into());
    }
    let plat = if platform.trim().is_empty() {
        "IOS"
    } else {
        platform.trim()
    };
    let res = send_json(
        t,
        &v,
        Method::Post,
        format!("{API}/bundleIds"),
        Some(json!({
            "data": {
                "type": "bundleIds",
                "attributes": {
                    "name": name,
                    "identifier": identifier,
                    "platform": plat,
                }
            }
        })),
        "create bundleId",
    )?;
    let d = &res["data"];
    let a = &d["attributes"];
    Ok(AppleBundleId {
        id: str_of(&d["id"]).unwrap_or_default(),
        name: str_of(&a["name"]).unwrap_or_else(|| name.into()),
        identifier: str_of(&a["identifier"]).unwrap_or_else(|| identifier.into()),
        platform: str_of(&a["platform"]).unwrap_or_else(|| plat.into()),
    })
}

pub fn delete_bundle_id(vault: &dyn Vault, t: &dyn Transport, bundle_id: &str) -> Result<(), String> {
    let v = load_apple_creds(vault)?;
    send_json(
        t,
        &v,
        Method::Delete,
        format!("{API}/bundleIds/{bundle_id}"),
        None,
        "delete bundleId",
    )?;
    Ok(())
}

pub fn create_profile(
    vault: &dyn Vault,
    t: &dyn Transport,
    signing_dir: &std::path::Path,
    name: &str,
    profile_type: &str,
    bundle_id: &str,
    cert_ids: &[String],
    device_ids: &[String],
) -> Result<AppleProfile, String> {
    let v = load_apple_creds(vault)?;
    if cert_ids.is_empty() {
        return Err("请至少选择一个证书来绑定描述文件".into());
    }
    let mut rels = serde_json::Map::new();
    rels.insert(
        "bundleId".into(),
        json!({ "data": { "type": "bundleIds", "id": bundle_id } }),
    );
    rels.insert(
        "certificates".into(),
        json!({
            "data": cert_ids.iter().map(|id| json!({ "type": "certificates", "id": id })).collect::<Vec<_>>()
        }),
    );
    if !device_ids.is_empty() {
        rels.insert(
            "devices".into(),
            json!({
                "data": device_ids.iter().map(|id| json!({ "type": "devices", "id": id })).collect::<Vec<_>>()
            }),
        );
    }
    let res = send_json(
        t,
        &v,
        Method::Post,
        format!("{API}/profiles"),
        Some(json!({
            "data": {
                "type": "profiles",
                "attributes": {
                    "name": name.trim(),
                    "profileType": profile_type,
                },
                "relationships": Value::Object(rels),
            }
        })),
        "create profile",
    )?;
    let prof = parse_profile(&res["data"]);
    if let Some(content_b64) = res["data"]["attributes"]["profileContent"].as_str() {
        if let Ok(bytes) = base64::engine::general_purpose::STANDARD
            .decode(content_b64.replace(['\r', '\n', ' '], ""))
        {
            let _ = signing::add_bytes(
                signing_dir,
                vault,
                &format!("{}.mobileprovision", prof.name),
                &bytes,
                None,
                Some(&prof.name),
            );
        }
    }
    Ok(prof)
}

pub fn download_profile_to_vault(
    vault: &dyn Vault,
    t: &dyn Transport,
    signing_dir: &std::path::Path,
    profile_id: &str,
) -> Result<signing::Item, String> {
    let v = load_apple_creds(vault)?;
    let res = get_json(
        t,
        &v,
        Request::get(format!("{API}/profiles/{profile_id}")),
        "get profile",
    )?;
    let prof = parse_profile(&res["data"]);
    let content_b64 = res["data"]["attributes"]["profileContent"]
        .as_str()
        .ok_or("get profile: missing profileContent")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(content_b64.replace(['\r', '\n', ' '], ""))
        .map_err(|_| "get profile: invalid base64 profileContent")?;
    signing::add_bytes(
        signing_dir,
        vault,
        &format!("{}.mobileprovision", prof.name),
        &bytes,
        None,
        Some(&prof.name),
    )
}

pub fn delete_profile(vault: &dyn Vault, t: &dyn Transport, profile_id: &str) -> Result<(), String> {
    let v = load_apple_creds(vault)?;
    send_json(
        t,
        &v,
        Method::Delete,
        format!("{API}/profiles/{profile_id}"),
        None,
        "delete profile",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;

    fn test_vault(dir: &std::path::Path) -> crate::creds::MemoryVault {
        let p8 = dir.join("AuthKey_TEST.p8");
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(&p8, crate::adapters::jwt::tests::test_p8()).unwrap();
        let v = crate::creds::MemoryVault::default();
        let mut vals = Values::new();
        vals.insert("issuer_id".into(), "69a6de7e-0000-47e3-e053-5b8c7c11a4d1".into());
        vals.insert("key_id".into(), "2X9R4HXF34".into());
        vals.insert("key_file".into(), p8.display().to_string());
        v.save("apple", &vals).unwrap();
        v
    }

    #[test]
    fn lists_overview_from_asc() {
        let d = std::env::temp_dir().join(format!("apprecch-asc-sign-{}", std::process::id()));
        let v = test_vault(&d);
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/certificates") {
                MockTransport::ok(r#"{"data":[{"id":"c1","attributes":{"name":"Dist","certificateType":"DISTRIBUTION","displayName":"Apple Distribution","expirationDate":"2027-06-01T00:00:00Z","serialNumber":"ABC"}}]}"#)
            } else if req.url.ends_with("/profiles") {
                MockTransport::ok(r#"{"data":[{"id":"p1","attributes":{"name":"AppStore Profile","profileType":"IOS_APP_STORE","profileState":"ACTIVE","expirationDate":"2027-06-01T00:00:00Z"}}]}"#)
            } else if req.url.ends_with("/devices") {
                MockTransport::ok(r#"{"data":[{"id":"d1","attributes":{"name":"iPhone 16","udid":"00008140-001","platform":"IOS","status":"ENABLED"}}]}"#)
            } else if req.url.ends_with("/bundleIds") {
                MockTransport::ok(r#"{"data":[{"id":"b1","attributes":{"name":"Demo","identifier":"com.example.demo","platform":"IOS"}}]}"#)
            } else {
                panic!("unexpected url: {}", req.url);
            }
        });
        let ov = list_overview(&v, &t).unwrap();
        assert_eq!(ov.certificates.len(), 1);
        assert_eq!(ov.profiles.len(), 1);
        assert_eq!(ov.devices.len(), 1);
        assert_eq!(ov.bundle_ids.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn registers_bundle_id_on_asc() {
        let d = std::env::temp_dir().join(format!("apprecch-asc-bid-{}", std::process::id()));
        let v = test_vault(&d);
        let t = MockTransport::new(|req| {
            assert_eq!(req.method, Method::Post);
            assert!(req.url.ends_with("/bundleIds"));
            MockTransport::ok(
                r#"{"data":{"id":"b2","attributes":{"name":"New App","identifier":"com.example.newapp","platform":"IOS"}}}"#,
            )
        });
        let bid = register_bundle_id(&v, &t, "New App", "com.example.newapp", "IOS").unwrap();
        assert_eq!(bid.id, "b2");
        assert_eq!(bid.identifier, "com.example.newapp");
        let _ = std::fs::remove_dir_all(&d);
    }
}
