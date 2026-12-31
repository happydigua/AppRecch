//! Capture the actual files authorized for MCP upload. Recreate the snapshot
//! on confirmation and only give the vendor CLI that private, checked copy.
use super::automation::{local_dir, manifest_id, Outcome};
use super::{MiniProgram, Platform};
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

const UNSAFE: &str =
    "Use a clean WeChat build with app.json, no links, private files or out-of-tree directories.";
const LIMIT: u64 = 128 * 1024 * 1024;
#[derive(PartialEq)]
pub(super) struct Build {
    pub directory: std::path::PathBuf,
    resolved: std::path::PathBuf,
    pub files: u32,
    pub bytes: u64,
    hash: [u8; 32],
}

impl Build {
    pub fn capture(item: &MiniProgram, dest: Option<&Path>) -> Outcome<Self> {
        let project = local_dir(Path::new(&item.project_dir))?;
        let directory = if item.upload_dir.is_empty() {
            super::automation::auto_dir(Path::new(&item.project_dir))?
        } else {
            std::path::PathBuf::from(&item.upload_dir)
        };
        let dir = local_dir(&directory)?;
        if !dir.starts_with(&project) || !dir.join("app.json").is_file() {
            return Err(UNSAFE);
        }
        for folder in [&project, &dir] {
            if manifest_id(folder, Platform::Wechat)?.is_some_and(|id| id != item.app_id) {
                return Err(UNSAFE);
            }
        }
        let mut b = Self {
            directory,
            resolved: dir.clone(),
            files: 0,
            bytes: 0,
            hash: [0; 32],
        };
        let mut hash = Sha256::new();
        b.walk(&dir, Path::new(""), dest, &mut hash)?;
        b.hash = hash.finalize().into();
        Ok(b)
    }
    fn walk(
        &mut self,
        dir: &Path,
        rel: &Path,
        dest: Option<&Path>,
        hash: &mut Sha256,
    ) -> Outcome<()> {
        if rel.components().count() > 40 {
            return Err(UNSAFE);
        }
        let mut entries = fs::read_dir(dir.join(rel))
            .map_err(|_| UNSAFE)?
            .take(20001)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| UNSAFE)?;
        if entries.len() > 20000 {
            return Err(UNSAFE);
        }
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let leaf = entry.file_name();
            let name = leaf.to_str().ok_or(UNSAFE)?.to_ascii_lowercase();
            let path = rel.join(&leaf);
            let ty = entry.file_type().map_err(|_| UNSAFE)?;
            if ty.is_symlink() || (!ty.is_file() && !ty.is_dir()) {
                return Err(UNSAFE);
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                // Directory junctions can be reparse points without is_symlink().
                if entry.metadata().map_err(|_| UNSAFE)?.file_attributes() & 0x400 != 0 {
                    return Err(UNSAFE);
                }
            }
            if name.starts_with(".env")
                || name == ".npmrc"
                || name == "secrets.json"
                || name.starts_with("private.")
                || [
                    ".key",
                    ".pem",
                    ".p8",
                    ".jks",
                    ".p12",
                    ".pfx",
                    ".keystore",
                    ".mobileprovision",
                ]
                .iter()
                .any(|s| name.ends_with(s))
            {
                return Err(UNSAFE);
            }
            if name.starts_with('.')
                || name == "node_modules"
                || name == "project.private.config.json"
            {
                continue;
            }
            if name.contains('\\') || name.contains(':') || name.chars().any(char::is_control) {
                return Err(UNSAFE);
            }
            self.files += 1;
            if self.files > 20000 {
                return Err(UNSAFE);
            }
            let label = path.to_str().ok_or(UNSAFE)?.as_bytes();
            hash.update((label.len() as u64).to_le_bytes());
            hash.update(label);
            hash.update([u8::from(ty.is_dir())]);
            if ty.is_dir() {
                if let Some(d) = dest {
                    fs::create_dir(d.join(&path)).map_err(|_| UNSAFE)?;
                }
                self.walk(dir, &path, dest, hash)?;
                continue;
            }
            let file = fs::File::open(entry.path()).map_err(|_| UNSAFE)?;
            let meta = file.metadata().map_err(|_| UNSAFE)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if meta.nlink() != 1 {
                    return Err(UNSAFE);
                }
            }
            if !meta.is_file() || meta.len() > LIMIT - self.bytes {
                return Err(UNSAFE);
            }
            let mut content = Vec::new();
            file.take(meta.len() + 1)
                .read_to_end(&mut content)
                .map_err(|_| UNSAFE)?;
            if content.len() as u64 != meta.len()
                || content
                    .windows(b"PRIVATE KEY-----".len())
                    .any(|w| w == b"PRIVATE KEY-----")
            {
                return Err(UNSAFE);
            }
            if path == Path::new("app.json")
                && !serde_json::from_slice::<serde_json::Value>(&content)
                    .is_ok_and(|v| v.is_object())
            {
                return Err(UNSAFE);
            }
            if path == Path::new("project.config.json") {
                let json: serde_json::Value =
                    serde_json::from_slice(&content).map_err(|_| UNSAFE)?;
                for field in [
                    "miniprogramRoot",
                    "srcMiniprogramRoot",
                    "cloudfunctionRoot",
                    "pluginRoot",
                    "cloudbaseRoot",
                    "testRoot",
                ] {
                    if let Some(p) = json[field].as_str() {
                        if p.contains("..") || p.contains(['\\', ':']) || p.starts_with('/') {
                            return Err(UNSAFE);
                        }
                    }
                }
                if json.get("scripts").is_some()
                    || json["setting"]["useCompilerPlugins"]
                        .as_array()
                        .is_some_and(|a| !a.is_empty())
                {
                    return Err(UNSAFE);
                }
            }
            self.bytes += meta.len();
            hash.update(meta.len().to_le_bytes());
            hash.update(&content);
            if let Some(d) = dest {
                fs::write(d.join(path), content).map_err(|_| UNSAFE)?;
            }
        }
        Ok(())
    }
}
