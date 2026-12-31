//! The device policy is shared by the desktop, CLI and MCP. It never contains URLs.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Policy {
    pub offline: bool,
    pub updates: bool,
    pub refresh: bool,
    pub links: bool,
    pub cloud: bool,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            offline: false,
            updates: true,
            refresh: true,
            links: true,
            cloud: true,
        }
    }
}
fn load(root: &Path) -> Policy {
    let path = root.join("network.json");
    if !path.is_symlink() {
        match std::fs::read(path) {
            Ok(data) => {
                if let Ok(p) = serde_json::from_slice(&data) {
                    return p;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Policy::default(),
            _ => {}
        }
    }
    Policy {
        offline: true,
        ..Policy::default()
    }
}
pub fn current() -> Policy {
    load(&crate::clients::root())
}
pub fn save(p: Policy) -> Result<(), String> {
    crate::private::write(
        &crate::clients::root().join("network.json"),
        &serde_json::to_vec(&p).map_err(|e| e.to_string())?,
    )
}
impl Policy {
    pub fn allow(self, allowed: bool) -> Result<(), String> {
        if self.offline {
            return Err("network_offline".into());
        }
        if !allowed {
            return Err("network_disabled".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_corrupt_and_explicit_policy() {
        let d = tempfile::tempdir().unwrap();
        assert!(load(d.path()).allow(true).is_ok());
        let f = d.path().join("network.json");
        std::fs::write(&f, b"{").unwrap();
        assert!(load(d.path()).allow(true).is_err());
        for offline in [true, false] {
            let p = Policy {
                offline,
                links: false,
                cloud: false,
                ..Policy::default()
            };
            std::fs::write(&f, serde_json::to_vec(&p).unwrap()).unwrap();
            let p = load(d.path());
            assert!(p.allow(p.links).is_err() && p.allow(p.cloud).is_err());
            assert_eq!(p.allow(p.refresh).is_err(), offline);
        }
    }
}

/// A short, in-memory history of HTTP results. Only constant service labels
/// are permitted, including for temporary upload URLs and custom endpoints.
#[derive(Clone, Serialize)]
pub struct Activity {
    pub at: u64,
    pub service: &'static str,
    pub method: &'static str,
    pub status: Option<u16>,
}

fn service(url: &str) -> &'static str {
    match url
        .strip_prefix("https://")
        .and_then(|s| s.split('/').next())
    {
        Some("api.appstoreconnect.apple.com") => "Apple",
        Some("androidpublisher.googleapis.com" | "oauth2.googleapis.com") => "Google",
        Some("manage.devcenter.microsoft.com" | "login.microsoftonline.com") => "Microsoft",
        Some("connect-api.cloud.huawei.com") => "Huawei",
        Some("developer.meizu.com") => "Meizu",
        Some("devapi.samsungapps.com") => "Samsung",
        Some("p.open.qq.com") => "Tencent",
        Some("developer-api.vivo.com.cn") => "vivo",
        Some("api.developer.xiaomi.com") => "Xiaomi",
        Some("developer.amazon.com" | "api.amazon.com") => "Amazon",
        Some("oop-openapi-cn.heytapmobi.com") => "OPPO",
        Some("appmarket-openapi-drcn.cloud.honor.com") => "HONOR",
        Some("public-api-m.rustore.ru") => "RuStore",
        _ => "HTTPS",
    }
}

use std::{collections::VecDeque, sync::Mutex};
static ACTIVITY: Mutex<VecDeque<(String, u64, Activity)>> = Mutex::new(VecDeque::new());

pub(crate) fn record(
    client: String,
    epoch: u64,
    url: &str,
    method: &'static str,
    status: Option<u16>,
) {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if let Ok(mut list) = ACTIVITY.lock() {
        list.push_front((
            client,
            epoch,
            Activity {
                at,
                service: service(url),
                method,
                status,
            },
        ));
        list.truncate(20);
    }
}

pub fn recent() -> Vec<Activity> {
    let client = crate::clients::active();
    let Ok(epoch) = crate::protection::epoch() else {
        return vec![];
    };
    ACTIVITY
        .lock()
        .map(|list| {
            list.iter()
                .filter(|(c, e, _)| *c == client && *e == epoch)
                .map(|(_, _, a)| a.clone())
                .collect()
        })
        .unwrap_or_default()
}

pub fn clear_recent() {
    if let Ok(mut list) = ACTIVITY.lock() {
        list.clear();
    }
}

#[test]
fn service_names_never_include_customer_or_request_data() {
    assert_eq!(
        service("https://api.appstoreconnect.apple.com/v1/apps/private"),
        "Apple"
    );
    assert_eq!(service("https://tenant.invalid/path?test=private"), "HTTPS");
    assert_eq!(
        service("https://api.appstoreconnect.apple.com@tenant.invalid/"),
        "HTTPS"
    );
}
