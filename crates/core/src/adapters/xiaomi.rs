//! Xiaomi automatic publishing API.
//! Docs: https://dev.mi.com/xiaomihyperos/documentation/detail?pId=1134
//!
//! `updateVersion` describes whether an update is permitted. A lock alone
//! cannot establish whether a particular version is under review.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use md5::{Digest, Md5};
use rsa::pkcs8::DecodePublicKey;
use rsa::traits::PublicKeyParts;
use rsa::{Pkcs1v15Encrypt, RsaPublicKey};
use serde_json::{json, Value};
use x509_cert::der::{Decode, DecodePem, Encode};
use x509_cert::Certificate;

use super::*;
use crate::http::{Part, Request};

const API: &str = "https://api.developer.xiaomi.com/devupload";

pub struct Xiaomi {
    v: Values,
    key: RsaPublicKey,
}

/// Read Xiaomi's public key certificate (DER, PEM, or bare base64).
pub fn load_cert(bytes: &[u8]) -> std::result::Result<RsaPublicKey, String> {
    let cert = if bytes.starts_with(b"-----") {
        Certificate::from_pem(bytes).map_err(|e| e.to_string())?
    } else if let Ok(c) = Certificate::from_der(bytes) {
        c
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let decoded = STANDARD.decode(compact).map_err(|e| e.to_string())?;
        Certificate::from_der(&decoded).map_err(|e| e.to_string())?
    } else {
        Certificate::from_der(bytes).map_err(|e| e.to_string())?
    };
    let spki = cert
        .tbs_certificate
        .subject_public_key_info
        .to_der()
        .map_err(|e| e.to_string())?;
    RsaPublicKey::from_public_key_der(&spki).map_err(|e| e.to_string())
}

fn md5_hex(s: &str) -> String {
    hex::encode(Md5::digest(s.as_bytes()))
}

/// SIG: JSON `{sig: [{name, hash}], password: private_key}`, RSA PKCS#1 v1.5
/// encrypted in chunks of (key bytes - 11), as lowercase hex.
pub fn encrypt_sig(
    items: &[(&str, String)],
    private_key: &str,
    key: &RsaPublicKey,
) -> std::result::Result<String, String> {
    let sig: Vec<Value> = items
        .iter()
        .map(|(name, hash)| json!({"name": name, "hash": hash}))
        .collect();
    let plain = serde_json::to_vec(&json!({"sig": sig, "password": private_key}))
        .map_err(|e| e.to_string())?;
    let chunk = key.size() - 11;
    let mut rng = rand::thread_rng();
    let mut out = Vec::new();
    for part in plain.chunks(chunk) {
        out.extend(
            key.encrypt(&mut rng, Pkcs1v15Encrypt, part)
                .map_err(|e| e.to_string())?,
        );
    }
    Ok(hex::encode(out))
}

impl Xiaomi {
    pub fn new(v: Values) -> Result<Self> {
        let raw = v["cert_file"].trim();
        let inline = crate::creds::is_inline_file_content(raw);
        let bytes = if inline {
            raw.as_bytes().to_vec()
        } else {
            crate::protection::read(std::path::Path::new(raw)).map_err(|e| {
                StoreError::new(ErrorKind::Local, format!("certificate file {raw}: {e}"))
            })?
        };
        let key = load_cert(&bytes).map_err(|e| {
            let label = if inline {
                "certificate".to_string()
            } else {
                format!("certificate file {raw}")
            };
            StoreError::new(ErrorKind::Local, format!("{label}: {e}"))
        })?;
        Ok(Xiaomi { v, key })
    }
}

fn mime_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/png",
    }
}

/// Xiaomi 2026-02-04 structured `testAccount` JSON string format.
fn xiaomi_test_account_json(ri: &crate::apps::ReviewInfo) -> Option<String> {
    let n = ri.normalized();
    if n.is_empty() {
        return None;
    }
    let mut zh = serde_json::Map::new();
    if n.has_account() {
        let t = if n.is_sms() { 2 } else { 1 };
        let mut acc = serde_json::Map::new();
        acc.insert("t".into(), json!(t));
        acc.insert("a".into(), json!(crate::apps::ReviewInfo::truncate_chars(&n.account, 50)));
        let secret = if n.is_sms() {
            if !n.access_code.is_empty() { &n.access_code } else { &n.password }
        } else {
            &n.password
        };
        if !secret.is_empty() {
            acc.insert("p".into(), json!(crate::apps::ReviewInfo::truncate_chars(secret, 50)));
        }
        if !n.is_sms() && !n.access_code.is_empty() {
            acc.insert("c".into(), json!(crate::apps::ReviewInfo::truncate_chars(&n.access_code, 50)));
        }
        zh.insert("accounts".into(), json!([Value::Object(acc)]));
    }
    if !n.notes.is_empty() {
        zh.insert("auditNotes".into(), json!(crate::apps::ReviewInfo::truncate_chars(&n.notes, 500)));
    }
    Some(json!({ "zh_CN": Value::Object(zh) }).to_string())
}

