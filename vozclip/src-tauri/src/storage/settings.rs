//! Settings store (contracts §5). Rules follow Android `src/data/schemas.ts`
//! @ v1.4.0 (`migrateSettings`: field-by-field fallback to defaults, clamps),
//! adapted to the desktop fields.

use std::fs;
use std::io;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::atomic::{quarantine, write_private};
use super::paths::Paths;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub schema_version: u32,
    pub language: String,
    pub command_mode: bool,
    pub auto_insert: bool,
    pub insert_delay_ms: u32,
    /// Keep recording this long after release so the last word is not cut.
    pub stop_tail_ms: u32,
    pub max_duration_s: u32,
    pub input_device: String,
    pub overlay_opacity: Option<f64>,
    pub history_limit: u32,
    pub vocabulary: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            language: "en".into(),
            command_mode: true,
            auto_insert: true,
            insert_delay_ms: 200,
            stop_tail_ms: 300,
            max_duration_s: 180,
            input_device: "default".into(),
            overlay_opacity: None,
            history_limit: 50,
            vocabulary: String::new(),
        }
    }
}

/// Description of one editable key, for `config list`.
#[derive(Debug, Clone, Copy)]
pub struct KeySpec {
    pub key: &'static str,
    pub kind: Kind,
    pub help: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Bool,
    Int {
        min: u32,
        max: u32,
    },
    Opacity,
    Text {
        max_len: usize,
    },
    /// One of the dictation languages (`en`, `es`).
    Language,
}

/// Dictation languages sent to Deepgram (ADR-0011): (code, English name).
pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("es", "Spanish")];

/// Normalise a language typed by the user: codes and names in English or
/// Spanish (`es`, `spanish`, `español`, `ES`…). `None` if unsupported.
pub fn parse_language(raw: &str) -> Option<&'static str> {
    match raw.trim().to_lowercase().as_str() {
        "en" | "english" | "inglés" | "ingles" => Some("en"), // input alias
        "es" | "spanish" | "español" | "espanol" => Some("es"), // input alias
        _ => None,
    }
}

/// English name of a language code (`es` → `Spanish`).
pub fn language_name(code: &str) -> &'static str {
    LANGUAGES
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, n)| *n)
        .unwrap_or("English")
}

pub const KEYS: &[KeySpec] = &[
    KeySpec {
        key: "language",
        kind: Kind::Language,
        help: "Dictation language: en (English) or es (Spanish)",
    },
    KeySpec {
        key: "commandMode",
        kind: Kind::Bool,
        help: "Lowercase first letter and no final period",
    },
    KeySpec {
        key: "autoInsert",
        kind: Kind::Bool,
        help: "Type the text; if false, copy it to the clipboard",
    },
    KeySpec {
        key: "insertDelayMs",
        kind: Kind::Int { min: 0, max: 1000 },
        help: "Wait before typing (ms)",
    },
    KeySpec {
        key: "stopTailMs",
        kind: Kind::Int { min: 0, max: 1000 },
        help: "Keep recording after release so the last word is not cut (ms)",
    },
    KeySpec {
        key: "maxDurationS",
        kind: Kind::Int { min: 10, max: 600 },
        help: "Maximum length of a dictation (s)",
    },
    KeySpec {
        key: "inputDevice",
        kind: Kind::Text { max_len: 256 },
        help: "Microphone: 'default' or an id from `devices`",
    },
    KeySpec {
        key: "overlayOpacity",
        kind: Kind::Opacity,
        help: "Veil opacity (0.2-0.9) or 'default' (theme)",
    },
    KeySpec {
        key: "historyLimit",
        kind: Kind::Int { min: 0, max: 500 },
        help: "Dictations kept in the history (0 = none)",
    },
    KeySpec {
        key: "vocabulary",
        kind: Kind::Text { max_len: 2000 },
        help: "Extra key terms for Deepgram, separated by , ; or newline",
    },
];

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("unknown setting '{key}'. Valid settings: {valid}")]
    UnknownKey { key: String, valid: String },
    #[error("invalid value for '{key}': expected {expected}")]
    InvalidValue { key: String, expected: String },
    #[error("could not save the settings to {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: io::Error,
    },
}

