//! Reads what the stores read from an install package: package name,
//! version, signing certificate and (for iOS) the provisioning profile.
//! APK, AAB, HarmonyOS .app / .hap and IPA. Nothing leaves the computer.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use x509_cert::der::{Decode, Encode};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum Kind {
    #[default]
    Apk,
    Aab,
    /// HarmonyOS release package (what AppGallery Connect takes).
    App,
    Hap,
    Ipa,
    Pkg,
    Msix,
    Msixbundle,
    Appx,
}

impl Kind {
    pub fn platform(self) -> &'static str {
        match self {
            Kind::Apk | Kind::Aab => "android",
            Kind::App | Kind::Hap => "harmony",
            Kind::Ipa => "ios",
            Kind::Pkg => "macos",
            Kind::Msix | Kind::Msixbundle | Kind::Appx => "windows",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub team_id: String,
    /// `app_store`, `ad_hoc`, `development` or `enterprise`.
    pub kind: String,
    /// ISO 8601.
    pub expires: String,
    pub expired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PackageInfo {
    pub path: String,
    pub file_name: String,
    pub kind: Kind,
    pub platform: String,
    pub size: u64,
    /// SHA-256 of the whole file, lower-case hex.
    pub sha256: String,
    pub package: String,
    pub app_name: Option<String>,
    pub version_name: Option<String>,
    pub version_code: Option<i64>,
    /// Apple build identifiers are strings. Never truncate a dotted version.
    #[serde(default)]
    pub build_version: Option<String>,
    pub min_sdk: Option<i64>,
    pub target_sdk: Option<i64>,
    /// SHA-256 of the signing certificate, upper-case hex with colons
    /// (the format `keytool` and the store consoles show).
    pub cert_sha256: Option<String>,
    /// e.g. `v1`, `v2`, `v3`.
    pub signing: Vec<String>,
    pub profile: Option<Profile>,
    pub warnings: Vec<String>,
}

pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der)
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Accepts fingerprints with or without colons, any case.
pub fn same_fingerprint(a: &str, b: &str) -> bool {
    let n = |s: &str| {
        s.chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect::<String>()
            .to_uppercase()
    };
    !n(a).is_empty() && n(a) == n(b)
}

/// Package files in a build folder and its direct subfolders, newest first
/// (at most 24), with their modification time in Unix seconds.
pub fn scan(root: &Path) -> Vec<(PathBuf, u64)> {
    const EXTS: [&str; 9] = ["apk", "aab", "app", "hap", "ipa", "pkg", "msix", "msixbundle", "appx"];
    let list = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
    };
    let skipped = |p: &Path| {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        name.starts_with('.') || name == "node_modules" || name == "target"
    };
    let (dirs, mut files): (Vec<_>, Vec<_>) =
        list(root).into_iter().filter(|p| !skipped(p)).partition(|p| p.is_dir());
    files.extend(dirs.iter().flat_map(|d| list(d)));
    let mut found: Vec<_> = files
        .into_iter()
        .filter(|p| {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            EXTS.contains(&ext.as_str()) && p.is_file()
        })
        .map(|p| {
            let time = modified(&p);
            (p, time)
        })
        .collect();
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    found.truncate(24);
    found
}

fn modified(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// The file to send to `store`: one the store takes, belonging to this app,
/// release builds before debug ones, then the highest version, then the
/// store's preferred format. `packages` is newest first, which breaks ties.
pub fn pick<'a>(app: &crate::apps::App, store: &str, packages: &'a [PackageInfo]) -> Option<&'a PackageInfo> {
    let kinds = crate::precheck::accepted_kinds(store);
    // A Microsoft Store ID isn't the package identity; the live query checks it.
    let expected = app.package_for(store).filter(|_| store != "microsoft");
    packages
        .iter()
        .rev()
        .filter_map(|p| Some((kinds.iter().position(|k| *k == p.kind)?, p)))
        .filter(|(_, p)| expected.is_none_or(|id| id == p.package))
        .max_by_key(|(format, p)| {
            let name = p.file_name.to_lowercase();
            let release = !name.contains("debug") && !name.contains("unsigned");
            (release, p.version_code, std::cmp::Reverse(*format))
        })
        .map(|(_, p)| p)
}

