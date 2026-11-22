//! `vozclip` entry point: parse the command line first, then dispatch.
//! Only the `daemon` command starts Tauri (guardrail 2).
use clap::Parser;
use std::process::ExitCode;
use vozclip_lib::cli::{self, Cli};

fn main() -> ExitCode {
    cli::run(Cli::parse())
}
