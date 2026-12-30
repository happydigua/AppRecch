//! Sensitive files are private from creation. Never chmod a user-selected parent.
use std::{fs, io::Write, path::Path};

pub fn directory(dir: &Path) -> Result<(), String> {
    if dir.as_os_str().is_empty() {
        return Ok(());
    }
    if dir.is_symlink() {
        return Err("Refusing a symlinked private directory".into());
    }
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(dir).map_err(|e| e.to_string())
}

pub fn protect(dir: &Path) -> Result<(), String> {
    directory(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_inner(path, bytes, false)
}

/// Export refuses to overwrite an existing file (including symlinks).
pub fn export(path: &Path, bytes: &[u8]) -> Result<(), String> {
    write_inner(path, bytes, true)
}

fn write_inner(path: &Path, bytes: &[u8], exclusive: bool) -> Result<(), String> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    directory(dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        f.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    f.write_all(bytes)
        .and_then(|_| f.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    let result = if exclusive {
        f.persist_noclobber(path)
    } else {
        f.persist(path)
    };
    result.map(|_| ()).map_err(|e| e.error.to_string())
}

pub fn id() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

/// Advisory lock, released automatically on process exit.
pub fn lock(path: &Path, wait: bool) -> Result<fs::File, String> {
    if let Some(dir) = path.parent() {
        directory(dir)?;
    }
    let mut opts = fs::OpenOptions::new();
    opts.read(true).write(true).create(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let file = opts.open(path).map_err(|e| e.to_string())?;
    if wait {
        file.lock().map_err(|e| e.to_string())?;
    } else {
        file.try_lock()
            .map_err(|_| "operation already in progress".to_string())?;
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_is_exclusive_and_private() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("result");
        export(&f, b"original").unwrap();
        assert!(export(&f, b"second").is_err());
        assert_eq!(fs::read(&f).unwrap(), b"original");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(f).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}
