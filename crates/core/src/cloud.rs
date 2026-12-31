//! Backup destinations the developer owns: Tencent COS, Alibaba OSS, or any
//! S3-compatible bucket (AWS S3, Cloudflare R2, MinIO, …).
//!
//! Destination settings (bucket, region, endpoint) are kept in
//! `backup-destinations.json` in the local data folder; the access keys go to
//! the local secrets file. Uploads are signed locally with AWS Signature V4 and
//! go straight from this computer to the developer's bucket. AppRecch has no
//! server in between and keeps no copy.

use std::path::{Path, PathBuf};

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::creds::{Values, Vault};
use crate::http::{Body, Method, Request, Transport};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// Tencent Cloud COS (S3-compatible API).
    Cos,
    /// Alibaba Cloud OSS (S3-compatible API).
    Oss,
    /// Any S3-compatible service; endpoint given by the developer.
    S3,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Destination {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub provider: Provider,
    /// e.g. `ap-guangzhou` (COS), `cn-hangzhou` (OSS), `us-east-1` (S3).
    pub region: String,
    pub bucket: String,
    /// Host only, e.g. `cos.ap-guangzhou.myqcloud.com`. Empty = provider default.
    #[serde(default)]
    pub endpoint: String,
    /// Folder inside the bucket, e.g. `apprecch-backup/`.
    #[serde(default)]
    pub prefix: String,
    /// `https://endpoint/bucket/key` instead of `https://bucket.endpoint/key` (MinIO).
    #[serde(default)]
    pub path_style: bool,
}

impl Destination {
    /// The host to talk to, from the provider default or the given endpoint.
    pub fn host(&self) -> String {
        let e = self
            .endpoint
            .trim()
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .trim_end_matches('/');
        if !e.is_empty() {
            return e.to_string();
        }
        match self.provider {
            Provider::Cos => format!("cos.{}.myqcloud.com", self.region),
            Provider::Oss => format!("s3.oss-{}.aliyuncs.com", self.region),
            Provider::S3 => format!("s3.{}.amazonaws.com", self.region),
        }
    }

    fn url_and_host(&self, key: &str) -> (String, String, String) {
        let host = self.host();
        let key = key.trim_start_matches('/');
        if self.path_style {
            let path = format!("/{}/{}", self.bucket, key);
            (
                format!("https://{host}{}", uri_encode_path(&path)),
                host,
                path,
            )
        } else {
            let vhost = format!("{}.{host}", self.bucket);
            let path = format!("/{key}");
            (
                format!("https://{vhost}{}", uri_encode_path(&path)),
                vhost,
                path,
            )
        }
    }

    pub fn object_key(&self, file_name: &str) -> String {
        let p = self.prefix.trim().trim_matches('/');
        if p.is_empty() {
            file_name.to_string()
        } else {
            format!("{p}/{file_name}")
        }
    }

    fn vault_id(&self) -> String {
        format!("backup.{}", self.id)
    }
}

pub fn validate(d: &Destination) -> Vec<&'static str> {
    let mut bad = vec![];
    if d.name.trim().is_empty() {
        bad.push("name");
    }
    let ok_region = !d.region.trim().is_empty()
        && d.region
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !ok_region {
        bad.push("region");
    }
    let ok_bucket = d.bucket.len() >= 3
        && d.bucket.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.' || c == '_'
        });
    if !ok_bucket {
        bad.push("bucket");
    }
    if d.provider == Provider::S3 && d.endpoint.trim().is_empty() && d.region.trim().is_empty() {
        bad.push("endpoint");
    }
    bad
}

// ---- storage of destinations ----

/// The active client's backup destinations.
pub fn default_path() -> PathBuf {
    crate::clients::active_dir().join("backup-destinations.json")
}

pub fn list(path: &Path) -> Result<Vec<Destination>, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}