/// Result of `set_key`: whether the value had to be clamped into range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetOutcome {
    pub clamped: bool,
}

fn spec(key: &str) -> Result<&'static KeySpec, SettingsError> {
    KEYS.iter()
        .find(|s| s.key == key)
        .ok_or_else(|| SettingsError::UnknownKey {
            key: key.to_string(),
            valid: KEYS.iter().map(|s| s.key).collect::<Vec<_>>().join(", "),
        })
}

fn clamp_int(v: f64, min: u32, max: u32) -> (u32, bool) {
    let r = v.round().clamp(min as f64, max as f64);
    (r as u32, (r - v.round()).abs() > f64::EPSILON)
}

fn clamp_opacity(v: f64) -> (f64, bool) {
    let r = v.clamp(0.2, 0.9);
    (r, (r - v).abs() > f64::EPSILON)
}

fn truncate(s: &str, max_len: usize) -> String {
    s.chars().take(max_len).collect()
}

/// Turn any JSON value (older schema, hand-edited, partial) into valid
/// settings. Every field falls back to its default on its own.
pub fn migrate(raw: &Value) -> Settings {
    let d = Settings::default();
    let Some(o) = raw.as_object() else { return d };
    let string = |k: &str, max: usize| {
        o.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| truncate(s, max))
    };
    let boolean = |k: &str| o.get(k).and_then(Value::as_bool);
    let int = |k: &str, min, max| {
        o.get(k)
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .map(|v| clamp_int(v, min, max).0)
    };
    Settings {
        schema_version: SCHEMA_VERSION,
        language: o
            .get("language")
            .and_then(Value::as_str)
            .and_then(parse_language)
            .map(str::to_string)
            .unwrap_or(d.language),
        command_mode: boolean("commandMode").unwrap_or(d.command_mode),
        auto_insert: boolean("autoInsert").unwrap_or(d.auto_insert),
        insert_delay_ms: int("insertDelayMs", 0, 1000).unwrap_or(d.insert_delay_ms),
        stop_tail_ms: int("stopTailMs", 0, 1000).unwrap_or(d.stop_tail_ms),
        max_duration_s: int("maxDurationS", 10, 600).unwrap_or(d.max_duration_s),
        input_device: string("inputDevice", 256).unwrap_or(d.input_device),
        overlay_opacity: o
            .get("overlayOpacity")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite())
            .map(|v| clamp_opacity(v).0),
        history_limit: int("historyLimit", 0, 500).unwrap_or(d.history_limit),
        vocabulary: o
            .get("vocabulary")
            .and_then(Value::as_str)
            .map(|s| truncate(s, 2000))
            .unwrap_or(d.vocabulary),
    }
}

/// Parse a boolean typed on the command line.
pub fn parse_bool(raw: &str) -> Option<bool> {
    match raw.trim().to_lowercase().as_str() {
        "true" | "yes" | "sí" | "si" | "on" | "1" => Some(true), // input alias
        "false" | "no" | "off" | "0" => Some(false),
        _ => None,
    }
}

impl Settings {
    /// Current value of a key as JSON (for `config get/list`).
    pub fn get(&self, key: &str) -> Result<Value, SettingsError> {
        spec(key)?;
        let v = serde_json::to_value(self).unwrap_or(Value::Null);
        Ok(v.get(key).cloned().unwrap_or(Value::Null))
    }

