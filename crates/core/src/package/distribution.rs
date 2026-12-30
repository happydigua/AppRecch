//! Read package identity without unpacking or executing an installer.
use super::*;
use flate2::read::ZlibDecoder;
use quick_xml::{events::Event, Reader};

fn items(
    xml: &[u8],
    tag: &[u8],
) -> Result<Vec<std::collections::BTreeMap<String, String>>, String> {
    let mut r = Reader::from_reader(xml);
    let mut found = Vec::new();
    loop {
        match r.read_event().map_err(|_| "Invalid package metadata")? {
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref().as_bytes() == tag => {
                let mut attrs = std::collections::BTreeMap::new();
                for a in e.attributes() {
                    let a = a.map_err(|_| "Invalid package attributes")?;
                    attrs.insert(
                        a.key.as_ref().to_string(),
                        a.normalized_value(quick_xml::XmlVersion::Implicit1_0)
                            .map_err(|_| "Invalid package value")?
                            .into_owned(),
                    );
                }
                found.push(attrs);
            }
            Event::Eof => break,
            _ => (),
        }
    }
    Ok(found)
}

pub(super) fn windows<R: Read + Seek>(
    z: &mut zip::ZipArchive<R>,
    info: &mut PackageInfo,
) -> Result<(), String> {
    let manifest = match info.kind {
        Kind::Msixbundle => "AppxMetadata/AppxBundleManifest.xml",
        _ => "AppxManifest.xml",
    };
    let bytes = super::read_entry(z, manifest)?;
    let identity = items(&bytes, b"Identity")?;
    let [id] = identity.as_slice() else {
        return Err("Expected a single Windows package identity".into());
    };
    info.package = id
        .get("Name")
        .filter(|s| !s.is_empty())
        .ok_or("Missing Windows package name")?
        .clone();
    let version = id.get("Version").ok_or("Missing Windows package version")?;
    let parts: Vec<_> = version
        .split('.')
        .map(str::parse::<u16>)
        .collect::<Result<_, _>>()
        .map_err(|_| "Invalid Windows version")?;
    if parts.len() != 4 {
        return Err("Invalid Windows version".into());
    }
    let numeric = parts.iter().fold(0u64, |v, &part| (v << 16) | part as u64);
    info.version_code = i64::try_from(numeric).ok();
    info.version_name = Some(version.clone());
    if let Ok(sig) = super::read_entry(z, "AppxSignature.p7x") {
        info.signing.push("AppxSignature.p7x".into());
        info.cert_sha256 = super::first_certificate(&sig).map(|v| super::fingerprint(&v));
    } else {
        info.warnings.push("Missing AppxSignature.p7x".into());
    }
    Ok(())
}

#[derive(Deserialize)]
struct Archive {
    toc: Folder,
}
#[derive(Deserialize)]
struct Folder {
    #[serde(default)]
    file: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    name: String,
    #[serde(default)]
    file: Vec<Entry>,
    data: Option<Data>,
}
#[derive(Deserialize)]
struct Data {
    offset: u64,
    length: u64,
    encoding: Option<Encoding>,
}
#[derive(Deserialize)]
struct Encoding {
    #[serde(rename = "@style")]
    style: String,
}
const LIMIT: u64 = 16 * 1024 * 1024;
fn limited(reader: impl Read) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    reader
        .take(LIMIT + 1)
        .read_to_end(&mut out)
        .map_err(|_| "Invalid XAR metadata")?;
    if out.len() as u64 > LIMIT {
        return Err("XAR metadata too large".into());
    }
    Ok(out)
}

