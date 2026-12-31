//! Vendor Push Service credentials, config export & single-device test sender.
//!
//! Stores per-app push credentials encrypted in the local `Vault` under
//! `push.<app_id>.<channel>`, exports ready-to-use `.env` and Huawei AGC
//! "Other Android Push" aggregation JSON, and sends single-device test
//! notifications directly through each vendor's official REST API.

use std::collections::BTreeMap;

use md5::{Digest as Md5Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Sha256;

use crate::adapters::jwt::{es256, read_key_file, rs256};
use crate::adapters::sign::{unix_millis, unix_secs};
use crate::creds::{FieldKind, Values, Vault};
use crate::http::{Request, Transport};

#[derive(Debug, Clone, Serialize)]
pub struct PushField {
    pub key: &'static str,
    pub label_zh: &'static str,
    pub label_en: &'static str,
    pub placeholder: &'static str,
    pub kind: FieldKind,
    pub optional: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelSpec {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub platform: &'static str,
    pub console_url: &'static str,
    pub supports_test_push: bool,
    pub supports_validation: bool,
    pub fields: Vec<PushField>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelStatus {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub platform: &'static str,
    pub configured: bool,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TestPushRequest {
    #[serde(skip_serializing)]
    pub token: String,
    pub title: String,
    pub body: String,
    /// Optional dry-run / validate-only flag (Huawei / FCM).
    #[serde(default)]
    pub validate_only: bool,
    /// Optional click intent / deep link URL.
    #[serde(default)]
    pub click_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestPushResult {
    pub ok: bool,
    pub channel: String,
    pub status: u16,
    pub message_id: Option<String>,
    pub detail: String,
}

fn f(
    key: &'static str,
    label_zh: &'static str,
    label_en: &'static str,
    placeholder: &'static str,
    kind: FieldKind,
    optional: bool,
) -> PushField {
    PushField {
        key,
        label_zh,
        label_en,
        placeholder,
        kind,
        optional,
    }
}

fn store_console(store_id: &str) -> &'static str {
    crate::creds::set_for_store(store_id)
        .and_then(crate::creds::set)
        .map(|s| s.console_url)
        .unwrap_or("")
}

/// Every supported vendor push channel.
pub fn channels() -> Vec<ChannelSpec> {
    const AGC: &str = "https://developer.huawei.com/consumer/cn/service/josp/agc/index.html";
    vec![
        ChannelSpec {
            id: "huawei",
            supports_validation: true,
            name_zh: "华为推送 (Android)",
            name_en: "Huawei Push Kit (Android)",
            platform: "android",
            console_url: AGC,
            supports_test_push: true,
            fields: vec![
                f("app_id", "App ID", "App ID", "104000001", FieldKind::Text, false),
                f("client_id", "Client ID (OAuth 2.0)", "Client ID (OAuth 2.0)", "104000001", FieldKind::Text, false),
                f("client_secret", "Client Secret", "Client Secret", "", FieldKind::Secret, false),
            ],
        },
        ChannelSpec {
            id: "huawei_harmony",
            supports_validation: false,
            name_zh: "华为鸿蒙推送 (Push Kit v3)",
            name_en: "Huawei HarmonyOS Push (v3)",
            platform: "harmony",
            console_url: AGC,
            supports_test_push: true,
            fields: vec![
                f(
                    "service_account_json",
                    "服务账号密钥 JSON（AGC 项目设置 → 服务账号密钥）",
                    "Service Account JSON (AGC Project Settings)",
                    "粘贴 JSON 内容或填写本地 .json 路径",
                    FieldKind::File,
                    false,
                ),
            ],
        },
        ChannelSpec {
            id: "honor",
            supports_validation: false,
            name_zh: "荣耀推送 (Honor Push)",
            name_en: "Honor Push",
            platform: "android",
            console_url: store_console("honor"),
            supports_test_push: true,
            fields: vec![
                f("app_id", "App ID", "App ID", "104000001", FieldKind::Text, false),
                f("client_id", "Client ID", "Client ID", "", FieldKind::Text, false),
                f("client_secret", "Client Secret", "Client Secret", "", FieldKind::Secret, false),
            ],
        },
        ChannelSpec {
            id: "xiaomi",
            supports_validation: false,
            name_zh: "小米推送 (MiPush)",
            name_en: "Xiaomi MiPush",
            platform: "android",
            console_url: "https://admin.xmpush.xiaomi.com/",
            supports_test_push: true,
            fields: vec![
                f("app_id", "AppID", "AppID", "28823037615...", FieldKind::Text, false),
                f("app_key", "AppKey", "AppKey", "", FieldKind::Text, true),
                f("app_secret", "AppSecret", "AppSecret", "", FieldKind::Secret, false),
                f("package_name", "包名 (可选，默认取当前应用)", "Package Name (optional)", "com.example.app", FieldKind::Text, true),
            ],
        },
        ChannelSpec {
            id: "oppo",
            supports_validation: false,
            name_zh: "OPPO 推送 (OPush)",
            name_en: "OPPO Push",
            platform: "android",
            console_url: "https://push.oppo.com/",
            supports_test_push: true,
            fields: vec![
                f("app_id", "AppId", "AppId", "", FieldKind::Text, true),
                f("app_key", "AppKey", "AppKey", "", FieldKind::Text, false),
                f("app_secret", "AppSecret（客户端/聚合用）", "AppSecret (client/AGC)", "", FieldKind::Secret, true),
                f("master_secret", "MasterSecret（服务端发推送）", "MasterSecret (server API)", "", FieldKind::Secret, false),
            ],
        },
        ChannelSpec {
            id: "vivo",
            supports_validation: false,
            name_zh: "vivo 推送 (VPush)",
            name_en: "vivo Push",
            platform: "android",
            console_url: store_console("vivo"),
            supports_test_push: true,
            fields: vec![
                f("app_id", "AppId", "AppId", "", FieldKind::Text, false),
                f("app_key", "AppKey", "AppKey", "", FieldKind::Text, false),
                f("app_secret", "AppSecret", "AppSecret", "", FieldKind::Secret, false),
            ],
        },
        ChannelSpec {
            id: "meizu",
            supports_validation: false,
            name_zh: "魅族推送 (Flyme Push)",
            name_en: "Meizu Flyme Push",
            platform: "android",
            console_url: "https://open.flyme.cn/service?type=push",
            supports_test_push: true,
            fields: vec![
                f("app_id", "AppId", "AppId", "", FieldKind::Text, false),
                f("app_key", "AppKey（客户端用）", "AppKey (client)", "", FieldKind::Text, true),
                f("app_secret", "AppSecret（服务端发推送）", "AppSecret (server API)", "", FieldKind::Secret, false),
            ],
        },
        ChannelSpec {
            id: "fcm",
            supports_validation: true,
            name_zh: "Google FCM (HTTP v1)",
            name_en: "Google FCM (HTTP v1)",
            platform: "global",
            console_url: "https://console.firebase.google.com/",
            supports_test_push: true,
            fields: vec![
                f(
                    "service_account_json",
                    "Firebase 服务账号 JSON（Project Settings → Service accounts）",
                    "Firebase Service Account JSON",
                    "粘贴 JSON 内容或填写本地 .json 路径",
                    FieldKind::File,
                    false,
                ),
            ],
        },
        ChannelSpec {
            id: "apns",
            supports_validation: false,
            name_zh: "Apple APNs (iOS / macOS)",
            name_en: "Apple APNs (iOS / macOS)",
            platform: "ios",
            console_url: "https://developer.apple.com/account/resources/authkeys/list",
            supports_test_push: true,
            fields: vec![
                f("team_id", "Team ID", "Team ID", "A1B2C3D4E5", FieldKind::Text, false),
                f("key_id", "Key ID (.p8)", "Key ID (.p8)", "2X9R4HXF34", FieldKind::Text, false),
                f("bundle_id", "Bundle ID (apns-topic)", "Bundle ID (apns-topic)", "com.example.app", FieldKind::Text, false),
                f("key_file", "APNs 私钥 (.p8 内容或路径)", "APNs Auth Key (.p8)", "粘贴 .p8 文本或文件路径", FieldKind::File, false),
                f("environment", "环境 (production / sandbox)", "Environment (production / sandbox)", "production", FieldKind::Text, true),
            ],
        },
    ]
}

pub fn find_channel(id: &str) -> Option<ChannelSpec> {
    channels().into_iter().find(|c| c.id == id)
}

pub fn vault_key(app_id: &str, channel_id: &str) -> String {
    format!("push.{app_id}.{channel_id}")
}

pub fn statuses(vault: &dyn Vault, app_id: &str) -> Vec<ChannelStatus> {
    channels()
        .into_iter()
        .map(|spec| {
            let key = vault_key(app_id, spec.id);
            let saved = vault.load(&key).ok().flatten().unwrap_or_default();
            let missing: Vec<String> = spec
                .fields
                .iter()
                .filter(|f| !f.optional)
                .filter(|f| saved.get(f.key).map(|v| v.trim().is_empty()).unwrap_or(true))
                .map(|f| f.key.to_string())
                .collect();
            ChannelStatus {
                id: spec.id,
                name_zh: spec.name_zh,
                name_en: spec.name_en,
                platform: spec.platform,
                configured: missing.is_empty(),
                missing,
            }
        })
        .collect()
}

/// Returns non-secret values for editing; secret/file fields are returned as
/// `"__SET__"` when saved so the UI can indicate presence without revealing secrets.
pub fn public_values(vault: &dyn Vault, app_id: &str, channel_id: &str) -> Values {
    let Some(spec) = find_channel(channel_id) else {
        return Values::new();
    };
    let saved = vault
        .load(&vault_key(app_id, channel_id))
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut out = Values::new();
    for field in spec.fields {
        if let Some(val) = saved.get(field.key) {
            let t = val.trim();
            if t.is_empty() {
                continue;
            }
            match field.kind {
                FieldKind::Text => {
                    out.insert(field.key.to_string(), t.to_string());
                }
                FieldKind::Secret | FieldKind::File => {
                    out.insert(field.key.to_string(), "__SET__".to_string());
                }
            }
        }
    }
    out
}

/// Save push channel credentials, preserving existing secret/file values when
/// left blank on edit.
pub fn save(
    vault: &dyn Vault,
    app_id: &str,
    channel_id: &str,
    incoming: &Values,
) -> Result<(), String> {
    let spec = find_channel(channel_id).ok_or_else(|| format!("unknown push channel: {channel_id}"))?;
    let key = vault_key(app_id, channel_id);
    let existing = vault.load(&key).ok().flatten().unwrap_or_default();
    let mut merged = BTreeMap::new();
    for field in &spec.fields {
        let val = incoming.get(field.key).map(|s| s.trim()).unwrap_or("");
        if val.is_empty() || val == "__SET__" {
            if let Some(prev) = existing.get(field.key).filter(|s| !s.trim().is_empty()) {
                merged.insert(field.key.to_string(), prev.clone());
            }
        } else {
            merged.insert(field.key.to_string(), val.to_string());
        }
    }
    let missing: Vec<&str> = spec
        .fields
        .iter()
        .filter(|f| !f.optional)
        .filter(|f| merged.get(f.key).map(|v| v.trim().is_empty()).unwrap_or(true))
        .map(|f| f.key)
        .collect();
    if !missing.is_empty() {
        return Err(format!("缺少必填字段: {}", missing.join(", ")));
    }
    vault.save(&key, &merged)
}

pub fn delete(vault: &dyn Vault, app_id: &str, channel_id: &str) -> Result<(), String> {
    vault.delete(&vault_key(app_id, channel_id))
}

/// Export all configured push credentials for an app as a `.env` file snippet.
pub fn export_env(vault: &dyn Vault, app_id: &str) -> String {
    let mut lines = vec![
        "# Generated by AppRecch Push Service — keep secret, never commit to git".to_string(),
    ];
    for spec in channels() {
        let Some(vals) = vault.load(&vault_key(app_id, spec.id)).ok().flatten() else {
            continue;
        };
        if vals.is_empty() {
            continue;
        }
        lines.push(String::new());
        lines.push(format!("# {}", spec.name_en));
        let prefix = spec.id.to_ascii_uppercase();
        for field in &spec.fields {
            if let Some(v) = vals.get(field.key).map(|s| s.trim()).filter(|s| !s.is_empty()) {
                let env_key = format!("PUSH_{prefix}_{}", field.key.to_ascii_uppercase());
                let escaped = if v.contains('\n') || v.contains(' ') || v.contains('"') {
                    serde_json::to_string(v).unwrap_or_else(|_| format!("\"{v}\""))
                } else {
                    v.to_string()
                };
                lines.push(format!("{env_key}={escaped}"));
            }
        }
    }
    lines.join("\n") + "\n"
}

/// Export Huawei AGC "Other Android Push" aggregation JSON (`xiaomi`, `oppo`, `vivo`, `honor`).
pub fn export_huawei_agc_json(vault: &dyn Vault, app_id: &str) -> String {
    let mut root = serde_json::Map::new();
    let load = |ch: &str| vault.load(&vault_key(app_id, ch)).ok().flatten();

    if let Some(v) = load("xiaomi") {
        let mut o = serde_json::Map::new();
        if let Some(x) = v.get("app_id").filter(|s| !s.is_empty()) {
            o.insert("appId".into(), json!(x));
        }
        if let Some(x) = v.get("app_secret").filter(|s| !s.is_empty()) {
            o.insert("appSecret".into(), json!(x));
        }
        if !o.is_empty() {
            root.insert("xiaomi".into(), Value::Object(o));
        }
    }
    if let Some(v) = load("oppo") {
        let mut o = serde_json::Map::new();
        if let Some(x) = v.get("app_key").filter(|s| !s.is_empty()) {
            o.insert("appKey".into(), json!(x));
        }
        if let Some(x) = v
            .get("app_secret")
            .or_else(|| v.get("master_secret"))
            .filter(|s| !s.is_empty())
        {
            o.insert("appSecret".into(), json!(x));
        }
        if !o.is_empty() {
            root.insert("oppo".into(), Value::Object(o));
        }
    }
    if let Some(v) = load("vivo") {
        let mut o = serde_json::Map::new();
        if let Some(x) = v.get("app_id").filter(|s| !s.is_empty()) {
            o.insert("appId".into(), json!(x));
        }
        if let Some(x) = v.get("app_key").filter(|s| !s.is_empty()) {
            o.insert("appKey".into(), json!(x));
        }
        if let Some(x) = v.get("app_secret").filter(|s| !s.is_empty()) {
            o.insert("appSecret".into(), json!(x));
        }
        if !o.is_empty() {
            root.insert("vivo".into(), Value::Object(o));
        }
    }
    if let Some(v) = load("honor") {
        let mut o = serde_json::Map::new();
        if let Some(x) = v.get("client_id").filter(|s| !s.is_empty()) {
            o.insert("clientId".into(), json!(x));
        }
        if let Some(x) = v.get("client_secret").filter(|s| !s.is_empty()) {
            o.insert("clientSecret".into(), json!(x));
        }
        if !o.is_empty() {
            root.insert("honor".into(), Value::Object(o));
        }
    }
    serde_json::to_string_pretty(&Value::Object(root)).unwrap_or_else(|_| "{}".into())
}

fn read_json_field(raw: &str, what: &str) -> Result<Value, String> {
    let content = read_key_file(raw, what).map_err(|e| e.detail)?;
    serde_json::from_str(&content).map_err(|e| format!("{what} JSON 解析失败: {e}"))
}

fn sha256_hex(s: &str) -> String {
    use sha2::Digest;
    hex::encode(Sha256::digest(s.as_bytes()))
}

fn md5_hex(s: &str) -> String {
    hex::encode(Md5::digest(s.as_bytes()))
}

/// Send a single-device test notification through the vendor's official REST API.
pub fn send_test(
    vault: &dyn Vault,
    t: &dyn Transport,
    app_id: &str,
    channel_id: &str,
    default_package: Option<&str>,
    req: &TestPushRequest,
) -> Result<TestPushResult, String> {
    if req.validate_only && !channels().iter().any(|c| c.id == channel_id && c.supports_validation) {
        return Err("Validation unavailable for this channel. Nothing sent.".into());
    }
    let token = req.token.trim();
    if token.is_empty() {
        return Err("请填写测试设备的 Push Token / RegId".into());
    }
    let title = if req.title.trim().is_empty() {
        "AppRecch 测试推送"
    } else {
        req.title.trim()
    };
    let body = if req.body.trim().is_empty() {
        "这是一条来自 AppRecch 的单设备连通性测试通知。"
    } else {
        req.body.trim()
    };
    let v = vault
        .load(&vault_key(app_id, channel_id))
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("尚未配置 {channel_id} 推送凭据"))?;

    let mut response = match channel_id {
        "huawei" => send_huawei_v1(t, &v, token, title, body, req.validate_only),
        "huawei_harmony" => send_huawei_v3(t, &v, token, title, body, req.validate_only),
        "honor" => send_honor(t, &v, token, title, body),
        "xiaomi" => send_xiaomi(t, &v, default_package, token, title, body),
        "oppo" => send_oppo(t, &v, token, title, body),
        "vivo" => send_vivo(t, &v, token, title, body),
        "meizu" => send_meizu(t, &v, token, title, body),
        "fcm" => send_fcm_v1(t, &v, token, title, body, req.validate_only),
        "apns" => send_apns(t, &v, token, title, body),
        _ => Err("Unsupported push channel".into()),
    }
    .map_err(|_| format!("Push request failed ({channel_id})"))?;
    // Provider bodies can echo device identifiers and credentials.
    response.detail = format!("HTTP {}", response.status);
    response.message_id = response
        .message_id
        .filter(|id| id.len() <= 256 && !id.contains(token) && !v.values().any(|x| !x.is_empty() && id.contains(x)));
    Ok(response)
}

fn send_huawei_v1(
    t: &dyn Transport,
    v: &Values,
    device_token: &str,
    title: &str,
    body: &str,
    validate_only: bool,
) -> Result<TestPushResult, String> {
    let app_id = v.get("app_id").map(String::as_str).unwrap_or("");
    let client_id = v.get("client_id").map(String::as_str).unwrap_or("");
    let client_secret = v.get("client_secret").map(String::as_str).unwrap_or("");
    let tr = t.send(
        &Request::post("https://oauth-login.cloud.huawei.com/oauth2/v3/token").form(vec![
            ("grant_type".into(), "client_credentials".into()),
            ("client_id".into(), client_id.into()),
            ("client_secret".into(), client_secret.into()),
        ]),
    )?;
    let tj = tr.json().ok_or_else(|| format!("华为获取 Token 失败 (HTTP {})", tr.status))?;
    let access_token = tj["access_token"]
        .as_str()
        .ok_or_else(|| format!("华为鉴权失败: {}", tr.text))?;
    let r = t.send(
        &Request::post(format!("https://push-api.cloud.huawei.com/v1/{app_id}/messages:send"))
            .header("Authorization", &format!("Bearer {access_token}"))
            .json(json!({
                "validate_only": validate_only,
                "message": {
                    "notification": { "title": title, "body": body },
                    "android": {
                        "notification": {
                            "title": title,
                            "body": body,
                            "click_action": { "type": 3 }
                        }
                    },
                    "token": [device_token]
                }
            })),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = r.status == 200 && j["code"].as_str() == Some("80000000");
    Ok(TestPushResult {
        ok,
        channel: "huawei".into(),
        status: r.status,
        message_id: j["requestId"].as_str().map(String::from),
        detail: j["msg"].as_str().map(String::from).unwrap_or(r.text),
    })
}

fn send_huawei_v3(
    t: &dyn Transport,
    v: &Values,
    device_token: &str,
    title: &str,
    body: &str,
    validate_only: bool,
) -> Result<TestPushResult, String> {
    let sa = read_json_field(
        v.get("service_account_json").map(String::as_str).unwrap_or(""),
        "华为鸿蒙服务账号 JSON",
    )?;
    let project_id = sa["project_id"]
        .as_str()
        .ok_or("服务账号 JSON 缺少 project_id")?;
    let sub_account = sa["sub_account"]
        .as_str()
        .or_else(|| sa["client_id"].as_str())
        .ok_or("服务账号 JSON 缺少 sub_account")?;
    let key_id = sa["key_id"].as_str().ok_or("服务账号 JSON 缺少 key_id")?;
    let private_key = sa["private_key"]
        .as_str()
        .ok_or("服务账号 JSON 缺少 private_key")?;
    let aud = sa["token_uri"]
        .as_str()
        .unwrap_or("https://oauth-login.cloud.huawei.com/oauth2/v3/token");
    let now = unix_secs();
    let jwt = rs256(
        json!({"kid": key_id}),
        &json!({
            "iss": sub_account,
            "iat": now,
            "exp": now + 3600,
            "aud": aud,
        }),
        private_key,
    )
    .map_err(|e| e.detail)?;
    let r = t.send(
        &Request::post(format!("https://push-api.cloud.huawei.com/v3/{project_id}/messages:send"))
            .header("Authorization", &format!("Bearer {jwt}"))
            .header("push-type", "0")
            .json(json!({
                "payload": {
                    "notification": {
                        "category": "MARKETING",
                        "title": title,
                        "body": body,
                        "clickAction": { "actionType": 0 }
                    }
                },
                "target": { "token": [device_token] },
                "pushOptions": {
                    "testMessage": true,
                    "biTag": if validate_only { "apprecch-validate" } else { "apprecch-test" }
                }
            })),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = r.status == 200 && j["code"].as_str() == Some("80000000");
    Ok(TestPushResult {
        ok,
        channel: "huawei_harmony".into(),
        status: r.status,
        message_id: j["requestId"].as_str().map(String::from),
        detail: j["msg"].as_str().map(String::from).unwrap_or(r.text),
    })
}

fn send_honor(
    t: &dyn Transport,
    v: &Values,
    device_token: &str,
    title: &str,
    body: &str,
) -> Result<TestPushResult, String> {
    let app_id = v.get("app_id").map(String::as_str).unwrap_or("");
    let client_id = v.get("client_id").map(String::as_str).unwrap_or("");
    let client_secret = v.get("client_secret").map(String::as_str).unwrap_or("");
    let tr = t.send(
        &Request::post("https://iam.developer.honor.com/auth/token").form(vec![
            ("grant_type".into(), "client_credentials".into()),
            ("client_id".into(), client_id.into()),
            ("client_secret".into(), client_secret.into()),
        ]),
    )?;
    let tj = tr.json().ok_or_else(|| format!("荣耀获取 Token 失败 (HTTP {})", tr.status))?;
    let access_token = tj["access_token"]
        .as_str()
        .ok_or_else(|| format!("荣耀鉴权失败: {}", tr.text))?;
    let r = t.send(
        &Request::post(format!("https://push-api.cloud.honor.com/api/v1/{app_id}/sendMessage"))
            .header("Authorization", &format!("Bearer {access_token}"))
            .header("timestamp", &unix_millis().to_string())
            .json(json!({
                "notification": { "title": title, "body": body },
                "android": {
                    "notification": {
                        "title": title,
                        "body": body,
                        "clickAction": { "type": 3 }
                    }
                },
                "token": [device_token]
            })),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = r.status == 200 && j["code"].as_i64() == Some(200);
    Ok(TestPushResult {
        ok,
        channel: "honor".into(),
        status: r.status,
        message_id: j["data"]["requestId"].as_str().map(String::from),
        detail: j["message"].as_str().map(String::from).unwrap_or(r.text),
    })
}

fn send_xiaomi(
    t: &dyn Transport,
    v: &Values,
    default_package: Option<&str>,
    reg_id: &str,
    title: &str,
    body: &str,
) -> Result<TestPushResult, String> {
    let secret = v.get("app_secret").map(String::as_str).unwrap_or("");
    let pkg = v
        .get("package_name")
        .map(String::as_str)
        .filter(|s| !s.trim().is_empty())
        .or(default_package)
        .unwrap_or("");
    let mut form = vec![
        ("registration_id".into(), reg_id.into()),
        ("title".into(), title.into()),
        ("description".into(), body.into()),
        ("pass_through".into(), "0".into()),
        ("notify_type".into(), "-1".into()),
    ];
    if !pkg.is_empty() {
        form.push(("restricted_package_name".into(), pkg.into()));
    }
    let r = t.send(
        &Request::post("https://api.xmpush.xiaomi.com/v3/message/regid")
            .header("Authorization", &format!("key={secret}"))
            .form(form),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = r.status == 200 && j["code"].as_i64() == Some(0);
    Ok(TestPushResult {
        ok,
        channel: "xiaomi".into(),
        status: r.status,
        message_id: j["data"]["id"].as_str().map(String::from),
        detail: j["description"]
            .as_str()
            .or_else(|| j["reason"].as_str())
            .map(String::from)
            .unwrap_or(r.text),
    })
}

fn send_oppo(
    t: &dyn Transport,
    v: &Values,
    reg_id: &str,
    title: &str,
    body: &str,
) -> Result<TestPushResult, String> {
    let app_key = v.get("app_key").map(String::as_str).unwrap_or("");
    let master_secret = v.get("master_secret").map(String::as_str).unwrap_or("");
    let ts = unix_millis().to_string();
    let sign = sha256_hex(&format!("{app_key}{ts}{master_secret}"));
    let tr = t.send(
        &Request::post("https://api.push.oppomobile.com/server/v1/auth").form(vec![
            ("app_key".into(), app_key.into()),
            ("sign".into(), sign),
            ("timestamp".into(), ts),
        ]),
    )?;
    let tj = tr.json().ok_or_else(|| format!("OPPO 鉴权失败 (HTTP {})", tr.status))?;
    let auth_token = tj["data"]["auth_token"]
        .as_str()
        .ok_or_else(|| format!("OPPO 鉴权失败: {}", tr.text))?;
    let message = json!({
        "target_type": 2,
        "target_value": reg_id,
        "notification": {
            "title": title,
            "content": body,
            "click_action_type": 0
        }
    })
    .to_string();
    let r = t.send(
        &Request::post("https://api.push.oppomobile.com/server/v1/message/notification/unicast")
            .header("auth_token", auth_token)
            .form(vec![("message".into(), message)]),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = r.status == 200 && j["code"].as_i64() == Some(0);
    Ok(TestPushResult {
        ok,
        channel: "oppo".into(),
        status: r.status,
        message_id: j["data"]["message_id"].as_str().map(String::from),
        detail: j["message"].as_str().map(String::from).unwrap_or(r.text),
    })
}

fn send_vivo(
    t: &dyn Transport,
    v: &Values,
    reg_id: &str,
    title: &str,
    body: &str,
) -> Result<TestPushResult, String> {
    let app_id = v.get("app_id").map(String::as_str).unwrap_or("");
    let app_key = v.get("app_key").map(String::as_str).unwrap_or("");
    let app_secret = v.get("app_secret").map(String::as_str).unwrap_or("");
    let ts = unix_millis();
    let sign = md5_hex(&format!("{app_id}{app_key}{ts}{app_secret}"));
    let tr = t.send(
        &Request::post("https://api-push.vivo.com.cn/message/auth").json(json!({
            "appId": app_id.parse::<i64>().unwrap_or(0),
            "appKey": app_key,
            "timestamp": ts,
            "sign": sign
        })),
    )?;
    let tj = tr.json().ok_or_else(|| format!("vivo 鉴权失败 (HTTP {})", tr.status))?;
    let auth_token = tj["authToken"]
        .as_str()
        .ok_or_else(|| format!("vivo 鉴权失败: {}", tr.text))?;
    let req_id = format!("apprecch-{ts}");
    let r = t.send(
        &Request::post("https://api-push.vivo.com.cn/message/send")
            .header("authToken", auth_token)
            .json(json!({
                "appId": app_id.parse::<i64>().unwrap_or(0),
                "regId": reg_id,
                "notifyType": 4,
                "title": title,
                "content": body,
                "skipType": 1,
                "requestId": req_id
            })),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = r.status == 200 && j["result"].as_i64() == Some(0);
    Ok(TestPushResult {
        ok,
        channel: "vivo".into(),
        status: r.status,
        message_id: j["taskId"].as_str().map(String::from),
        detail: j["desc"].as_str().map(String::from).unwrap_or(r.text),
    })
}

fn send_meizu(
    t: &dyn Transport,
    v: &Values,
    push_id: &str,
    title: &str,
    body: &str,
) -> Result<TestPushResult, String> {
    let app_id = v.get("app_id").map(String::as_str).unwrap_or("");
    let app_secret = v.get("app_secret").map(String::as_str).unwrap_or("");
    let message_json = json!({
        "noticeBarInfo": {
            "noticeBarType": 0,
            "title": title,
            "content": body
        }
    })
    .to_string();
    let mut params = vec![
        ("appId".to_string(), app_id.to_string()),
        ("messageJson".to_string(), message_json),
        ("pushIds".to_string(), push_id.to_string()),
    ];
    params.sort_by(|a, b| a.0.cmp(&b.0));
    let mut raw = String::new();
    for (k, val) in &params {
        raw.push_str(k);
        raw.push('=');
        raw.push_str(val);
    }
    raw.push_str(app_secret);
    params.push(("sign".into(), md5_hex(&raw)));
    let r = t.send(
        &Request::post("https://server-api-push.meizu.com/garcia/api/server/push/varnished/pushByPushId")
            .form(params),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = r.status == 200 && j["code"].as_str() == Some("200");
    Ok(TestPushResult {
        ok,
        channel: "meizu".into(),
        status: r.status,
        message_id: j["msgId"].as_str().map(String::from),
        detail: j["message"].as_str().map(String::from).unwrap_or(r.text),
    })
}

fn send_fcm_v1(
    t: &dyn Transport,
    v: &Values,
    device_token: &str,
    title: &str,
    body: &str,
    validate_only: bool,
) -> Result<TestPushResult, String> {
    let sa = read_json_field(
        v.get("service_account_json").map(String::as_str).unwrap_or(""),
        "Firebase 服务账号 JSON",
    )?;
    let project_id = sa["project_id"]
        .as_str()
        .ok_or("Firebase JSON 缺少 project_id")?;
    let client_email = sa["client_email"]
        .as_str()
        .ok_or("Firebase JSON 缺少 client_email")?;
    let private_key = sa["private_key"]
        .as_str()
        .ok_or("Firebase JSON 缺少 private_key")?;
    let token_uri = sa["token_uri"]
        .as_str()
        .unwrap_or("https://oauth2.googleapis.com/token");
    let now = unix_secs();
    let assertion = rs256(
        json!({}),
        &json!({
            "iss": client_email,
            "scope": "https://www.googleapis.com/auth/firebase.messaging",
            "aud": token_uri,
            "iat": now,
            "exp": now + 3600,
        }),
        private_key,
    )
    .map_err(|e| e.detail)?;
    let tr = t.send(
        &Request::post(token_uri).form(vec![
            ("grant_type".into(), "urn:ietf:params:oauth:grant-type:jwt-bearer".into()),
            ("assertion".into(), assertion),
        ]),
    )?;
    let tj = tr.json().ok_or_else(|| format!("FCM 获取 OAuth Token 失败 (HTTP {})", tr.status))?;
    let access_token = tj["access_token"]
        .as_str()
        .ok_or_else(|| format!("FCM 鉴权失败: {}", tr.text))?;
    let r = t.send(
        &Request::post(format!("https://fcm.googleapis.com/v1/projects/{project_id}/messages:send"))
            .header("Authorization", &format!("Bearer {access_token}"))
            .json(json!({
                "validate_only": validate_only,
                "message": {
                    "token": device_token,
                    "notification": { "title": title, "body": body }
                }
            })),
    )?;
    let j = r.json().unwrap_or(Value::Null);
    let ok = (200..300).contains(&r.status) && j["name"].as_str().is_some();
    Ok(TestPushResult {
        ok,
        channel: "fcm".into(),
        status: r.status,
        message_id: j["name"].as_str().map(String::from),
        detail: if ok {
            "FCM 发送成功".into()
        } else {
            j["error"]["message"].as_str().map(String::from).unwrap_or(r.text)
        },
    })
}

fn send_apns(
    t: &dyn Transport,
    v: &Values,
    device_token: &str,
    title: &str,
    body: &str,
) -> Result<TestPushResult, String> {
    let team_id = v.get("team_id").map(String::as_str).unwrap_or("");
    let key_id = v.get("key_id").map(String::as_str).unwrap_or("");
    let bundle_id = v.get("bundle_id").map(String::as_str).unwrap_or("");
    let key_raw = v.get("key_file").map(String::as_str).unwrap_or("");
    let env = v.get("environment").map(String::as_str).unwrap_or("production");
    let pem = read_key_file(key_raw, "APNs .p8 私钥").map_err(|e| e.detail)?;
    let jwt = es256(
        json!({"kid": key_id}),
        &json!({ "iss": team_id, "iat": unix_secs() }),
        &pem,
    )
    .map_err(|e| e.detail)?;
    let host = if env.eq_ignore_ascii_case("sandbox") {
        "https://api.sandbox.push.apple.com"
    } else {
        "https://api.push.apple.com"
    };
    let req = Request::post(format!("{host}/3/device/{device_token}"))
        .header("authorization", &format!("bearer {jwt}"))
        .header("apns-topic", bundle_id)
        .header("apns-push-type", "alert")
        .json(json!({
            "aps": {
                "alert": { "title": title, "body": body },
                "sound": "default"
            }
        }));
    match t.send(&req) {
        Ok(r) => {
            let ok = r.status == 200;
            let apns_id = r
                .headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("apns-id"))
                .map(|(_, v)| v.clone());
            Ok(TestPushResult {
                ok,
                channel: "apns".into(),
                status: r.status,
                message_id: apns_id,
                detail: if ok {
                    "APNs 发送成功".into()
                } else {
                    r.text
                },
            })
        }
        Err(e) => Err(format!(
            "APNs 请求失败（Apple APNs 仅支持 HTTP/2 协议，若当前环境走 HTTP/1.1 失败，可导出 .env 后使用 curl --http2 测试）：{e}"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;
    use crate::http::MockTransport;

    #[test]
    fn push_consoles_use_public_https_pages_without_app_data() {
        for channel in channels() {
            let url = url::Url::parse(channel.console_url).unwrap();
            assert_eq!(url.scheme(), "https");
            assert!(url.host_str().is_some() && url.username().is_empty() && url.password().is_none());
            assert!(url.query().is_none() || url.query() == Some("type=push"));
        }
        assert_eq!(find_channel("oppo").unwrap().console_url, "https://push.oppo.com/");
        assert!(find_channel("fcm").unwrap().console_url.contains("console.firebase.google.com"));
        assert!(find_channel("apns").unwrap().console_url.contains("/resources/authkeys/"));
    }

    #[test]
    fn save_export_env_and_agc_json() {
        let v = MemoryVault::default();
        let mut mi = Values::new();
        mi.insert("app_id".into(), "28823037".into());
        mi.insert("app_secret".into(), "mi-secret-1".into());
        save(&v, "app1", "xiaomi", &mi).unwrap();

        let mut honor = Values::new();
        honor.insert("app_id".into(), "10401".into());
        honor.insert("client_id".into(), "cid-1".into());
        honor.insert("client_secret".into(), "h-secret".into());
        save(&v, "app1", "honor", &honor).unwrap();

        let pub_mi = public_values(&v, "app1", "xiaomi");
        assert_eq!(pub_mi.get("app_id").map(String::as_str), Some("28823037"));
        assert_eq!(pub_mi.get("app_secret").map(String::as_str), Some("__SET__"));

        let mut mi2 = Values::new();
        mi2.insert("app_id".into(), "28823037".into());
        mi2.insert("app_secret".into(), "".into());
        save(&v, "app1", "xiaomi", &mi2).unwrap();
        let saved_mi = v.load(&vault_key("app1", "xiaomi")).unwrap().unwrap();
        assert_eq!(saved_mi.get("app_secret").map(String::as_str), Some("mi-secret-1"));

        let env = export_env(&v, "app1");
        assert!(env.contains("PUSH_XIAOMI_APP_ID=28823037"));
        assert!(env.contains("PUSH_XIAOMI_APP_SECRET=mi-secret-1"));
        assert!(env.contains("PUSH_HONOR_CLIENT_ID=cid-1"));

        let agc: Value = serde_json::from_str(&export_huawei_agc_json(&v, "app1")).unwrap();
        assert_eq!(agc["xiaomi"]["appId"], "28823037");
        assert_eq!(agc["xiaomi"]["appSecret"], "mi-secret-1");
        assert_eq!(agc["honor"]["clientId"], "cid-1");
    }

    #[test]
    fn test_push_xiaomi() {
        let v = MemoryVault::default();
        let mut mi = Values::new();
        mi.insert("app_id".into(), "28823037".into());
        mi.insert("app_secret".into(), "mi-secret".into());
        save(&v, "app1", "xiaomi", &mi).unwrap();

        let t = MockTransport::new(|req| {
            assert!(req.url.contains("api.xmpush.xiaomi.com/v3/message/regid"));
            assert!(req.headers.iter().any(|(k, val)| k == "Authorization" && val == "key=mi-secret"));
            MockTransport::ok(r#"{"result":"ok","code":0,"data":{"id":"scm123"},"description":"成功"}"#)
        });
        let res = send_test(
            &v,
            &t,
            "app1",
            "xiaomi",
            Some("com.example.app"),
            &TestPushRequest {
                token: "reg-1".into(),
                title: "Hello".into(),
                body: "World".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(res.ok);
        assert_eq!(res.message_id.as_deref(), Some("scm123"));
    }

    #[test]
    fn validation_refuses_unsupported_channels_without_io() {
        let t = MockTransport::new(|_| panic!("validation must not send"));
        let req = TestPushRequest {
            token: "opaque-device-marker".into(),
            title: "demo".into(),
            body: "test".into(),
            validate_only: true,
            click_url: None,
        };
        assert!(!serde_json::to_string(&req).unwrap().contains("opaque-device-marker"));
        for store in [
            "honor",
            "huawei_harmony",
            "xiaomi",
            "oppo",
            "vivo",
            "meizu",
            "apns",
            "unknown",
        ] {
            let err = send_test(&MemoryVault::default(), &t, "demo", store, None, &req).unwrap_err();
            assert!(err.contains("Nothing sent"));
        }
        assert!(t.requests.lock().unwrap().is_empty());
    }
}
