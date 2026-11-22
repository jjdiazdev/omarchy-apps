//! File logger for the daemon: `$XDG_STATE_HOME/vozclip/logs/daemon.log`,
//! rotated at 1 MB, 5 files kept. Only records from this crate (Tauri and
//! library noise are filtered). Log lines carry kinds and codes only
//! (guardrail 5).

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_BYTES: u64 = 1024 * 1024;
const KEEP: usize = 5;

struct FileLogger {
    path: PathBuf,
    file: Mutex<Option<File>>,
    level: log::LevelFilter,
}

fn open(path: &Path) -> Option<File> {
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .open(path)
        .ok()
}

fn rotate(path: &Path) {
    for i in (1..KEEP).rev() {
        let _ = fs::rename(
            path.with_extension(format!("log.{i}")),
            path.with_extension(format!("log.{}", i + 1)),
        );
    }
    let _ = fs::rename(path, path.with_extension("log.1"));
}

impl log::Log for FileLogger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= self.level && m.target().starts_with("vozclip_lib")
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let Ok(mut guard) = self.file.lock() else {
            return;
        };
        if fs::metadata(&self.path).is_ok_and(|m| m.len() > MAX_BYTES) {
            *guard = None;
            rotate(&self.path);
        }
        if guard.is_none() {
            *guard = open(&self.path);
        }
        if let Some(f) = guard.as_mut() {
            let _ = writeln!(
                f,
                "{} {:<5} {}",
                crate::storage::history::now_iso(),
                r.level(),
                r.args()
            );
        }
    }

    fn flush(&self) {
        if let Ok(mut g) = self.file.lock()
            && let Some(f) = g.as_mut()
        {
            let _ = f.flush();
        }
    }
}

/// Install the logger. `VOZCLIP_LOG=debug` raises the level.
pub fn init(dir: &Path) {
    if crate::storage::paths::ensure_private_dir(dir).is_err() {
        return;
    }
    let level = match std::env::var("VOZCLIP_LOG").as_deref() {
        Ok("debug") => log::LevelFilter::Debug,
        _ => log::LevelFilter::Info,
    };
    let path = dir.join("daemon.log");
    let logger = FileLogger {
        file: Mutex::new(open(&path)),
        path,
        level,
    };
    if log::set_boxed_logger(Box::new(logger)).is_ok() {
        log::set_max_level(level);
    }
}