pub fn parse(path: &Path) -> Result<PackageInfo, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let kind = match ext.as_str() {
        "apk" => Kind::Apk,
        "aab" => Kind::Aab,
        "app" => Kind::App,
        "hap" => Kind::Hap,
        "ipa" => Kind::Ipa,
        "pkg" => Kind::Pkg,
        "msix" => Kind::Msix,
        "msixbundle" => Kind::Msixbundle,
        "appx" => Kind::Appx,
        _ => {
            return Err(format!(
                "not a package: .{ext} (APK, AAB, .app, .hap, IPA, PKG, MSIX, MSIXBundle, AppX)"
            ))
        }
    };
    let mut f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).map_err(|e| e.to_string())?;
    let sha256 = hex::encode(h.finalize());
    f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;

    let mut info = PackageInfo {
        path: path.display().to_string(),
        file_name: path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        kind,
        platform: kind.platform().into(),
        size,
        sha256,
        package: String::new(),
        app_name: None,
        version_name: None,
        version_code: None,
        build_version: None,
        min_sdk: None,
        target_sdk: None,
        cert_sha256: None,
        signing: vec![],
        profile: None,
        warnings: vec![],
    };
    if kind == Kind::Pkg {
        distribution::mac(&mut f, &mut info)?;
        return Ok(info);
    }
    let mut zip = zip::ZipArchive::new(&mut f).map_err(|e| format!("not a zip file: {e}"))?;
    match kind {
        Kind::Apk => {
            let xml = read_entry(&mut zip, "AndroidManifest.xml")?;
            let m = axml::manifest(&xml)?;
            apply_manifest(&mut info, m);
            v1_cert(&mut zip, &mut info);
            drop(zip);
            if let Some((schemes, cert)) = apk_sig_block(&mut f)? {
                info.cert_sha256 = Some(fingerprint(&cert));
                for s in schemes {
                    if !info.signing.contains(&s) {
                        info.signing.push(s);
                    }
                }
            }
            info.signing.sort();
            if info.cert_sha256.is_none() {
                info.warnings
                    .push("unsigned: no v1, v2 or v3 signature found".into());
            }
        }
        Kind::Aab => {
            let pb = read_entry(&mut zip, "base/manifest/AndroidManifest.xml")?;
            let m = proto_manifest(&pb)?;
            apply_manifest(&mut info, m);
            v1_cert(&mut zip, &mut info);
            if info.cert_sha256.is_none() {
                info.warnings
                    .push("unsigned: sign the AAB with your upload key".into());
            }
        }
        Kind::App => {
            let text = read_entry(&mut zip, "pack.info")?;
            let v: serde_json::Value =
                serde_json::from_slice(&text).map_err(|e| format!("pack.info: {e}"))?;
            let app = &v["summary"]["app"];
            info.package = app["bundleName"].as_str().unwrap_or("").to_string();
            info.version_code = app["version"]["code"].as_i64();
            info.version_name = app["version"]["name"].as_str().map(String::from);
            info.warnings
                .push("HarmonyOS signatures are checked by AppGallery Connect, not here".into());
        }
        Kind::Hap => {
            let text = read_entry(&mut zip, "module.json")?;
            let v: serde_json::Value =
                serde_json::from_slice(&text).map_err(|e| format!("module.json: {e}"))?;
            let app = &v["app"];
            info.package = app["bundleName"].as_str().unwrap_or("").to_string();
            info.version_code = app["versionCode"].as_i64();
            info.version_name = app["versionName"].as_str().map(String::from);
            info.warnings.push(
                "a .hap is a module; AppGallery Connect takes the signed .app package".into(),
            );
        }
        Kind::Ipa => ipa(&mut zip, &mut info)?,
        Kind::Pkg => unreachable!(),
        Kind::Msix | Kind::Msixbundle | Kind::Appx => distribution::windows(&mut zip, &mut info)?,
    }
    if info.package.is_empty() {
        return Err("package name not found in the package".into());
    }
    Ok(info)
}

fn read_entry<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, name: &str) -> Result<Vec<u8>, String> {
    let mut e = zip.by_name(name).map_err(|_| format!("{name} not found in the package"))?;
    if e.size() > 32 * 1024 * 1024 {
        return Err("Package metadata is too large".into());
    }
    let mut out = Vec::with_capacity(e.size() as usize);
    e.read_to_end(&mut out)
        .map_err(|e| format!("{name}: {e}"))?;
    Ok(out)
}

#[derive(Default)]
struct Manifest {
    package: String,
    version_code: Option<i64>,
    version_name: Option<String>,
    min_sdk: Option<i64>,
    target_sdk: Option<i64>,
    warnings: Vec<String>,
}

fn apply_manifest(info: &mut PackageInfo, m: Manifest) {
    info.package = m.package;
    info.version_code = m.version_code;
    info.version_name = m.version_name;
    info.min_sdk = m.min_sdk;
    info.target_sdk = m.target_sdk;
    info.warnings.extend(m.warnings);
}

/// First certificate of a JAR (v1) signature, if any.
fn v1_cert<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, info: &mut PackageInfo) {
    let name = zip.file_names().find(|n| {
        let u = n.to_uppercase();
        u.starts_with("META-INF/")
            && !u[9..].contains('/')
            && (u.ends_with(".RSA") || u.ends_with(".DSA") || u.ends_with(".EC"))
    });
    let Some(name) = name.map(String::from) else {
        return;
    };
    if let Ok(pkcs7) = read_entry(zip, &name) {
        if let Some(cert) = first_certificate(&pkcs7) {
            info.cert_sha256 = Some(fingerprint(&cert));
            info.signing.push("v1".into());
        }
    }
}

