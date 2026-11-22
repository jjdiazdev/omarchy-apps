//! XDG locations (contracts §2). Directories are created `0700` on demand.

use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const APP: &str = "vozclip";

/// Root directories used by the app. Built from the XDG environment, or from a
/// single root in tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config: PathBuf,
    pub data: PathBuf,
    pub state: PathBuf,
    pub runtime: PathBuf,
}

impl Paths {
    /// Resolve from `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME` and
    /// `XDG_RUNTIME_DIR`, with the usual `~/.config`, `~/.local/share`,
    /// `~/.local/state` fallbacks. The runtime dir falls back to the cache dir.
    pub fn from_env() -> io::Result<Self> {
        let home = dirs::home_dir()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
        let env_dir = |var: &str| {
            std::env::var_os(var)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
        };
        let config = env_dir("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let data = env_dir("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let state = env_dir("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state"));
        let runtime = env_dir("XDG_RUNTIME_DIR")
            .or_else(|| env_dir("XDG_CACHE_HOME"))
            .unwrap_or_else(|| home.join(".cache"));
        Ok(Self {
            config: config.join(APP),
            data: data.join(APP),
            state: state.join(APP),
            runtime: runtime.join(APP),
        })
    }

    /// Everything under one directory (tests).
    pub fn under(root: &Path) -> Self {
        Self {
            config: root.join("config"),
            data: root.join("data"),
            state: root.join("state"),
            runtime: root.join("runtime"),
        }
    }

    pub fn settings_file(&self) -> PathBuf {
        self.config.join("settings.json")
    }

    pub fn history_file(&self) -> PathBuf {
        self.data.join("history.json")
    }

    pub fn recordings_dir(&self) -> PathBuf {
        self.runtime.join("recordings")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.state.join("logs")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.state.join("backups")
    }

    /// The daemon socket lives directly in the runtime dir's parent
    /// (`$XDG_RUNTIME_DIR/vozclip.sock`, contracts §1).
    pub fn socket_file(&self) -> PathBuf {
        let parent = self.runtime.parent().unwrap_or(&self.runtime);
        parent.join(format!("{APP}.sock"))
    }
}

/// Create `dir` (and parents) and set it to `0700`.
pub fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_root_layout() {
        let p = Paths::under(Path::new("/r"));
        assert_eq!(p.settings_file(), Path::new("/r/config/settings.json"));
        assert_eq!(p.history_file(), Path::new("/r/data/history.json"));
        assert_eq!(p.socket_file(), Path::new("/r/vozclip.sock"));
    }

    #[test]
    fn private_dir_mode() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("a/b");
        ensure_private_dir(&d).unwrap();
        let mode = fs::metadata(&d).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }
}