    /// Set a key from its command-line text. Numbers are clamped into range.
    pub fn set(&mut self, key: &str, raw: &str) -> Result<SetOutcome, SettingsError> {
        let s = spec(key)?;
        let invalid = |expected: &str| SettingsError::InvalidValue {
            key: key.to_string(),
            expected: expected.to_string(),
        };
        let mut clamped = false;
        let value: Value = match s.kind {
            Kind::Bool => {
                json!(parse_bool(raw).ok_or_else(|| invalid("true/false (yes/no, on/off)"))?)
            }
            Kind::Int { min, max } => {
                let n: f64 = raw
                    .trim()
                    .parse()
                    .ok()
                    .filter(|v: &f64| v.is_finite())
                    .ok_or_else(|| invalid(&format!("a number between {min} and {max}")))?;
                let (v, c) = clamp_int(n, min, max);
                clamped = c;
                json!(v)
            }
            Kind::Opacity => {
                let t = raw.trim().to_lowercase();
                if t == "default" || t == "null" {
                    Value::Null
                } else {
                    let n: f64 = t
                        .parse()
                        .ok()
                        .filter(|v: &f64| v.is_finite())
                        .ok_or_else(|| invalid("a number between 0.2 and 0.9, or 'default'"))?;
                    let (v, c) = clamp_opacity(n);
                    clamped = c;
                    json!(v)
                }
            }
            Kind::Language => {
                json!(parse_language(raw).ok_or_else(|| invalid("en (English) or es (Spanish)"))?)
            }
            Kind::Text { max_len } => {
                let t = if key == "vocabulary" {
                    raw.to_string()
                } else {
                    raw.trim().to_string()
                };
                if t.is_empty() && key != "vocabulary" {
                    return Err(invalid("a non-empty text"));
                }
                clamped = t.chars().count() > max_len;
                json!(truncate(&t, max_len))
            }
        };
        let mut obj: Map<String, Value> = match serde_json::to_value(&*self) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        };
        obj.insert(key.to_string(), value);
        *self = migrate(&Value::Object(obj));
        Ok(SetOutcome { clamped })
    }

    /// Restore one key, or every key, to its default.
    pub fn reset(&mut self, key: Option<&str>) -> Result<(), SettingsError> {
        let d = Settings::default();
        match key {
            None => *self = d,
            Some(k) => {
                let default = d.get(k)?;
                let mut obj = match serde_json::to_value(&*self) {
                    Ok(Value::Object(m)) => m,
                    _ => Map::new(),
                };
                obj.insert(k.to_string(), default);
                *self = migrate(&Value::Object(obj));
            }
        }
        Ok(())
    }
}

/// Load settings. A missing file gives the defaults (nothing is written). An
/// unreadable file is moved aside (`settings.json.corrupt-<ts>`) and the
/// defaults are returned.
pub fn load(paths: &Paths) -> Settings {
    let file = paths.settings_file();
    let Ok(text) = fs::read_to_string(&file) else {
        return Settings::default();
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(v) => migrate(&v),
        Err(_) => {
            let _ = quarantine(&file);
            Settings::default()
        }
    }
}

