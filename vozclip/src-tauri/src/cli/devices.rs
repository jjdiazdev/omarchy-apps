//! `vozclip devices`: list microphones (filtered, default first).

use std::process::ExitCode;

use super::Outcome;
use crate::audio::devices::{self, InputDevice};

pub fn format(list: &[InputDevice], json: bool) -> Outcome {
    if json {
        return Outcome::ok(serde_json::to_string_pretty(list).unwrap_or_default());
    }
    if list.is_empty() {
        return Outcome::fail(crate::errors::ErrorCode::NoDevice.message(None));
    }
    let mut lines: Vec<String> = list
        .iter()
        .map(|d| {
            let mark = if d.is_default { "  (default)" } else { "" };
            format!("{}  {}{mark}", d.id, d.name)
        })
        .collect();
    lines.push(String::new());
    lines.push("Pick one with: vozclip config set inputDevice <id>".into());
    Outcome::ok(lines.join("\n"))
}

pub fn run(json: bool) -> ExitCode {
    match devices::list() {
        Ok(l) => format(&l, json),
        Err(e) => Outcome::fail(crate::controller::audio_code(&e).message(None)),
    }
    .print()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_the_default_and_explains_how_to_choose() {
        let l = vec![
            InputDevice {
                id: "alsa:default".into(),
                name: "PipeWire".into(),
                is_default: true,
            },
            InputDevice {
                id: "alsa:pipewire".into(),
                name: "PipeWire Sound Server".into(),
                is_default: false,
            },
        ];
        let o = format(&l, false);
        assert!(o.ok && o.message.contains("alsa:default  PipeWire  (default)"));
        assert!(o.message.contains("config set inputDevice"));
        assert!(!format(&[], false).ok);
    }
}