fn push_data(email: &str, app_name: &str, info: &PackageInfo, input: &ReleaseInput) -> Value {
    let mut app = json!({
        "appName": app_name,
        "packageName": info.package,
        "updateDesc": input.notes,
        "privacyUrl": input.privacy_url.clone().unwrap_or_default(),
    });
    if let Some(v) = &info.version_name {
        app["versionName"] = json!(v);
    }
    if let Some(at) = input.release_at {
        app["onlineTime"] = json!(at * 1000);
    }
    if let Some(ta) = xiaomi_test_account_json(&input.review_info) {
        app["testAccount"] = json!(ta);
    }
    json!({"userName": email, "synchroType": 1, "appInfo": app})
}

impl Xiaomi {
    /// `/dev/push` with synchroType 2: changes the listing and goes straight
    /// into review. There is no draft and no second call.
    fn push_info(
        &self,
        t: &dyn Transport,
        app_info: Value,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        let data = json!({"userName": self.v["email"], "synchroType": 2, "appInfo": app_info}).to_string();
        let local = |e: String| StoreError::new(ErrorKind::Local, e);
        let mut items: Vec<(String, String)> = vec![("RequestData".into(), md5_hex(&data))];
        let mut parts = vec![Part::text("RequestData", data)];
        if let Some(ic) = icon {
            let p = std::path::Path::new(&ic.path);
            items.push(("icon".into(), md5_file(p).map_err(local)?));
            parts.push(Part::file("icon", p, mime_for(p)));
        }
        for (idx, sc) in screenshots.iter().take(5).enumerate() {
            let p = std::path::Path::new(&sc.path);
            let field = format!("screenshot_{}", idx + 1);
            items.push((field.clone(), md5_file(p).map_err(local)?));
            parts.push(Part::file(&field, p, mime_for(p)));
        }
        let sig_refs: Vec<(&str, String)> = items.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        let sig = encrypt_sig(&sig_refs, &self.v["private_key"], &self.key).map_err(local)?;
        parts.insert(1, Part::text("SIG", sig));
        let req = Request::post(format!("{API}/dev/push")).multipart(parts);
        let r = send(t, &req)?;
        let j = json_of(&r, "dev/push")?;
        if r.status != 200 || j["result"].as_i64() != Some(0) {
            let msg = j["message"].as_str().unwrap_or("");
            let code = str_of(&j["result"]).unwrap_or_else(|| r.status.to_string());
            if j["result"].as_i64() == Some(-20008) {
                return Err(StoreError::api(
                    code,
                    "小米当前不允许接口单独修改应用信息（updateInfo=false）。可在发版页随新包一并上传图标和截图，或在小米开发者站后台更新。",
                ));
            }
            return Err(StoreError::api(code, format!("dev/push (synchroType=2): {msg}")));
        }
        Ok(())
    }

    fn fetch(&self, t: &dyn Transport, package: &str) -> Result<Value> {
        let request_data = json!({"packageName": package, "userName": self.v["email"]}).to_string();
        let sig = encrypt_sig(
            &[("RequestData", md5_hex(&request_data))],
            &self.v["private_key"],
            &self.key,
        )
        .map_err(|e| StoreError::new(ErrorKind::Local, e))?;
        let req = Request::post(format!("{API}/dev/query")).form(vec![
            ("RequestData".into(), request_data),
            ("SIG".into(), sig),
        ]);
        let r = send(t, &req)?;
        let j = json_of(&r, "dev/query")?;
        if r.status != 200 || j["result"].as_i64() != Some(0) {
            let msg = j["message"].as_str().unwrap_or("");
            let code = str_of(&j["result"]).unwrap_or_else(|| r.status.to_string());
            return Err(StoreError::api(code, format!("dev/query: {msg}")));
        }
        if j["packageInfo"].is_null() {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        }
        Ok(j)
    }
}