/// Save settings atomically (`0600`).
pub fn save(paths: &Paths, settings: &Settings) -> Result<(), SettingsError> {
    let file = paths.settings_file();
    let mut text = serde_json::to_string_pretty(settings).unwrap_or_default();
    text.push('\n');
    write_private(&file, text.as_bytes()).map_err(|source| SettingsError::Io {
        path: file.display().to_string(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn defaults_for_missing_or_non_object_input() {
        assert_eq!(migrate(&Value::Null), Settings::default());
        assert_eq!(migrate(&json!([1, 2])), Settings::default());
        assert_eq!(migrate(&json!("x")), Settings::default());
    }

    #[test]
    fn keeps_valid_fields_and_fills_the_rest() {
        let s = migrate(&json!({ "language": "es", "autoInsert": false }));
        assert_eq!(s.language, "es");
        assert!(!s.auto_insert);
        assert!(s.command_mode);
        assert_eq!(s.history_limit, 50);
    }

    #[test]
    fn replaces_invalid_values_with_defaults() {
        let s = migrate(&json!({
            "language": "", "commandMode": "yes", "insertDelayMs": "fast",
            "historyLimit": null, "inputDevice": 3, "overlayOpacity": "x"
        }));
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn clamps_numeric_ranges() {
        let s = migrate(&json!({
            "insertDelayMs": 5000, "maxDurationS": 1, "historyLimit": 9999, "overlayOpacity": 0.05,
            "stopTailMs": 4000
        }));
        assert_eq!(s.insert_delay_ms, 1000);
        assert_eq!(s.stop_tail_ms, 1000);
        assert_eq!(s.max_duration_s, 10);
        assert_eq!(s.history_limit, 500);
        assert_eq!(s.overlay_opacity, Some(0.2));
    }

    #[test]
    fn drops_unknown_fields_and_old_android_ones() {
        let s = migrate(&json!({ "blurStrength": 0.5, "groqKey": "x", "language": "es" }));
        let v = serde_json::to_value(&s).unwrap();
        assert!(v.get("blurStrength").is_none() && v.get("groqKey").is_none());
    }

    #[test]
    fn set_parses_types_and_reports_clamping() {
        let mut s = Settings::default();
        assert_eq!(
            s.set("commandMode", "no").unwrap(),
            SetOutcome { clamped: false }
        );
        assert!(!s.command_mode);
        assert!(s.set("insertDelayMs", "2000").unwrap().clamped);
        assert_eq!(s.insert_delay_ms, 1000);
        assert!(!s.set("stopTailMs", "0").unwrap().clamped);
        assert_eq!(s.stop_tail_ms, 0);
        s.set("overlayOpacity", "0.5").unwrap();
        assert_eq!(s.overlay_opacity, Some(0.5));
        s.set("overlayOpacity", "default").unwrap();
        assert_eq!(s.overlay_opacity, None);
        s.set("vocabulary", "Hyprland, Omarchy").unwrap();
        assert_eq!(s.vocabulary, "Hyprland, Omarchy");
    }

    #[test]
    fn set_rejects_unknown_keys_and_bad_values() {
        let mut s = Settings::default();
        let e = s.set("colour", "red").unwrap_err().to_string();
        assert!(e.contains("language") && e.contains("historyLimit"));
        assert!(s.set("autoInsert", "maybe").is_err());
        assert!(s.set("historyLimit", "many").is_err());
        assert!(s.set("language", "  ").is_err());
    }

    #[test]
    fn dictation_language_defaults_to_english_and_accepts_spanish() {
        assert_eq!(Settings::default().language, "en");
        assert_eq!(Settings::default().stop_tail_ms, 300);
        let mut s = Settings::default();
        for (raw, want) in [
            ("es", "es"),
            ("Spanish", "es"),
            ("español", "es"),
            ("EN", "en"),
            ("inglés", "en"),
        ] {
            s.set("language", raw).unwrap();
            assert_eq!(s.language, want, "{raw}");
        }
        let e = s.set("language", "fr").unwrap_err().to_string();
        assert!(e.contains("en (English) or es (Spanish)"));
        // Old or hand-edited files: Spanish kept, anything else → English.
        assert_eq!(migrate(&json!({ "language": "es" })).language, "es");
        assert_eq!(migrate(&json!({ "language": "multi" })).language, "en");
        assert_eq!(language_name("es"), "Spanish");
        assert_eq!(language_name("xx"), "English");
    }

    #[test]
    fn reset_one_and_all() {
        let mut s = Settings::default();
        s.set("historyLimit", "3").unwrap();
        s.set("language", "es").unwrap();
        s.reset(Some("historyLimit")).unwrap();
        assert_eq!(s.history_limit, 50);
        assert_eq!(s.language, "es");
        s.reset(None).unwrap();
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn every_key_has_a_value() {
        let s = Settings::default();
        for k in KEYS {
            assert!(s.get(k.key).is_ok(), "{}", k.key);
        }
    }

    #[test]
    fn save_load_round_trip_with_private_mode() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::under(t.path());
        let mut s = Settings::default();
        s.set("language", "es").unwrap();
        save(&p, &s).unwrap();
        assert_eq!(load(&p), s);
        let mode = fs::metadata(p.settings_file())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }

    #[test]
    fn missing_file_gives_defaults_without_writing() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::under(t.path());
        assert_eq!(load(&p), Settings::default());
        assert!(!p.settings_file().exists());
    }

    #[test]
    fn corrupt_file_is_quarantined() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::under(t.path());
        fs::create_dir_all(&p.config).unwrap();
        fs::write(p.settings_file(), "{ not json").unwrap();
        assert_eq!(load(&p), Settings::default());
        assert!(!p.settings_file().exists());
    }

    #[test]
    fn leftover_temp_file_is_ignored() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::under(t.path());
        save(&p, &Settings::default()).unwrap();
        fs::write(p.config.join("settings.json.tmp-999"), "{ half").unwrap();
        assert_eq!(load(&p), Settings::default());
    }
}