/// The first X.509 certificate inside a DER blob (a PKCS#7 / CMS
/// SignedData keeps the signer's certificates in order).
pub fn first_certificate(der_bytes: &[u8]) -> Option<Vec<u8>> {
    let mut i = 0;
    while i + 4 < der_bytes.len() {
        if der_bytes[i] == 0x30 && (der_bytes[i + 1] == 0x82 || der_bytes[i + 1] == 0x81) {
            let (len, hdr) = if der_bytes[i + 1] == 0x82 {
                (
                    ((der_bytes[i + 2] as usize) << 8) | der_bytes[i + 3] as usize,
                    4,
                )
            } else {
                (der_bytes[i + 2] as usize, 3)
            };
            let end = i + hdr + len;
            if end <= der_bytes.len() {
                let slice = &der_bytes[i..end];
                if let Ok(c) = x509_cert::Certificate::from_der(slice) {
                    if c.to_der().map(|d| d == slice).unwrap_or(false) {
                        return Some(slice.to_vec());
                    }
                }
            }
        }
        i += 1;
    }
    None
}

// ---------- APK Signature Scheme v2 / v3 ----------

const SIG_V2: u32 = 0x7109_871a;
const SIG_V3: u32 = 0xf053_68c0;
const SIG_V31: u32 = 0x1b93_ad61;

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    b.get(i..i + 4)
        .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
}

fn lp(b: &[u8]) -> Option<(&[u8], &[u8])> {
    let n = u32_at(b, 0)? as usize;
    let v = b.get(4..4 + n)?;
    Some((v, &b[4 + n..]))
}

/// Finds the APK Signing Block and returns the schemes in it and the first
/// signer's certificate.
/// Signature schemes found and the first signer's certificate (DER).
type SigBlock = (Vec<String>, Vec<u8>);

