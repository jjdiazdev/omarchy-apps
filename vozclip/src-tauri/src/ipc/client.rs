//! CLI side of the socket. Triggers that need the daemon start it detached
//! when it is not running, then retry (cold path ≈ 170 ms in Phase 00).

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::protocol::{Request, Response};
use crate::errors::ErrorCode;

const SPAWN_WAIT: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(20);

/// Send one request and read the response.
pub fn send(socket: &Path, req: &Request, timeout: Duration) -> io::Result<Response> {
    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let mut line = serde_json::to_string(req).map_err(io::Error::other)?;
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    let mut resp = String::new();
    BufReader::new(&stream).read_line(&mut resp)?;
    serde_json::from_str(resp.trim()).map_err(io::Error::other)
}

/// True when the error means "no daemon is listening".
pub fn is_not_running(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
    )
}

/// Send `req`; if no daemon is running, call `spawn`, wait for the socket and
/// retry once.
pub fn send_or_spawn(
    socket: &Path,
    req: &Request,
    spawn: &dyn Fn() -> io::Result<()>,
) -> Result<Response, ErrorCode> {
    let timeout = Duration::from_secs(5);
    match send(socket, req, timeout) {
        Ok(r) => return Ok(r),
        Err(e) if is_not_running(&e) => {}
        Err(_) => return Err(ErrorCode::DaemonUnavailable),
    }
    spawn().map_err(|_| ErrorCode::DaemonUnavailable)?;
    let start = Instant::now();
    while start.elapsed() < SPAWN_WAIT {
        match send(socket, req, timeout) {
            Ok(r) => return Ok(r),
            Err(e) if is_not_running(&e) => std::thread::sleep(POLL),
            Err(_) => return Err(ErrorCode::DaemonUnavailable),
        }
    }
    Err(ErrorCode::DaemonUnavailable)
}

/// Start `vozclip daemon` detached from this terminal.
pub fn spawn_daemon() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    Command::new(exe)
        .arg("daemon")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::protocol::DaemonState;
    use crate::ipc::server::{ServeError, serve};
    use std::sync::Arc;
    use std::sync::Mutex;

    fn status_handler() -> crate::ipc::server::Handler {
        Arc::new(|req| match req {
            Request::Status => Response {
                state: Some(DaemonState::Idle),
                ..Response::ok()
            },
            _ => Response::ok(),
        })
    }

    #[test]
    fn round_trip_and_socket_mode() {
        use std::os::unix::fs::PermissionsExt;
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("d.sock");
        let _h = serve(&sock, status_handler()).unwrap();
        let r = send(&sock, &Request::Status, Duration::from_secs(1)).unwrap();
        assert_eq!(r.state, Some(DaemonState::Idle));
        let mode = std::fs::metadata(&sock).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn stale_socket_is_replaced_live_one_refused() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("d.sock");
        std::fs::write(&sock, b"stale").unwrap();
        let h = serve(&sock, status_handler()).unwrap();
        assert!(matches!(
            serve(&sock, status_handler()),
            Err(ServeError::AlreadyRunning)
        ));
        drop(h);
        assert!(!sock.exists());
    }

    #[test]
    fn unknown_command_gets_an_error_response() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("d.sock");
        let _h = serve(&sock, status_handler()).unwrap();
        let mut s = UnixStream::connect(&sock).unwrap();
        s.write_all(b"{\"cmd\":\"explode\"}\n").unwrap();
        let mut line = String::new();
        BufReader::new(&s).read_line(&mut line).unwrap();
        let r: Response = serde_json::from_str(line.trim()).unwrap();
        assert_eq!((r.ok, r.code), (false, Some(ErrorCode::InvalidInput)));
    }

    #[test]
    fn spawns_when_not_running_then_retries() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("d.sock");
        let holder: Arc<Mutex<Option<crate::ipc::server::ServerHandle>>> = Arc::default();
        let (s2, h2) = (sock.clone(), holder.clone());
        let spawn = move || {
            let (s3, h3) = (s2.clone(), h2.clone());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                *h3.lock().unwrap() = Some(serve(&s3, status_handler()).unwrap());
            });
            Ok(())
        };
        let r = send_or_spawn(&sock, &Request::Status, &spawn).unwrap();
        assert_eq!(r.state, Some(DaemonState::Idle));
    }

    #[test]
    fn spawn_that_never_listens_is_daemon_unavailable() {
        let t = tempfile::tempdir().unwrap();
        let sock = t.path().join("never.sock");
        let e = send_or_spawn(&sock, &Request::Start, &|| Ok(())).unwrap_err();
        assert_eq!(e, ErrorCode::DaemonUnavailable);
    }
}
