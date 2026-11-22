//! Socket server run by the daemon: one request and one response per
//! connection. Socket mode `0600`; a stale socket file is replaced, a live one
//! means another daemon is running.

use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::protocol::{Request, Response};
use crate::errors::ErrorCode;

pub type Handler = Arc<dyn Fn(Request) -> Response + Send + Sync>;

#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    #[error("VozClip is already running")]
    AlreadyRunning,
    #[error("could not open the socket {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: io::Error,
    },
}

/// Removes the socket file when dropped.
pub struct ServerHandle {
    path: PathBuf,
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Bind `path` and serve requests on a background thread.
pub fn serve(path: &Path, handler: Handler) -> Result<ServerHandle, ServeError> {
    let io_err = |source| ServeError::Io {
        path: path.display().to_string(),
        source,
    };
    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            return Err(ServeError::AlreadyRunning);
        }
        fs::remove_file(path).map_err(io_err)?;
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(io_err)?;
    }
    let listener = UnixListener::bind(path).map_err(io_err)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(io_err)?;
    std::thread::Builder::new()
        .name("vozclip-ipc".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let h = handler.clone();
                let _ = std::thread::Builder::new()
                    .name("vozclip-ipc-conn".into())
                    .spawn(move || handle(stream, &h));
            }
        })
        .map_err(io_err)?;
    Ok(ServerHandle {
        path: path.to_path_buf(),
    })
}

fn handle(stream: UnixStream, handler: &Handler) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut line = String::new();
    let mut reader = BufReader::new(&stream);
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let response = match serde_json::from_str::<Request>(line.trim()) {
        Ok(req) => handler(req),
        Err(_) => Response::error(ErrorCode::InvalidInput),
    };
    let mut out = serde_json::to_string(&response).unwrap_or_else(|_| r#"{"ok":false}"#.into());
    out.push('\n');
    let mut w = &stream;
    let _ = w.write_all(out.as_bytes());
}