fn write(path: &Path, list: &[Destination]) -> Result<(), String> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_string_pretty(list).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Save a destination. Keys go to the local secrets file; pass `None` to keep the
/// saved keys when editing.
pub fn save(
    path: &Path,
    vault: &dyn Vault,
    mut d: Destination,
    keys: Option<(String, String)>,
) -> Result<Destination, String> {
    let bad = validate(&d);
    if !bad.is_empty() {
        return Err(format!("invalid: {}", bad.join(", ")));
    }
    let mut all = list(path)?;
    if d.id.is_empty() {
        d.id = format!(
            "dest-{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|t| t.as_nanos())
                .unwrap_or(0)
        );
        if keys.is_none() {
            return Err("invalid: access_key".into());
        }
    }
    if let Some((id, secret)) = keys {
        let (id, secret) = (id.trim().to_string(), secret.trim().to_string());
        if id.is_empty() || secret.is_empty() {
            return Err("invalid: access_key".into());
        }
        let mut v = Values::new();
        v.insert("access_key_id".into(), id);
        v.insert("secret_access_key".into(), secret);
        vault.save(&d.vault_id(), &v)?;
    }
    match all.iter_mut().find(|x| x.id == d.id) {
        Some(x) => *x = d.clone(),
        None => all.push(d.clone()),
    }
    write(path, &all)?;
    Ok(d)
}

pub fn remove(path: &Path, vault: &dyn Vault, id: &str) -> Result<(), String> {
    let mut all = list(path)?;
    if let Some(d) = all.iter().find(|d| d.id == id) {
        vault.delete(&d.vault_id())?;
    }
    all.retain(|d| d.id != id);
    write(path, &all)
}

pub fn find(path: &Path, id: &str) -> Result<Destination, String> {
    list(path)?
        .into_iter()
        .find(|d| d.id == id || d.name == id)
        .ok_or_else(|| format!("no backup destination {id}"))
}

// ---- AWS Signature V4 ----

fn hmac(key: &[u8], data: &str) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("any key length");
    m.update(data.as_bytes());
    m.finalize().into_bytes().to_vec()
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Percent-encode a path, keeping `/` and RFC 3986 unreserved characters.
fn uri_encode_path(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Sign a request; returns the `Authorization` header value.
/// `headers` must include `host`, `x-amz-date` and `x-amz-content-sha256`.
#[allow(clippy::too_many_arguments)]
pub fn sign_v4(
    method: &str,
    path: &str,
    query: &str,
    headers: &[(String, String)],
    payload_hash: &str,
    region: &str,
    access_key_id: &str,
    secret: &str,
) -> String {
    let mut h: Vec<(String, String)> = headers
        .iter()
        .map(|(k, v)| (k.to_lowercase(), v.trim().to_string()))
        .collect();
    h.sort();
    let canonical_headers: String = h.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    let signed_headers = h
        .iter()
        .map(|(k, _)| k.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical = format!(
        "{method}\n{}\n{query}\n{canonical_headers}\n{signed_headers}\n{payload_hash}",
        uri_encode_path(path)
    );
    let amz_date = &h
        .iter()
        .find(|(k, _)| k == "x-amz-date")
        .expect("x-amz-date")
        .1;
    let date = &amz_date[..8];
    let scope = format!("{date}/{region}/s3/aws4_request");
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical.as_bytes())
    );
    let k = hmac(format!("AWS4{secret}").as_bytes(), date);
    let k = hmac(&k, region);
    let k = hmac(&k, "s3");
    let k = hmac(&k, "aws4_request");
    let sig = hex::encode(hmac(&k, &to_sign));
    format!("AWS4-HMAC-SHA256 Credential={access_key_id}/{scope}, SignedHeaders={signed_headers}, Signature={sig}")
}