fn apk_sig_block(f: &mut std::fs::File) -> Result<Option<SigBlock>, String> {
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    let tail = len.min(66_000 + 22);
    f.seek(SeekFrom::Start(len - tail))
        .map_err(|e| e.to_string())?;
    let mut buf = vec![0; tail as usize];
    f.read_exact(&mut buf).map_err(|e| e.to_string())?;
    let Some(eocd) = (0..buf.len().saturating_sub(21))
        .rev()
        .find(|&i| buf[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
    else {
        return Ok(None);
    };
    let cd = u32_at(&buf, eocd + 16).unwrap_or(0) as u64;
    if cd < 32 {
        return Ok(None);
    }
    let mut footer = [0u8; 24];
    f.seek(SeekFrom::Start(cd - 24))
        .map_err(|e| e.to_string())?;
    f.read_exact(&mut footer).map_err(|e| e.to_string())?;
    if &footer[8..] != b"APK Sig Block 42" {
        return Ok(None);
    }
    let size = u64::from_le_bytes(footer[..8].try_into().unwrap());
    if size > cd || size < 24 {
        return Ok(None);
    }
    let start = cd - size - 8;
    f.seek(SeekFrom::Start(start + 8))
        .map_err(|e| e.to_string())?;
    let mut block = vec![0; (size - 24) as usize];
    f.read_exact(&mut block).map_err(|e| e.to_string())?;

    let mut schemes = vec![];
    let mut cert = None;
    let mut i = 0;
    while i + 12 <= block.len() {
        let n = u64::from_le_bytes(block[i..i + 8].try_into().unwrap()) as usize;
        let id = u32_at(&block, i + 8).unwrap_or(0);
        let Some(value) = block.get(i + 12..i + 8 + n) else {
            break;
        };
        let scheme = match id {
            SIG_V2 => Some("v2"),
            SIG_V3 => Some("v3"),
            SIG_V31 => Some("v3.1"),
            _ => None,
        };
        if let Some(s) = scheme {
            schemes.push(s.to_string());
            if cert.is_none() {
                cert = signer_cert(value);
            }
        }
        i += 8 + n;
    }
    Ok(cert.map(|c| (schemes, c)))
}

fn signer_cert(value: &[u8]) -> Option<Vec<u8>> {
    let (signers, _) = lp(value)?;
    let (signer, _) = lp(signers)?;
    let (signed_data, _) = lp(signer)?;
    let (_digests, rest) = lp(signed_data)?;
    let (certs, _) = lp(rest)?;
    let (cert, _) = lp(certs)?;
    Some(cert.to_vec())
}

// ---------- binary AndroidManifest.xml (APK) ----------

mod axml {
    use super::Manifest;

    const ATTR_VERSION_CODE: u32 = 0x0101_021b;
    const ATTR_VERSION_NAME: u32 = 0x0101_021c;
    const ATTR_MIN_SDK: u32 = 0x0101_020c;
    const ATTR_TARGET_SDK: u32 = 0x0101_0270;

    fn u16_at(b: &[u8], i: usize) -> Option<usize> {
        b.get(i..i + 2)
            .map(|s| u16::from_le_bytes([s[0], s[1]]) as usize)
    }
    fn u32_at(b: &[u8], i: usize) -> Option<u32> {
        super::u32_at(b, i)
    }

    fn strings(b: &[u8], at: usize) -> Option<Vec<String>> {
        let header = u16_at(b, at + 2)?;
        let count = u32_at(b, at + 8)? as usize;
        let utf8 = u32_at(b, at + 16)? & 0x100 != 0;
        let data = at + u32_at(b, at + 20)? as usize;
        let mut out = Vec::with_capacity(count);
        for k in 0..count {
            let mut p = data + u32_at(b, at + header + k * 4)? as usize;
            if utf8 {
                // utf-16 length, then utf-8 length, each 1 or 2 bytes
                p += if *b.get(p)? & 0x80 != 0 { 2 } else { 1 };
                let (n, skip) = if *b.get(p)? & 0x80 != 0 {
                    (
                        ((*b.get(p)? as usize & 0x7f) << 8) | *b.get(p + 1)? as usize,
                        2,
                    )
                } else {
                    (*b.get(p)? as usize, 1)
                };
                p += skip;
                out.push(String::from_utf8_lossy(b.get(p..p + n)?).into_owned());
            } else {
                let mut n = u16_at(b, p)?;
                p += 2;
                if n & 0x8000 != 0 {
                    n = ((n & 0x7fff) << 16) | u16_at(b, p)?;
                    p += 2;
                }
                let units: Vec<u16> = (0..n)
                    .map(|j| u16_at(b, p + j * 2).map(|u| u as u16))
                    .collect::<Option<_>>()?;
                out.push(String::from_utf16_lossy(&units));
            }
        }
        Some(out)
    }

    pub fn manifest(b: &[u8]) -> Result<Manifest, String> {
        parse(b).ok_or_else(|| "AndroidManifest.xml could not be read".to_string())
    }

    fn parse(b: &[u8]) -> Option<Manifest> {
        if u16_at(b, 0)? != 0x0003 {
            return None;
        }
        let mut pool: Vec<String> = vec![];
        let mut res_ids: Vec<u32> = vec![];
        let mut m = Manifest::default();
        let mut i = u16_at(b, 2)?;
        while i + 8 <= b.len() {
            let ty = u16_at(b, i)?;
            let size = u32_at(b, i + 4)? as usize;
            if size == 0 {
                break;
            }
            match ty {
                0x0001 => pool = strings(b, i)?,
                0x0180 => {
                    let hs = u16_at(b, i + 2)?;
                    res_ids = (0..(size - hs) / 4)
                        .map(|k| u32_at(b, i + hs + k * 4))
                        .collect::<Option<_>>()?;
                }
                0x0102 => {
                    let ext = i + u16_at(b, i + 2)?;
                    let name = pool
                        .get(u32_at(b, ext + 4)? as usize)
                        .cloned()
                        .unwrap_or_default();
                    let attr_start = u16_at(b, ext + 8)?;
                    let attr_size = u16_at(b, ext + 10)?;
                    let attr_count = u16_at(b, ext + 12)?;
                    for a in 0..attr_count {
                        let at = ext + attr_start + a * attr_size;
                        let name_idx = u32_at(b, at + 4)? as usize;
                        let raw = u32_at(b, at + 8)?;
                        let data_type = *b.get(at + 15)?;
                        let data = u32_at(b, at + 16)?;
                        let attr_name = pool.get(name_idx).map(String::as_str).unwrap_or("");
                        let res = res_ids.get(name_idx).copied().unwrap_or(0);
                        let as_str = || -> Option<String> {
                            match data_type {
                                0x03 => pool.get(data as usize).cloned(),
                                0x10 | 0x11 => Some(data.to_string()),
                                0x01 => Some(format!("@0x{data:08x}")),
                                _ => (raw != u32::MAX)
                                    .then(|| pool.get(raw as usize).cloned())
                                    .flatten(),
                            }
                        };
                        let as_int = || -> Option<i64> {
                            match data_type {
                                0x10 | 0x11 => Some(data as i64),
                                0x03 => pool.get(data as usize)?.trim().parse().ok(),
                                _ => None,
                            }
                        };
                        match (name.as_str(), attr_name, res) {
                            ("manifest", "package", _) => m.package = as_str()?.trim().to_string(),
                            ("manifest", _, ATTR_VERSION_CODE) | ("manifest", "versionCode", _) => {
                                m.version_code = as_int()
                            }
                            ("manifest", _, ATTR_VERSION_NAME) | ("manifest", "versionName", _) => {
                                let v = as_str();
                                if data_type == 0x01 {
                                    m.warnings.push("versionName is a resource reference; check it in the store console".into());
                                }
                                m.version_name = v;
                            }
                            ("uses-sdk", _, ATTR_MIN_SDK) | ("uses-sdk", "minSdkVersion", _) => {
                                m.min_sdk = as_int()
                            }
                            ("uses-sdk", _, ATTR_TARGET_SDK)
                            | ("uses-sdk", "targetSdkVersion", _) => m.target_sdk = as_int(),
                            _ => {}
                        }
                    }
                    if name == "application" {
                        break;
                    }
                }
                _ => {}
            }
            i += size;
        }
        Some(m)
    }
}

// ---------- protobuf AndroidManifest.xml (AAB) ----------

/// Minimal protobuf reader: (field, wire type, bytes or varint).
fn pb_fields(mut b: &[u8]) -> Vec<(u64, u64, &[u8], u64)> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = b.split_first()?;
            *b = rest;
            v |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let mut out = vec![];
    while !b.is_empty() {
        let Some(key) = varint(&mut b) else { break };
        let (field, wt) = (key >> 3, key & 7);
        match wt {
            0 => {
                let Some(v) = varint(&mut b) else { break };
                out.push((field, wt, &b[..0], v));
            }
            1 if b.len() >= 8 => b = &b[8..],
            5 if b.len() >= 4 => b = &b[4..],
            2 => {
                let Some(n) = varint(&mut b) else { break };
                let n = n as usize;
                if n > b.len() {
                    break;
                }
                out.push((field, wt, &b[..n], 0));
                b = &b[n..];
            }
            _ => break,
        }
    }
    out
}

fn pb_str(b: &[u8], field: u64) -> Option<String> {
    pb_fields(b)
        .into_iter()
        .find(|(f, w, _, _)| *f == field && *w == 2)
        .map(|(_, _, v, _)| String::from_utf8_lossy(v).into_owned())
}

fn pb_msgs(b: &[u8], field: u64) -> Vec<&[u8]> {
    pb_fields(b)
        .into_iter()
        .filter(|(f, w, _, _)| *f == field && *w == 2)
        .map(|(_, _, v, _)| v)
        .collect()
}

/// aapt2 XmlNode { element = 1 } / XmlElement { name = 3, attribute = 4,
/// child = 5 } / XmlAttribute { name = 2, value = 3, resource_id = 5,
/// compiled_item = 6 } / Item { prim = 7 } / Primitive { int_decimal = 6 }.
fn proto_manifest(b: &[u8]) -> Result<Manifest, String> {
    let el = pb_msgs(b, 1)
        .into_iter()
        .next()
        .ok_or("AndroidManifest.xml (protobuf) has no root element")?;
    let mut m = Manifest::default();
    let attr = |el: &[u8], name: &str| -> (Option<String>, Option<i64>) {
        for a in pb_msgs(el, 4) {
            if pb_str(a, 2).as_deref() == Some(name) {
                let s = pb_str(a, 3).filter(|s| !s.is_empty());
                let int = pb_msgs(a, 6)
                    .into_iter()
                    .flat_map(|item| pb_msgs(item, 7))
                    .flat_map(pb_fields)
                    .find(|(f, w, _, _)| (*f == 6 || *f == 7) && *w == 0)
                    .map(|(_, _, _, v)| v as u32 as i32 as i64);
                return (s, int);
            }
        }
        (None, None)
    };
    m.package = attr(el, "package").0.unwrap_or_default();
    let (vc, vci) = attr(el, "versionCode");
    m.version_code = vci.or_else(|| vc.and_then(|s| s.parse().ok()));
    m.version_name = attr(el, "versionName").0;
    for child in pb_msgs(el, 5) {
        for c in pb_msgs(child, 1) {
            if pb_str(c, 3).as_deref() == Some("uses-sdk") {
                let (a, ai) = attr(c, "minSdkVersion");
                m.min_sdk = ai.or_else(|| a.and_then(|s| s.parse().ok()));
                let (t, ti) = attr(c, "targetSdkVersion");
                m.target_sdk = ti.or_else(|| t.and_then(|s| s.parse().ok()));
            }
        }
    }
    Ok(m)
}

// ---------- IPA ----------

fn ipa<R: Read + Seek>(zip: &mut zip::ZipArchive<R>, info: &mut PackageInfo) -> Result<(), String> {
    let app_dir = zip
        .file_names()
        .filter_map(|n| {
            let rest = n.strip_prefix("Payload/")?;
            let (dir, file) = rest.split_once('/')?;
            (dir.ends_with(".app") && file == "Info.plist").then(|| format!("Payload/{dir}/"))
        })
        .next()
        .ok_or("Payload/*.app/Info.plist not found")?;
    let plist_bytes = read_entry(zip, &format!("{app_dir}Info.plist"))?;
    let v = plist::Value::from_reader(std::io::Cursor::new(plist_bytes))
        .map_err(|e| format!("Info.plist: {e}"))?;
    let d = v.as_dictionary().ok_or("Info.plist is not a dictionary")?;
    let s = |k: &str| d.get(k).and_then(|v| v.as_string()).map(String::from);
    info.package = s("CFBundleIdentifier").unwrap_or_default();
    info.app_name = s("CFBundleDisplayName").or_else(|| s("CFBundleName"));
    info.version_name = s("CFBundleShortVersionString");
    info.build_version = s("CFBundleVersion").filter(|v| !v.is_empty());
    info.version_code = info.build_version.as_ref().and_then(|b| b.parse().ok());
    if info.build_version.is_none() {
        info.warnings.push("Missing CFBundleVersion".into());
    }

    match read_entry(zip, &format!("{app_dir}embedded.mobileprovision")) {
        Ok(cms) => match provision(&cms) {
            Some((p, cert)) => {
                if let Some(c) = cert {
                    info.cert_sha256 = Some(fingerprint(&c));
                }
                if p.expired {
                    info.warnings
                        .push(format!("provisioning profile expired {}", p.expires));
                }
                info.profile = Some(p);
            }
            None => info
                .warnings
                .push("embedded.mobileprovision could not be read".into()),
        },
        Err(_) => info
            .warnings
            .push("no embedded.mobileprovision: is this a signed build?".into()),
    }
    if zip
        .by_name(&format!("{app_dir}_CodeSignature/CodeResources"))
        .is_ok()
    {
        info.signing.push("codesign".into());
    } else {
        info.warnings.push("not code-signed".into());
    }
    Ok(())
}

pub(crate) fn provision(cms: &[u8]) -> Option<(Profile, Option<Vec<u8>>)> {
    let start = cms.windows(5).position(|w| w == b"<?xml")?;
    let end = cms.windows(8).rposition(|w| w == b"</plist>")? + 8;
    let v = plist::Value::from_reader_xml(&cms[start..end]).ok()?;
    let d = v.as_dictionary()?;
    let name = d.get("Name")?.as_string()?.to_string();
    let team_id = d
        .get("TeamIdentifier")
        .and_then(|t| t.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_string())
        .unwrap_or("")
        .to_string();
    let exp = d.get("ExpirationDate")?.as_date()?;
    let expires = exp.to_xml_format();
    let expired = std::time::SystemTime::from(exp) < std::time::SystemTime::now();
    let ents = d.get("Entitlements").and_then(|e| e.as_dictionary());
    let get_task_allow = ents
        .and_then(|e| e.get("get-task-allow"))
        .and_then(|v| v.as_boolean())
        .unwrap_or(false);
    let kind = if d.get("ProvisionsAllDevices").and_then(|v| v.as_boolean()) == Some(true) {
        "enterprise"
    } else if d.get("ProvisionedDevices").is_some() {
        if get_task_allow {
            "development"
        } else {
            "ad_hoc"
        }
    } else {
        "app_store"
    };
    let cert = d
        .get("DeveloperCertificates")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.as_data())
        .map(|b| b.to_vec());
    Some((
        Profile {
            name,
            team_id,
            kind: kind.into(),
            expires,
            expired,
        },
        cert,
    ))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::io::Write;

    /// Builds a binary AndroidManifest.xml the way aapt does (UTF-16 pool).
    pub fn axml(package: &str, version_code: u32, version_name: &str) -> Vec<u8> {
        let strs = [
            "versionCode",
            "versionName",
            "package",
            "manifest",
            version_name,
            package,
        ];
        let mut pool_data = vec![];
        let mut offsets = vec![];
        for s in strs {
            offsets.push(pool_data.len() as u32);
            let units: Vec<u16> = s.encode_utf16().collect();
            pool_data.extend((units.len() as u16).to_le_bytes());
            for u in units {
                pool_data.extend(u.to_le_bytes());
            }
            pool_data.extend([0, 0]);
        }
        while pool_data.len() % 4 != 0 {
            pool_data.push(0);
        }
        let header = 28usize;
        let strings_start = header + offsets.len() * 4;
        let mut pool = vec![];
        pool.extend(1u16.to_le_bytes());
        pool.extend((header as u16).to_le_bytes());
        pool.extend(((strings_start + pool_data.len()) as u32).to_le_bytes());
        pool.extend((offsets.len() as u32).to_le_bytes());
        pool.extend(0u32.to_le_bytes());
        pool.extend(0u32.to_le_bytes()); // UTF-16
        pool.extend((strings_start as u32).to_le_bytes());
        pool.extend(0u32.to_le_bytes());
        for o in &offsets {
            pool.extend(o.to_le_bytes());
        }
        pool.extend(pool_data);

        let mut resmap = vec![];
        resmap.extend(0x0180u16.to_le_bytes());
        resmap.extend(8u16.to_le_bytes());
        resmap.extend(16u32.to_le_bytes());
        resmap.extend(0x0101_021bu32.to_le_bytes());
        resmap.extend(0x0101_021cu32.to_le_bytes());

        let attr = |name: u32, raw: u32, ty: u8, data: u32| {
            let mut a = vec![];
            a.extend(u32::MAX.to_le_bytes());
            a.extend(name.to_le_bytes());
            a.extend(raw.to_le_bytes());
            a.extend(8u16.to_le_bytes());
            a.push(0);
            a.push(ty);
            a.extend(data.to_le_bytes());
            a
        };
        let attrs = [
            attr(0, u32::MAX, 0x10, version_code),
            attr(1, 4, 0x03, 4),
            attr(2, 5, 0x03, 5),
        ]
        .concat();
        let mut el = vec![];
        el.extend(0x0102u16.to_le_bytes());
        el.extend(16u16.to_le_bytes());
        el.extend(((16 + 20 + attrs.len()) as u32).to_le_bytes());
        el.extend(1u32.to_le_bytes());
        el.extend(u32::MAX.to_le_bytes());
        el.extend(u32::MAX.to_le_bytes()); // ns
        el.extend(3u32.to_le_bytes()); // name = manifest
        el.extend(20u16.to_le_bytes());
        el.extend(20u16.to_le_bytes());
        el.extend(3u16.to_le_bytes());
        el.extend([0u8; 6]);
        el.extend(attrs);

        let body = [pool, resmap, el].concat();
        let mut out = vec![];
        out.extend(3u16.to_le_bytes());
        out.extend(8u16.to_le_bytes());
        out.extend(((8 + body.len()) as u32).to_le_bytes());
        out.extend(body);
        out
    }

    fn zip_file(name: &str, entries: &[(&str, &[u8])]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "apprecch-pkg-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        let mut z = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (n, data) in entries {
            z.start_file(*n, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(data).unwrap();
        }
        z.finish().unwrap();
        path
    }

    #[test]
    fn apk_manifest_and_v1_cert() {
        let cert = include_bytes!("testdata/test-cert.der").to_vec();
        // A PKCS#7 blob carries the certificate somewhere inside.
        let pkcs7 = [vec![0x30, 0x03, 0x02, 0x01, 0x01], cert.clone()].concat();
        let p = zip_file(
            "app.apk",
            &[
                (
                    "AndroidManifest.xml",
                    &axml("com.example.ledger", 182, "1.8.2"),
                ),
                ("META-INF/CERT.RSA", &pkcs7),
            ],
        );
        let info = parse(&p).unwrap();
        assert_eq!(info.kind, Kind::Apk);
        assert_eq!(info.package, "com.example.ledger");
        assert_eq!(info.version_code, Some(182));
        assert_eq!(info.version_name.as_deref(), Some("1.8.2"));
        assert_eq!(info.signing, vec!["v1"]);
        assert_eq!(
            info.cert_sha256.as_deref(),
            Some(fingerprint(&cert).as_str())
        );
        assert_eq!(info.sha256.len(), 64);
    }

    #[test]
    fn apk_without_signature_warns() {
        let p = zip_file("u.apk", &[("AndroidManifest.xml", &axml("a.b", 1, "1"))]);
        let info = parse(&p).unwrap();
        assert!(info.cert_sha256.is_none());
        assert!(info.warnings.iter().any(|w| w.starts_with("unsigned")));
    }

    #[test]
    fn v2_signer_cert() {
        let cert = b"CERTDER".to_vec();
        let lpv = |v: &[u8]| [(v.len() as u32).to_le_bytes().to_vec(), v.to_vec()].concat();
        let signed_data = [lpv(&[]), lpv(&lpv(&cert))].concat();
        let signer = lpv(&signed_data);
        let value = lpv(&lpv(&signer));
        assert_eq!(signer_cert(&value), Some(cert));
    }

    fn pb_len(field: u64, v: &[u8]) -> Vec<u8> {
        let mut out = vec![(field << 3 | 2) as u8];
        let mut n = v.len();
        loop {
            let b = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                out.push(b);
                break;
            }
            out.push(b | 0x80);
        }
        out.extend(v);
        out
    }

    #[test]
    fn aab_proto_manifest() {
        let a = |name: &str, value: &str| {
            pb_len(
                4,
                &[pb_len(2, name.as_bytes()), pb_len(3, value.as_bytes())].concat(),
            )
        };
        let el = [
            pb_len(3, b"manifest"),
            a("package", "com.example.ledger"),
            a("versionCode", "182"),
            a("versionName", "1.8.2"),
        ]
        .concat();
        let node = pb_len(1, &el);
        let p = zip_file("app.aab", &[("base/manifest/AndroidManifest.xml", &node)]);
        let info = parse(&p).unwrap();
        assert_eq!(info.kind, Kind::Aab);
        assert_eq!(info.package, "com.example.ledger");
        assert_eq!(info.version_code, Some(182));
        assert_eq!(info.version_name.as_deref(), Some("1.8.2"));
    }

    #[test]
    fn scan_and_pick_choose_the_build_to_send() {
        let dir = tempfile::tempdir().unwrap();
        for d in ["release", "node_modules", "release/deeper"] {
            std::fs::create_dir(dir.path().join(d)).unwrap();
        }
        for f in ["a.apk", "release/b.AAB", "release/notes.txt", "node_modules/c.apk", "release/deeper/d.apk"] {
            std::fs::write(dir.path().join(f), b"x").unwrap();
        }
        let mut names: Vec<_> = scan(dir.path()).into_iter().map(|(p, _)| p.file_name().unwrap().to_owned()).collect();
        names.sort();
        assert_eq!(names, ["a.apk", "b.AAB"]);

        let app = crate::apps::App { android_package: "com.acme.ledger".into(), ..Default::default() };
        let pkg = |name: &str, kind, package: &str, code| PackageInfo {
            file_name: name.into(), kind, package: package.into(), version_code: Some(code), ..Default::default()
        };
        // Newest first.
        let all = [
            pkg("app-debug.apk", Kind::Apk, "com.acme.ledger", 9),
            pkg("other.apk", Kind::Apk, "com.acme.other", 99),
            pkg("v8.apk", Kind::Apk, "com.acme.ledger", 8),
            pkg("v8-old.apk", Kind::Apk, "com.acme.ledger", 8),
            pkg("v8.aab", Kind::Aab, "com.acme.ledger", 8),
            pkg("v7.aab", Kind::Aab, "com.acme.ledger", 7),
        ];
        let name = |store: &str, list: &[PackageInfo]| pick(&app, store, list).map(|p| p.file_name.clone());
        assert_eq!(name("honor", &all).as_deref(), Some("v8.apk"));
        assert_eq!(name("google_play", &all).as_deref(), Some("v8.aab"));
        // A stale bundle never beats a newer APK.
        assert_eq!(name("google_play", &[all[2].clone(), all[5].clone()]).as_deref(), Some("v8.apk"));
        assert_eq!(name("app_store", &all), None);
        assert_eq!(name("honor", &all[1..2]), None);
    }

    #[test]
    fn harmony_app_and_hap() {
        let pack = br#"{"summary":{"app":{"bundleName":"com.example.ledger","version":{"code":1000002,"name":"1.0.2"}}}}"#;
        let info = parse(&zip_file("x.app", &[("pack.info", pack)])).unwrap();
        assert_eq!(
            (info.package.as_str(), info.version_code),
            ("com.example.ledger", Some(1000002))
        );
        let module =
            br#"{"app":{"bundleName":"com.example.ledger","versionCode":7,"versionName":"1.0.7"}}"#;
        let info = parse(&zip_file("x.hap", &[("module.json", module)])).unwrap();
        assert_eq!(info.version_name.as_deref(), Some("1.0.7"));
    }

    #[test]
    fn ipa_info_plist_and_profile() {
        let info_plist = br#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.example.ledger</string>
<key>CFBundleShortVersionString</key><string>1.8.2</string>
<key>CFBundleVersion</key><string>182</string>
<key>CFBundleName</key><string>Ledger</string></dict></plist>"#;
        let profile = br#"junk<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>
<key>Name</key><string>Ledger App Store</string>
<key>TeamIdentifier</key><array><string>ABCDE12345</string></array>
<key>ExpirationDate</key><date>2001-01-01T00:00:00Z</date></dict></plist>junk"#;
        let p = zip_file(
            "x.ipa",
            &[
                ("Payload/Ledger.app/Info.plist", info_plist),
                ("Payload/Ledger.app/embedded.mobileprovision", profile),
                ("Payload/Ledger.app/_CodeSignature/CodeResources", b"x"),
            ],
        );
        let info = parse(&p).unwrap();
        assert_eq!(info.package, "com.example.ledger");
        assert_eq!(info.version_code, Some(182));
        let pr = info.profile.unwrap();
        assert_eq!(
            (pr.team_id.as_str(), pr.kind.as_str(), pr.expired),
            ("ABCDE12345", "app_store", true)
        );
        assert!(info.warnings.iter().any(|w| w.contains("expired")));
    }

    #[test]
    fn fingerprints_compare_loosely() {
        assert!(same_fingerprint("ab:cd", "ABCD"));
        assert!(!same_fingerprint("", ""));
        assert!(!same_fingerprint("AB", "AC"));
    }

    #[test]
    fn rejects_other_files() {
        assert!(parse(Path::new("x.zip")).is_err());
    }
}

mod distribution;
