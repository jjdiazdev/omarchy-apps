//! VozClip: hold-to-talk dictation for Omarchy.
//!
//! The binary parses the command line first. Only `daemon` starts Tauri; every
//! other command is plain Rust and runs without a display.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

pub mod audio;
pub mod cli;
pub mod controller;
pub mod daemon;
pub mod delivery;
pub mod errors;
pub mod ipc;
pub mod overlay;
pub mod platform;
pub mod secrets;
pub mod storage;
pub mod transcription;
