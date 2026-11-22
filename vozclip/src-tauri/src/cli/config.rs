//! `vozclip config …`: read and change settings from the terminal.

use std::process::ExitCode;

use serde_json::{Value, json};

use super::Outcome;
use super::args::ConfigCommand;
use crate::storage::Paths;
use crate::storage::settings::{self, KEYS, Kind, Settings};

fn show(v: &Value) -> String {
    match v {
        Value::String(s) if s.is_empty() => "\"\"".into(),
        Value::String(s) => s.clone(),
        Value::Null => "default".into(),
        other => other.to_string(),
    }
}

fn range(kind: Kind) -> String {
    match kind {
        Kind::Bool => "true/false".into(),
        Kind::Int { min, max } => format!("{min}-{max}"),
        Kind::Opacity => "0.2-0.9 or default".into(),
        Kind::Text { max_len } => format!("text, max. {max_len}"),
        Kind::Language => "en / es".into(),
    }
}

pub fn list(paths: &Paths, json_out: bool) -> Outcome {
    let (s, d) = (settings::load(paths), Settings::default());
    if json_out {
        let rows: Vec<Value> = KEYS
            .iter()
            .map(|k| {
                json!({
                    "key": k.key,
                    "value": s.get(k.key).unwrap_or(Value::Null),
                    "default": d.get(k.key).unwrap_or(Value::Null),
                    "range": range(k.kind),
                    "help": k.help,
                })
            })
            .collect();
        return Outcome::ok(serde_json::to_string_pretty(&rows).unwrap_or_default());
    }
    let width = KEYS.iter().map(|k| k.key.len()).max().unwrap_or(0);
    let lines: Vec<String> = KEYS
        .iter()
        .map(|k| {
            let value = show(&s.get(k.key).unwrap_or(Value::Null));
            let default = show(&d.get(k.key).unwrap_or(Value::Null));
            format!(
                "{:<width$}  {value}\n{:<width$}  {} · default: {default} · {}",
                k.key,
                "",
                k.help,
                range(k.kind)
            )
        })
        .collect();
    Outcome::ok(lines.join("\n"))
}

pub fn get(paths: &Paths, key: &str) -> Outcome {
    match settings::load(paths).get(key) {
        Ok(v) => Outcome::ok(show(&v)),
        Err(e) => Outcome::fail(e.to_string()),
    }
}

pub fn set(paths: &Paths, key: &str, value: &str) -> Outcome {
    set_checked(paths, key, value, &|| {
        crate::audio::devices::list()
            .map(|l| l.into_iter().map(|d| d.id).collect())
            .unwrap_or_default()
    })
}

/// `set`, validating `inputDevice` against the device ids from `devices`.
pub fn set_checked(
    paths: &Paths,
    key: &str,
    value: &str,
    devices: &dyn Fn() -> Vec<String>,
) -> Outcome {
    if key == "inputDevice" && value.trim() != "default" {
        let ids = devices();
        if !ids.iter().any(|id| id == value.trim()) {
            return Outcome::fail(format!(
                "No microphone '{}'. See the list with: vozclip devices",
                value.trim()
            ));
        }
    }
    let mut s = settings::load(paths);
    let out = match s.set(key, value) {
        Ok(o) => o,
        Err(e) => return Outcome::fail(e.to_string()),
    };
    if let Err(e) = settings::save(paths, &s) {
        return Outcome::fail(e.to_string());
    }
    crate::ipc::notify_reload(paths);
    let now = show(&s.get(key).unwrap_or(Value::Null));
    if out.clamped {
        Outcome::ok(format!("{key} = {now} (adjusted to the allowed range)"))
    } else {
        Outcome::ok(format!("{key} = {now}"))
    }
}

pub fn reset(paths: &Paths, key: Option<&str>) -> Outcome {
    let mut s = settings::load(paths);
    if let Err(e) = s.reset(key) {
        return Outcome::fail(e.to_string());
    }
    if let Err(e) = settings::save(paths, &s) {
        return Outcome::fail(e.to_string());
    }
    crate::ipc::notify_reload(paths);
    match key {
        Some(k) => Outcome::ok(format!(
            "{k} = {} (default)",
            show(&s.get(k).unwrap_or(Value::Null))
        )),
        None => Outcome::ok("All settings are back to their defaults."),
    }
}

pub fn run(cmd: ConfigCommand) -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => return Outcome::fail(e.to_string()).print(),
    };
    let outcome = match cmd {
        ConfigCommand::List(f) => list(&paths, f.json),
        ConfigCommand::Get { key } => get(&paths, &key),
        ConfigCommand::Set { key, value } => set(&paths, &key, &value),
        ConfigCommand::Reset { key } => reset(&paths, key.as_deref()),
        ConfigCommand::Path => Outcome::ok(paths.settings_file().display().to_string()),
    };
    outcome.print()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> (tempfile::TempDir, Paths) {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::under(t.path());
        (t, p)
    }

    #[test]
    fn set_get_round_trip_for_every_key() {
        let (_t, p) = paths();
        for (k, v, want) in [
            ("language", "spanish", "es"),
            ("commandMode", "no", "false"),
            ("autoInsert", "off", "false"),
            ("insertDelayMs", "150", "150"),
            ("maxDurationS", "60", "60"),
            ("inputDevice", "default", "default"),
            ("overlayOpacity", "0.6", "0.6"),
            ("historyLimit", "0", "0"),
            ("vocabulary", "Hyprland, Omarchy", "Hyprland, Omarchy"),
        ] {
            assert!(set(&p, k, v).ok, "{k}");
            assert_eq!(get(&p, k).message, want, "{k}");
        }
    }

    #[test]
    fn input_device_is_validated_against_the_list() {
        let (_t, p) = paths();
        let list = || vec!["alsa:default".to_string(), "alsa:pipewire".to_string()];
        assert!(set_checked(&p, "inputDevice", "alsa:pipewire", &list).ok);
        assert_eq!(get(&p, "inputDevice").message, "alsa:pipewire");
        let o = set_checked(&p, "inputDevice", "alsa:nope", &list);
        assert!(!o.ok && o.message.contains("devices"));
        assert!(set_checked(&p, "inputDevice", "default", &|| vec![]).ok);
    }

    #[test]
    fn clamping_is_reported() {
        let (_t, p) = paths();
        let o = set(&p, "insertDelayMs", "99999");
        assert!(o.ok && o.message.contains("1000") && o.message.contains("adjusted"));
    }

    #[test]
    fn unknown_key_lists_valid_ones_and_writes_nothing() {
        let (_t, p) = paths();
        let o = set(&p, "theme", "dark");
        assert!(!o.ok && o.message.contains("historyLimit"));
        assert!(!p.settings_file().exists());
    }

    #[test]
    fn reset_restores_defaults() {
        let (_t, p) = paths();
        set(&p, "historyLimit", "5");
        assert!(reset(&p, Some("historyLimit")).message.contains("50"));
        set(&p, "language", "es");
        reset(&p, None);
        assert_eq!(get(&p, "language").message, "en");
    }

    #[test]
    fn list_shows_every_key_and_json_parses() {
        let (_t, p) = paths();
        let text = list(&p, false).message;
        for k in KEYS {
            assert!(text.contains(k.key));
        }
        let rows: Vec<Value> = serde_json::from_str(&list(&p, true).message).unwrap();
        assert_eq!(rows.len(), KEYS.len());
    }
}