impl Adapter for Xiaomi {
    fn update_state(&self, t: &dyn Transport, package: &str) -> Result<Current> {
        let j = self.fetch(t, package)?;
        let info = &j["packageInfo"];
        let allowed = j["updateInfo"].as_bool();
        Ok(Current {
            listing: None,
            version: str_of(&info["versionName"]),
            snapshot: format!("{allowed:?} {:?} {:?}", str_of(&info["appName"]), str_of(&info["versionCode"])),
            blocked: (allowed != Some(true)).then(|| {
                Msg::new(
                    "小米现在不允许修改资料（updateInfo 不为 true），通常是有内容正在审核，请到小米开放平台查看",
                    "Xiaomi doesn't allow listing changes now (updateInfo isn't true), usually because something is in review; check its console",
                )
            }),
        })
    }

    fn update_calls(&self, up: &Update) -> Result<Vec<PlannedCall>> {
        let mut c = self.media_calls(&up.lang, up.icon.as_ref(), &up.screenshots)?;
        for call in &mut c {
            call.step = "submit".into();
            for (k, v) in [("appName", &up.changed.name), ("brief", &up.changed.short_description), ("desc", &up.changed.description), ("updateDesc", &up.changed.release_notes)] {
                if let Some(v) = v {
                    call.params.push((k.into(), v.clone()));
                }
            }
            call.params.push(("privacyUrl".into(), up.privacy_url.clone()));
        }
        Ok(c)
    }

    fn update_listing(&self, t: &dyn Transport, package: &str, up: &Update, done: &mut dyn crate::release::Progress) -> Submitted {
        let cur = self.fetch(t, package).map_err(at("check"))?;
        let name = up.changed.name.clone().or_else(|| str_of(&cur["packageInfo"]["appName"])).ok_or_else(|| ("check".to_string(), StoreError::api("no_name", "dev/query: no appName")))?;
        let mut info = json!({"appName": name, "packageName": package, "privacyUrl": up.privacy_url});
        for (k, v) in [("brief", &up.changed.short_description), ("desc", &up.changed.description), ("updateDesc", &up.changed.release_notes)] {
            if let Some(v) = v {
                info[k] = json!(v);
            }
        }
        self.push_info(t, info, up.icon.as_ref(), &up.screenshots).map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(None)
    }

    /// No call checks credentials alone; the certificate was parsed in `new`.
    fn verify(&self, _t: &dyn Transport) -> Result<Verified> {
        Ok(Verified::LocalOnly)
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        if input.privacy_url.as_deref().map(str::trim).unwrap_or("").is_empty() {
            return Err(StoreError::new(ErrorKind::Local, "Xiaomi needs the app's privacy policy URL with every version"));
        }
        if input.notes.trim().is_empty() {
            return Err(StoreError::new(ErrorKind::Local, "Xiaomi needs release notes (updateDesc) for an update"));
        }
        let mut c = PlannedCall::new("submit", "POST", format!("{API}/dev/push"))
            .param("synchroType", "1 (update package)")
            .param("packageName", &info.package)
            .param("updateDesc", &input.notes)
            .param("privacyUrl", input.privacy_url.as_deref().unwrap_or(""))
            .file(info);
        if let Some(at) = input.release_at {
            c = c.param("onlineTime", crate::release::china_time(at));
        }
        let ri = input.review_info.normalized();
        if !ri.is_empty() {
            if ri.has_account() {
                c = c.param("testAccount", format!("{} ({})", ri.account, if ri.is_sms() { "sms" } else { "password" }));
            }
            if let Some(notes) = ri.notes_text(500) {
                c = c.param("auditNotes", notes);
            }
        }
        if let Some(i) = &input.icon {
            c = c.param("icon", i.display());
        }
        for (idx, sc) in input.screenshots.iter().take(5).enumerate() {
            c = c.param(&format!("screenshot_{}", idx + 1), sc.display());
        }
        Ok(vec![c])
    }

