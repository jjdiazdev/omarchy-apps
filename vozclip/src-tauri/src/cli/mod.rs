//! Command-line tree and thin handlers. No business logic here.
//!
//! Every command except `daemon` is plain Rust and must run without a display
//! (guardrail 2): nothing in this module may initialise GTK or Tauri.

pub mod args;
pub mod config;
#[cfg(feature = "dev")]
pub mod debug;
pub mod devices;
pub mod doctor;
pub mod history;
pub mod key;
pub mod language;
pub mod setup;
pub mod trigger;

use std::process::ExitCode;

use crate::ipc::protocol::Request;
pub use args::{Cli, Command};

/// Exit codes (contracts §3).
pub mod exit {
    pub const OK: u8 = 0;
    pub const FAILED: u8 = 1;
    pub const BAD_ARGS: u8 = 2;
}

/// Print a Spanish error to stderr and return the "failed" exit code.
pub fn fail(message: impl std::fmt::Display) -> ExitCode {
    eprintln!("Error: {message}");
    ExitCode::from(exit::FAILED)
}

/// Result of a terminal command: a Spanish message and success/failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub ok: bool,
    pub message: String,
}

impl Outcome {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
        }
    }

    pub fn fail(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
        }
    }

    /// Print to stdout (success) or stderr (failure) and return the exit code.
    pub fn print(&self) -> ExitCode {
        if self.ok {
            if !self.message.is_empty() {
                println!("{}", self.message);
            }
            ExitCode::from(exit::OK)
        } else {
            eprintln!("{}", self.message);
            ExitCode::from(exit::FAILED)
        }
    }
}

/// Ask a yes/no question on the terminal. Default is no.
pub fn confirm(question: &str) -> bool {
    use std::io::{BufRead, Write};
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    if std::io::stdin().lock().read_line(&mut line).is_err() {
        return false;
    }
    matches!(
        line.trim().to_lowercase().as_str(),
        "y" | "yes" | "s" | "si" | "sí" // input alias
    )
}

/// Dispatch a parsed command line.
pub fn run(cli: Cli) -> ExitCode {
    match cli.command {
        Command::Daemon => crate::daemon::run(),
        Command::Start => trigger::run(Some(Request::Start), false),
        Command::Stop => trigger::run(Some(Request::Stop), false),
        Command::Toggle => trigger::run(Some(Request::Toggle), false),
        Command::Cancel => trigger::run(Some(Request::Cancel), false),
        Command::Status(f) => trigger::run(Some(Request::Status), f.json),
        Command::Quit => trigger::run(Some(Request::Quit), false),
        Command::Key(cmd) => key::run(cmd),
        Command::Config(cmd) => config::run(cmd),
        Command::History(cmd) => history::run(cmd),
        Command::Devices(f) => devices::run(f.json),
        Command::Doctor(f) => doctor::run(f.json),
        Command::Setup(a) => setup::run(a),
        Command::Language { value } => language::run(value),
        #[cfg(feature = "dev")]
        Command::Debug(cmd) => debug::run(cmd),
    }
}
