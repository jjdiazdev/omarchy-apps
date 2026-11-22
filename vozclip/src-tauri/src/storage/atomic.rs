//! Crash-safe file writes: temp file → fsync → rename → fsync dir. Mode `0600`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::paths::ensure_private_dir;

/// Write `bytes` to `path` atomically with mode `0600`. The parent directory is
/// created `0700`. A crash leaves either the old file or the new one, plus at
/// most a stray `*.tmp-<pid>` file that readers ignore.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path without a directory"))?;
    ensure_private_dir(dir)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid file name"))?;
    let tmp = dir.join(format!("{name}.tmp-{}", std::process::id()));
    {
        let mut f = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)?;
    File::open(dir)?.sync_all()
}

/// Move an unreadable file aside as `<name>.corrupt-<unix-seconds>`.
pub fn quarantine(path: &Path) -> io::Result<()> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    fs::rename(path, path.with_file_name(format!("{name}.corrupt-{secs}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn writes_private_file_and_replaces() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("sub/x.json");
        write_private(&p, b"one").unwrap();
        write_private(&p, b"two").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let leftovers: Vec<_> = fs::read_dir(t.path().join("sub"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn quarantine_renames() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("s.json");
        fs::write(&p, "{").unwrap();
        quarantine(&p).unwrap();
        assert!(!p.exists());
        let moved = fs::read_dir(t.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("s.json.corrupt-")
            });
        assert!(moved);
    }
}