    /// Xiaomi has one call: `/dev/push` uploads and submits at once.
    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        // The current name, and whether an update is allowed now.
        let cur = self.query(t, &info.package, None).map_err(at("check"))?;
        if cur.status == Some(Status::Unknown) {
            return Err(("check".into(), StoreError::api("update_blocked", "Xiaomi does not allow updates now. Check the store console.")));
        }
        let app_name = cur.app_name.unwrap_or_else(|| info.app_name.clone().unwrap_or_default());
        let data = push_data(&self.v["email"], &app_name, info, input).to_string();
        let local = |e: String| ("submit".to_string(), StoreError::new(ErrorKind::Local, e));
        let mut items: Vec<(String, String)> = vec![
            ("RequestData".into(), md5_hex(&data)),
            ("apk".into(), md5_file(std::path::Path::new(&info.path)).map_err(local)?),
        ];
        let mut parts = vec![Part::text("RequestData", data.clone())];
        parts.push(Part::file("apk", std::path::Path::new(&info.path), "application/vnd.android.package-archive"));
        if let Some(icon) = &input.icon {
            items.push(("icon".into(), md5_file(icon).map_err(local)?));
            parts.push(Part::file("icon", icon, mime_for(icon)));
        }
        for (idx, sc) in input.screenshots.iter().take(5).enumerate() {
            let field = format!("screenshot_{}", idx + 1);
            items.push((field.clone(), md5_file(sc).map_err(local)?));
            parts.push(Part::file(&field, sc, mime_for(sc)));
        }
        let sig_refs: Vec<(&str, String)> = items.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
        let sig = encrypt_sig(&sig_refs, &self.v["private_key"], &self.key).map_err(local)?;
        parts.insert(1, Part::text("SIG", sig));
        let req = Request::post(format!("{API}/dev/push")).multipart(parts);
        let r = send(t, &req).map_err(at("submit"))?;
        let j = json_of(&r, "dev/push").map_err(at("submit"))?;
        if r.status != 200 || j["result"].as_i64() != Some(0) {
            let msg = j["message"].as_str().unwrap_or("");
            let code = str_of(&j["result"]).unwrap_or_else(|| r.status.to_string());
            return Err(("submit".into(), StoreError::api(code, format!("dev/push: {msg}"))));
        }
        done.complete("submit")?;
        Ok(None)
    }

    fn media_calls(
        &self,
        _lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<Vec<PlannedCall>> {
        let mut c = PlannedCall::new("sync_media", "POST", format!("{API}/dev/push"))
            .param("synchroType", "2 (内容更新，提交后直接进入小米审核)");
        if let Some(ic) = icon {
            c = c.param("icon", format!("{} ({}×{})", ic.name, ic.width, ic.height));
        }
        for (idx, sc) in screenshots.iter().take(5).enumerate() {
            c = c.param(
                &format!("screenshot_{}", idx + 1),
                format!("{} ({}×{})", sc.name, sc.width, sc.height),
            );
        }
        Ok(vec![c])
    }

    fn put_media(
        &self,
        t: &dyn Transport,
        package: &str,
        _lang: &str,
        icon: Option<&crate::metadata::MediaFile>,
        screenshots: &[crate::metadata::MediaFile],
    ) -> Result<()> {
        if icon.is_none() && screenshots.is_empty() {
            return Ok(());
        }
        let cur = self.query(t, package, None)?;
        if cur.status == Some(Status::Unknown) {
            return Err(StoreError::api(
                "update_blocked",
                "小米暂不允许更新应用资料，请在商店后台核实",
            ));
        }
        let app_name = cur.app_name.unwrap_or_else(|| package.to_string());
        self.push_info(t, json!({"appName": app_name, "packageName": package}), icon, screenshots)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let j = self.fetch(t, package)?;
        let info = &j["packageInfo"];
        let (raw, status) = match j["updateVersion"].as_bool() {
            Some(false) => ("UPDATE_BLOCKED".to_string(), Some(Status::Unknown)),
            Some(true) => ("允许提交更新".to_string(), None),
            None => return Err(StoreError::api("invalid_response", "Missing updateVersion in Xiaomi response")),
        };
        Ok(RemoteState {
            app_name: str_of(&info["appName"]),
            version_name: str_of(&info["versionName"]),
            version_code: int_of(&info["versionCode"]),
            status,
            raw_status: raw,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::MockTransport;
    use rsa::RsaPrivateKey;

    #[test]
    fn sig_round_trips() {
        let mut rng = rand::thread_rng();
        let sk = RsaPrivateKey::new(&mut rng, 1024).unwrap();
        let pk = RsaPublicKey::from(&sk);
        let long_key = "k".repeat(300); // forces several chunks
        let hexed = encrypt_sig(&[("RequestData", md5_hex("{}"))], &long_key, &pk).unwrap();
        let bytes = hex::decode(hexed).unwrap();
        let mut plain = vec![];
        for c in bytes.chunks(128) {
            plain.extend(sk.decrypt(Pkcs1v15Encrypt, c).unwrap());
        }
        let v: Value = serde_json::from_slice(&plain).unwrap();
        assert_eq!(v["password"], long_key);
        assert_eq!(v["sig"][0]["name"], "RequestData");
        assert_eq!(v["sig"][0]["hash"], md5_hex("{}"));
    }

    #[test]
    fn test_cert_parses() {
        let pem = include_bytes!("../../tests/fixtures/test-cert.pem");
        assert!(load_cert(pem).is_ok());
        let der = include_bytes!("../../tests/fixtures/test-cert.der");
        assert!(load_cert(der).is_ok());
    }

    #[test]
    fn an_update_lock_is_not_a_review_outcome() {
        let cert = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-cert.pem");
        let vault = testutil::vault(
            "xiaomi",
            &[
                ("email", "dev@example.com"),
                ("private_key", "pk-secret"),
                ("cert_file", cert),
            ],
        );
        let t = MockTransport::new(|req| {
            assert!(req.param("SIG").is_some_and(|s| !s.contains("pk-secret")));
            MockTransport::ok(
                r#"{"result":0,"updateVersion":false,"packageInfo":{"appName":"示例","versionName":"1.8.0","versionCode":180}}"#,
            )
        });
        let s = query(&vault, &t, "xiaomi", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::Unknown));
        assert_eq!(s.raw_status, "UPDATE_BLOCKED");
        assert_eq!(s.version_code, Some(180));
        let missing = MockTransport::new(|_| MockTransport::ok(
            r#"{"result":0,"packageInfo":{"versionCode":180}}"#,
        ));
        assert!(query(&vault, &missing, "xiaomi", "com.example.app").is_err());
    }

    #[test]
    fn missing_cert_is_local_error() {
        let vault = testutil::vault(
            "xiaomi",
            &[
                ("email", "dev@example.com"),
                ("private_key", "pk-secret"),
                ("cert_file", "/nope.cer"),
            ],
        );
        let t = MockTransport::new(|_| MockTransport::ok("{}"));
        let e = verify(&vault, &t, "xiaomi").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Local);
    }

    #[test]
    fn push_sends_signed_package_once() {
        let cert = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/test-cert.pem");
        let vault = testutil::vault("xiaomi", &[("email", "dev@example.com"), ("private_key", "pk-secret"), ("cert_file", cert)]);
        let info = testutil::package("mi.apk", "com.example.app", 190);
        let mut input = testutil::input("xiaomi", "修复问题");
        assert!(release_calls(&vault, "xiaomi", &info, &input).is_err(), "privacy URL required");
        input.privacy_url = Some("https://example.com/privacy".into());
        assert_eq!(release_calls(&vault, "xiaomi", &info, &input).unwrap().len(), 1);
        let t = MockTransport::new(|req| {
            if req.url.ends_with("/dev/query") {
                MockTransport::ok(r#"{"result":0,"updateVersion":true,"packageInfo":{"appName":"示例","versionCode":180}}"#)
            } else {
                assert!(req.param("SIG").is_some_and(|s| !s.contains("pk-secret")));
                let data: Value = serde_json::from_str(req.param("RequestData").unwrap()).unwrap();
                assert_eq!(data["synchroType"], 1);
                assert_eq!(data["appInfo"]["appName"], "示例");
                assert_eq!(data["appInfo"]["updateDesc"], "修复问题");
                MockTransport::ok(r#"{"result":0,"message":"ok"}"#)
            }
        });
        let mut done = vec![];
        release(&vault, &t, "xiaomi", &info, &input, &mut done).unwrap();
        t.lose_final_reply(|wire,progress|release(&vault, wire, "xiaomi", &info, &input, progress));
        assert_eq!(done, ["submit"]);
        assert_eq!(t.requests.lock().unwrap().iter().filter(|r| r.url.ends_with("/dev/push")).count(), 1);
    }
}
