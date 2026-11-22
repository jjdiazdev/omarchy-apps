//! Unix-socket protocol between the CLI and the daemon (`docs/api/ipc.md`).

pub mod client;
pub mod protocol;
pub mod server;

use std::time::Duration;

use crate::storage::Paths;

/// Best effort: ask a running daemon to reload its settings. Does nothing when
/// no daemon is listening.
pub fn notify_reload(paths: &Paths) {
    let _ = client::send(
        &paths.socket_file(),
        &protocol::Request::ReloadSettings,
        Duration::from_millis(500),
    );
}
