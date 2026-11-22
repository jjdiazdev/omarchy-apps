//! External programs and the desktop environment. Every external call goes
//! through [`Runner`] with an argument array (never a shell) so tests can fake
//! it (directory conventions, rule 3).

pub mod env;
pub mod hypr_config;
pub mod hyprland;
pub mod keyring_health;

use std::io;
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

pub trait Runner: Send + Sync {
    /// Run and capture stdout/stderr.
    fn output(&self, program: &str, args: &[&str]) -> io::Result<Output>;
    /// Run, feeding `stdin`, and report success.
    fn run_with_stdin(&self, program: &str, args: &[&str], stdin: &[u8]) -> io::Result<bool>;
    /// Is `program` on `PATH`?
    fn exists(&self, program: &str) -> bool;
}

pub struct SystemRunner;

impl Runner for SystemRunner {
    fn output(&self, program: &str, args: &[&str]) -> io::Result<Output> {
        Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
    }

    fn run_with_stdin(&self, program: &str, args: &[&str], stdin: &[u8]) -> io::Result<bool> {
        use std::io::Write;
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        if let Some(mut s) = child.stdin.take() {
            s.write_all(stdin)?;
        }
        Ok(child.wait()?.success())
    }

    fn exists(&self, program: &str) -> bool {
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                let p = dir.join(program);
                std::fs::metadata(&p).is_ok_and(|m| {
                    use std::os::unix::fs::PermissionsExt;
                    m.is_file() && m.permissions().mode() & 0o111 != 0
                })
            })
        })
    }
}

/// Test runner: records every call and answers from a script.
#[derive(Default)]
pub struct FakeRunner {
    pub calls: Mutex<Vec<String>>,
    /// (program prefix, stdout) answers for `output`.
    pub outputs: Mutex<Vec<(String, String)>>,
    pub missing: Vec<String>,
    pub fail: Vec<String>,
}

impl FakeRunner {
    pub fn answer(self, prefix: &str, stdout: &str) -> Self {
        if let Ok(mut o) = self.outputs.lock() {
            o.push((prefix.to_string(), stdout.to_string()));
        }
        self
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }

    fn record(&self, program: &str, args: &[&str]) -> String {
        let line = std::iter::once(program)
            .chain(args.iter().copied())
            .collect::<Vec<_>>()
            .join(" ");
        if let Ok(mut c) = self.calls.lock() {
            c.push(line.clone());
        }
        line
    }
}

impl Runner for FakeRunner {
    fn output(&self, program: &str, args: &[&str]) -> io::Result<Output> {
        use std::os::unix::process::ExitStatusExt;
        let line = self.record(program, args);
        let fail = self.fail.iter().any(|f| line.starts_with(f.as_str()));
        let stdout = self
            .outputs
            .lock()
            .ok()
            .and_then(|o| {
                o.iter()
                    .find(|(p, _)| line.starts_with(p.as_str()))
                    .map(|(_, s)| s.clone())
            })
            .unwrap_or_default();
        Ok(Output {
            status: std::process::ExitStatus::from_raw(if fail { 1 << 8 } else { 0 }),
            stdout: stdout.into_bytes(),
            stderr: Vec::new(),
        })
    }

    fn run_with_stdin(&self, program: &str, args: &[&str], _stdin: &[u8]) -> io::Result<bool> {
        let line = self.record(program, args);
        Ok(!self.fail.iter().any(|f| line.starts_with(f.as_str())))
    }

    fn exists(&self, program: &str) -> bool {
        !self.missing.iter().any(|m| m == program)
    }
}