/// Apple flat installer archives contain compressed PackageInfo XML under the product TOC.
pub(super) fn mac(r: &mut (impl Read + Seek), info: &mut PackageInfo) -> Result<(), String> {
    let mut head = [0; 28];
    r.read_exact(&mut head)
        .map_err(|_| "Incomplete XAR header")?;
    let start = u16::from_be_bytes([head[4], head[5]]) as u64;
    let len = u64::from_be_bytes(head[8..16].try_into().unwrap());
    if &head[..4] != b"xar!" || start < 28 || len > LIMIT {
        return Err("Invalid flat PKG".into());
    }
    r.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let toc = limited(ZlibDecoder::new(r.take(len)))?;
    let archive: Archive =
        quick_xml::de::from_reader(toc.as_slice()).map_err(|_| "Invalid PKG table of contents")?;
    let mut files = archive.toc.file;
    let mut found = std::collections::BTreeSet::new();
    while let Some(e) = files.pop() {
        files.extend(e.file);
        if e.name != "PackageInfo" {
            continue;
        }
        let Some(data) = e.data else { continue };
        if data.length > LIMIT {
            return Err("PackageInfo too large".into());
        }
        let at = (start + len)
            .checked_add(data.offset)
            .ok_or("Invalid PKG offset")?;
        r.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        let stream = r.take(data.length);
        let xml = match data.encoding.as_ref().map(|e| e.style.as_str()) {
            Some("application/x-gzip") => limited(ZlibDecoder::new(stream))?,
            Some("application/octet-stream") | None => limited(stream)?,
            _ => return Err("Unsupported PackageInfo compression".into()),
        };
        for b in items(&xml, b"bundle")? {
            let path = b.get("path").map(String::as_str).unwrap_or("");
            if !path.ends_with(".app") || path.contains(".app/") {
                continue;
            }
            if let (Some(id), Some(build), Some(short)) = (
                b.get("id").or(b.get("CFBundleIdentifier")),
                b.get("CFBundleVersion"),
                b.get("CFBundleShortVersionString"),
            ) {
                if !id.is_empty() && !short.is_empty() && !build.is_empty() {
                    found.insert((id.clone(), build.clone(), short.clone()));
                }
            }
        }
    }
    if found.len() != 1 {
        return Err("Expected one macOS app bundle with version and build identifiers".into());
    }
    let (id, build, short) = found.pop_first().unwrap();
    info.package = id;
    info.version_code = build.parse().ok();
    info.build_version = Some(build);
    info.version_name = Some(short);
    info.warnings
        .push("Verify the installer signature before submission".into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn windows_manifest_and_bundle_identity() {
        let d = tempfile::tempdir().unwrap();
        for ext in ["msix", "msixbundle", "appx"] {
            let path = d.path().join(format!("demo.{ext}"));
            let make = |xml: &str| {
                let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
                zip.start_file(
                    if ext == "msixbundle" {
                        "AppxMetadata/AppxBundleManifest.xml"
                    } else {
                        "AppxManifest.xml"
                    },
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
                zip.write_all(xml.as_bytes()).unwrap();
                zip.finish().unwrap();
            };
            make(r#"<Package><Identity Name="Demo.App" Version="1.2.3.4"/></Package>"#);
            let info = parse(&path).unwrap();
            assert_eq!(info.package, "Demo.App");
            assert_eq!(info.version_name.as_deref(), Some("1.2.3.4"));
            assert!(crate::precheck::accepted_kinds("microsoft").contains(&info.kind));
            make(r#"<Package><Identity Name="Demo.App" Version="9.99"/></Package>"#);
            assert!(parse(&path).is_err());
            make("<Package/>");
            assert!(parse(&path).is_err());
        }
    }
    #[test]
    fn flat_installer_preserves_build_and_rejects_ambiguous_apps() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("demo.pkg");
        let make = |count: usize| {
            let mut xml = String::from("<pkg-info>");
            for i in 0..count {
                xml.push_str(&format!(r#"<bundle path="App{i}.app" id="org.example.demo{i}" CFBundleShortVersionString="2.3" CFBundleVersion="2.3.42"/>"#));
            }
            xml.push_str("</pkg-info>");
            let toc=format!("<xar><toc><file><name>PackageInfo</name><data><offset>0</offset><length>{}</length></data></file></toc></xar>",xml.len());
            let mut enc =
                flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(toc.as_bytes()).unwrap();
            let compressed = enc.finish().unwrap();
            let mut body = b"xar!\0\x1c\0\x01".to_vec();
            body.extend_from_slice(&(compressed.len() as u64).to_be_bytes());
            body.extend_from_slice(&(toc.len() as u64).to_be_bytes());
            body.extend_from_slice(&[0; 4]);
            body.extend(compressed);
            body.extend(xml.bytes());
            std::fs::write(&path, body).unwrap();
        };
        make(1);
        let info = parse(&path).unwrap();
        assert_eq!(info.build_version.as_deref(), Some("2.3.42"));
        assert_eq!(info.version_code, None);
        assert_eq!(info.version_name.as_deref(), Some("2.3"));
        make(2);
        assert!(parse(&path).is_err());
        make(0);
        assert!(parse(&path).is_err());
        std::fs::write(&path, "invalid").unwrap();
        assert!(parse(&path).is_err());
    }
}
