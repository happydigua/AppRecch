//! How many computers use AppRecch, per operating system. Every release carries
//! three tiny counter assets. On first use the app requests the one for its
//! system, once, and GitHub's public download counter is the statistic. The
//! answer is not followed, read or saved, and nothing identifies the computer.
use crate::{
    http::{Request, Transport},
    network::{self, Policy},
};
use serde::Serialize;
use std::{path::Path, sync::Mutex};

const REPO: &str = "happydigua/AppRecch";
static ONE: Mutex<()> = Mutex::new(());

fn os() -> Option<&'static str> {
    match std::env::consts::OS {
        "macos" => Some("mac"),
        "windows" => Some("windows"),
        "linux" => Some("linux"),
        _ => None,
    }
}

fn count(root: &Path, os: &str, http: &dyn Transport) -> Result<(), String> {
    let _one = ONE.lock().map_err(|e| e.to_string())?;
    let Policy { usage, usage_notice, usage_counted, .. } = network::load(root);
    if !usage || !usage_notice || usage_counted {
        return Ok(());
    }
    let reply = http.send(&Request::get(format!(
        "https://github.com/{REPO}/releases/download/v{}/users-{os}.txt",
        crate::VERSION
    )))?;
    // GitHub counts the request when it answers with the redirect.
    if !matches!(reply.status, 200 | 302) {
        return Err(format!("HTTP {}", reply.status));
    }
    network::mark(root, |p| p.usage_counted = true)
}

/// Count this computer unless it already was. Safe to call again after a failure.
pub fn record(http: &dyn Transport) -> Result<(), String> {
    os().map_or(Ok(()), |os| count(&crate::clients::root(), os, http))
}

/// The notice has been on screen. Nothing is counted before that.
pub fn notice_shown() -> Result<(), String> {
    network::mark(&crate::clients::root(), |p| p.usage_notice = true)
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Totals {
    pub mac: u64,
    pub windows: u64,
    pub linux: u64,
}

/// The public totals, added up over all releases.
pub fn totals(http: &dyn Transport) -> Result<Totals, String> {
    let mut sum = Totals::default();
    for page in 1..=10 {
        let reply = http.send(
            &Request::get(format!("https://api.github.com/repos/{REPO}/releases"))
                .header("Accept", "application/vnd.github+json")
                .query("per_page", "100")
                .query("page", &page.to_string()),
        )?;
        let body = reply.json().filter(|_| reply.status == 200);
        let releases = body
            .as_ref()
            .and_then(|b| b.as_array())
            .ok_or_else(|| format!("HTTP {}", reply.status))?;
        for asset in releases.iter().filter_map(|r| r["assets"].as_array()).flatten() {
            let n = asset["download_count"].as_u64().unwrap_or(0);
            match asset["name"].as_str() {
                Some("users-mac.txt") => sum.mac += n,
                Some("users-windows.txt") => sum.windows += n,
                Some("users-linux.txt") => sum.linux += n,
                _ => {}
            }
        }
        if releases.len() < 100 {
            break;
        }
    }
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Body, Response};

    struct Fake(Mutex<Vec<Request>>, u16, &'static str);
    impl Transport for Fake {
        fn send(&self, req: &Request) -> Result<Response, String> {
            self.0.lock().unwrap().push(req.clone());
            Ok(Response { status: self.1, text: self.2.into(), headers: vec![] })
        }
    }
    fn fake(status: u16, text: &'static str) -> Fake {
        Fake(Mutex::new(vec![]), status, text)
    }

    #[test]
    fn a_computer_is_counted_once_after_the_notice_and_never_when_off() {
        let d = tempfile::tempdir().unwrap();
        let http = fake(302, "");
        let sent = || http.0.lock().unwrap().len();
        count(d.path(), "mac", &http).unwrap();
        assert_eq!(sent(), 0);
        network::mark(d.path(), |p| (p.usage_notice, p.usage) = (true, false)).unwrap();
        count(d.path(), "mac", &http).unwrap();
        assert_eq!(sent(), 0);
        network::mark(d.path(), |p| p.usage = true).unwrap();
        // A failed request is tried again, a successful one never is.
        assert!(count(d.path(), "mac", &fake(404, "")).is_err());
        count(d.path(), "mac", &http).unwrap();
        count(d.path(), "mac", &http).unwrap();
        assert_eq!(sent(), 1);
        let request = http.0.lock().unwrap()[0].clone();
        assert!(request.url.ends_with(&format!("/v{}/users-mac.txt", crate::VERSION)));
        assert!(request.headers.is_empty() && request.query.is_empty());
        assert_eq!(request.body, Body::None);
    }

    #[test]
    fn totals_add_up_all_releases_and_ignore_installers() {
        let http = fake(
            200,
            r#"[{"assets":[{"name":"users-mac.txt","download_count":4},{"name":"AppRecch.dmg","download_count":90}]},
                {"assets":[{"name":"users-mac.txt","download_count":3},{"name":"users-linux.txt","download_count":2}]},{}]"#,
        );
        assert_eq!(totals(&http).unwrap(), Totals { mac: 7, windows: 0, linux: 2 });
        assert!(totals(&fake(403, "{}")).is_err());
    }
}
