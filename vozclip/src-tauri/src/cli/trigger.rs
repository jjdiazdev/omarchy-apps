//! Trigger commands (`start`, `stop`, `toggle`, `cancel`) and `status` /
//! `quit`. Triggers that begin a session start the daemon if needed.

use std::process::ExitCode;
use std::time::Duration;

use super::Outcome;
use crate::ipc::client::{is_not_running, send, send_or_spawn, spawn_daemon};
use crate::ipc::protocol::{Request, Response};
use crate::storage::Paths;

fn response(r: Response) -> Outcome {
    if r.ok {
        Outcome::ok("")
    } else {
        Outcome::fail(r.message.unwrap_or_else(|| "VozClip process error.".into()))
    }
}

pub fn trigger(paths: &Paths, req: Request) -> Outcome {
    let sock = paths.socket_file();
    match req {
        // Begin a session: start the daemon if it is not running.
        Request::Start | Request::Toggle => match send_or_spawn(&sock, &req, &spawn_daemon) {
            Ok(r) => response(r),
            Err(code) => Outcome::fail(code.message(None)),
        },
        // Nothing to stop or cancel without a daemon.
        _ => match send(&sock, &req, Duration::from_secs(5)) {
            Ok(r) => response(r),
            Err(e) if is_not_running(&e) => Outcome::ok(""),
            Err(e) => Outcome::fail(format!("Could not talk to VozClip: {e}")),
        },
    }
}

pub fn status(paths: &Paths, json: bool) -> Outcome {
    match send(
        &paths.socket_file(),
        &Request::Status,
        Duration::from_secs(2),
    ) {
        Ok(r) if json => Outcome::ok(serde_json::to_string_pretty(&r).unwrap_or_default()),
        Ok(r) => {
            let state = r.state.map(|s| s.label()).unwrap_or("unknown");
            let up = r.uptime_s.unwrap_or(0);
            let key = if r.has_key == Some(true) {
                "stored"
            } else {
                "not set"
            };
            let lang =
                crate::storage::settings::language_name(r.language.as_deref().unwrap_or("en"));
            Outcome::ok(format!(
                "VozClip is running: {state}. Up for {} min. API key: {key}. Dictation language: {lang}.",
                up / 60
            ))
        }
        Err(e) if is_not_running(&e) => {
            if json {
                Outcome::fail(r#"{"ok":false,"running":false}"#)
            } else {
                Outcome::fail(
                    "VozClip is not running. It starts with the shortcut, or with: vozclip daemon",
                )
            }
        }
        Err(e) => Outcome::fail(format!("Could not talk to VozClip: {e}")),
    }
}

pub fn quit(paths: &Paths) -> Outcome {
    match send(&paths.socket_file(), &Request::Quit, Duration::from_secs(2)) {
        Ok(_) => Outcome::ok("VozClip stopped."),
        Err(e) if is_not_running(&e) => Outcome::ok("VozClip was not running."),
        Err(e) => Outcome::fail(format!("Could not talk to VozClip: {e}")),
    }
}

pub fn run(req: Option<Request>, json: bool) -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => return Outcome::fail(e.to_string()).print(),
    };
    match req {
        Some(Request::Status) => status(&paths, json),
        Some(Request::Quit) => quit(&paths),
        Some(r) => trigger(&paths, r),
        None => Outcome::fail("empty command"),
    }
    .print()
}