fn amz_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d) = crate::backup::civil_from_days(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    format!(
        "{y:04}{m:02}{d:02}T{:02}{:02}{:02}Z",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

#[derive(Debug, Clone, Serialize)]
pub struct Uploaded {
    pub destination: String,
    pub key: String,
    pub bytes: usize,
}

fn keys(vault: &dyn Vault, d: &Destination) -> Result<(String, String), String> {
    let v = vault
        .load(&d.vault_id())?
        .ok_or_else(|| "access keys not saved for this destination".to_string())?;
    match (v.get("access_key_id"), v.get("secret_access_key")) {
        (Some(a), Some(s)) => Ok((a.clone(), s.clone())),
        _ => Err("access keys not saved for this destination".into()),
    }
}

fn signed(
    d: &Destination,
    method: Method,
    key: &str,
    body: &[u8],
    vault: &dyn Vault,
    now: &str,
) -> Result<Request, String> {
    let (ak, sk) = keys(vault, d)?;
    let (url, host, path) = d.url_and_host(key);
    let hash = sha256_hex(body);
    let headers = vec![
        ("host".to_string(), host),
        ("x-amz-content-sha256".to_string(), hash.clone()),
        ("x-amz-date".to_string(), now.to_string()),
    ];
    let m = match method {
        Method::Get => "GET",
        Method::Post => "POST",
        Method::Put => "PUT",
        Method::Head => "HEAD",
        Method::Delete => "DELETE",
        Method::Patch => "PATCH",
    };
    let auth = sign_v4(m, &path, "", &headers, &hash, &d.region, &ak, &sk);
    let mut req = Request::with_method(method, url)
        .header("x-amz-content-sha256", &hash)
        .header("x-amz-date", now)
        .header("Authorization", &auth);
    if method == Method::Put {
        req = req.header("Content-Type", "application/octet-stream");
        req.body = Body::Bytes(body.to_vec());
    }
    Ok(req)
}

/// Error text from an S3-style XML error body, without echoing anything else.
fn s3_error(status: u16, text: &str) -> String {
    let tag = |t: &str| {
        let open = format!("<{t}>");
        let close = format!("</{t}>");
        text.find(&open).and_then(|i| {
            let rest = &text[i + open.len()..];
            rest.find(&close).map(|j| rest[..j].to_string())
        })
    };
    match (tag("Code"), tag("Message")) {
        (Some(c), Some(m)) => format!("HTTP {status} {c}: {m}"),
        (Some(c), None) => format!("HTTP {status} {c}"),
        _ => format!("HTTP {status}"),
    }
}

/// Upload bytes to `<prefix>/<file_name>`.
pub fn upload(
    t: &dyn Transport,
    vault: &dyn Vault,
    d: &Destination,
    file_name: &str,
    bytes: &[u8],
) -> Result<Uploaded, String> {
    let policy=crate::network::current();
    policy.allow(policy.cloud)?;
    let key = d.object_key(file_name);
    let req = signed(d, Method::Put, &key, bytes, vault, &amz_now())?;
    let r = t.send(&req)?;
    if !(200..300).contains(&r.status) {
        return Err(s3_error(r.status, &r.text));
    }
    Ok(Uploaded {
        destination: d.name.clone(),
        key,
        bytes: bytes.len(),
    })
}

/// Check the destination works: upload a small marker file, then try to
/// remove it (removal may be forbidden by a write-only key, which is fine).
pub fn test(t: &dyn Transport, vault: &dyn Vault, d: &Destination) -> Result<String, String> {
    let name = ".apprecch-connection-test";
    let up = upload(
        t,
        vault,
        d,
        name,
        b"AppRecch connection test. Safe to delete.\n",
    )?;
    if let Ok(req) = signed(d, Method::Delete, &up.key, b"", vault, &amz_now()) {
        let _ = t.send(&req);
    }
    Ok(up.key)
}

/// Encrypt every saved store credential (see `backup::export`) and upload it.
pub fn backup_credentials(
    t: &dyn Transport,
    vault: &dyn Vault,
    d: &Destination,
    passphrase: &str,
) -> Result<(Uploaded, crate::backup::Summary), String> {
    let (bytes, summary) =
        crate::backup::export_all(vault, passphrase, Some(&crate::signing::default_dir()))?;
    let name =
        crate::backup::default_file_name().replace(".age", &format!("-{}.age", &amz_now()[9..15]));
    let up = upload(t, vault, d, &name, &bytes)?;
    Ok((up, summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creds::MemoryVault;
    use crate::http::{MockTransport, Response};

    /// AWS documentation example: "GET Object" with a Range header.
    #[test]
    fn sigv4_matches_aws_example() {
        let headers = vec![
            (
                "Host".to_string(),
                "examplebucket.s3.amazonaws.com".to_string(),
            ),
            ("Range".to_string(), "bytes=0-9".to_string()),
            (
                "x-amz-content-sha256".to_string(),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855".to_string(),
            ),
            ("x-amz-date".to_string(), "20130524T000000Z".to_string()),
        ];
        let auth = sign_v4(
            "GET",
            "/test.txt",
            "",
            &headers,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "us-east-1",
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
        );
        assert!(
            auth.ends_with(
                "Signature=f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
            ),
            "{auth}"
        );
        assert!(auth.contains("SignedHeaders=host;range;x-amz-content-sha256;x-amz-date"));
    }

    fn cos() -> Destination {
        Destination {
            id: String::new(),
            name: "My COS".into(),
            provider: Provider::Cos,
            region: "ap-guangzhou".into(),
            bucket: "backup-1250000000".into(),
            endpoint: String::new(),
            prefix: "apprecch-backup/".into(),
            path_style: false,
        }
    }

    #[test]
    fn hosts_per_provider() {
        let mut d = cos();
        assert_eq!(d.host(), "cos.ap-guangzhou.myqcloud.com");
        d.provider = Provider::Oss;
        d.region = "cn-hangzhou".into();
        assert_eq!(d.host(), "s3.oss-cn-hangzhou.aliyuncs.com");
        d.provider = Provider::S3;
        d.endpoint = "https://minio.example.com:9000/".into();
        d.path_style = true;
        let (url, host, _) = d.url_and_host("a b.age");
        assert_eq!(host, "minio.example.com:9000");
        assert_eq!(
            url,
            "https://minio.example.com:9000/backup-1250000000/a%20b.age"
        );
    }

    #[test]
    fn save_upload_and_remove() {
        let dir = std::env::temp_dir().join(format!("apprecch-cloud-{}", std::process::id()));
        let path = dir.join("dest.json");
        let vault = MemoryVault::default();
        assert!(
            save(&path, &vault, cos(), None).is_err(),
            "new destination needs keys"
        );
        let d = save(
            &path,
            &vault,
            cos(),
            Some(("AKID".into(), "sk-secret-value".into())),
        )
        .unwrap();
        assert!(!d.id.is_empty());
        // stored file has no keys
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("sk-secret-value") && !text.contains("AKID"));

        let t = MockTransport::new(|req| {
            assert_eq!(req.method, Method::Put);
            assert_eq!(
                req.url,
                "https://backup-1250000000.cos.ap-guangzhou.myqcloud.com/apprecch-backup/x.age"
            );
            let auth = &req
                .headers
                .iter()
                .find(|(k, _)| k == "Authorization")
                .unwrap()
                .1;
            assert!(auth.starts_with("AWS4-HMAC-SHA256 Credential=AKID/"));
            assert!(auth.contains("/ap-guangzhou/s3/aws4_request"));
            assert!(!auth.contains("sk-secret-value"));
            MockTransport::ok("")
        });
        let up = upload(&t, &vault, &d, "x.age", b"data").unwrap();
        assert_eq!(up.key, "apprecch-backup/x.age");

        remove(&path, &vault, &d.id).unwrap();
        assert!(list(&path).unwrap().is_empty());
        assert!(vault.load(&d.vault_id()).unwrap().is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn s3_errors_are_readable() {
        let vault = MemoryVault::default();
        let mut d = cos();
        d.id = "x".into();
        let mut v = Values::new();
        v.insert("access_key_id".into(), "AKID".into());
        v.insert("secret_access_key".into(), "sk".into());
        vault.save("backup.x", &v).unwrap();
        let t = MockTransport::new(|_| Response {
            status: 403,
            text: "<Error><Code>AccessDenied</Code><Message>Access Denied.</Message></Error>"
                .into(),

            headers: vec![],
        });
        let e = upload(&t, &vault, &d, "x.age", b"data").unwrap_err();
        assert_eq!(e, "HTTP 403 AccessDenied: Access Denied.");
    }

    #[test]
    fn validation() {
        let mut d = cos();
        d.bucket = "Bad Bucket".into();
        d.region = "".into();
        assert_eq!(validate(&d), vec!["region", "bucket"]);
    }
}
