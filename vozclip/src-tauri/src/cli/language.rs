//! `vozclip language [en|es]`: show or set the dictation language
//! (ADR-0011). English by default; Spanish selectable.

use std::io::{BufRead, Write};
use std::process::ExitCode;

use super::Outcome;
use crate::storage::Paths;
use crate::storage::settings::{self, language_name, parse_language};

/// `Dictation language: Spanish (es)`.
pub fn describe(code: &str) -> String {
    format!("Dictation language: {} ({code})", language_name(code))
}

pub fn show(paths: &Paths) -> Outcome {
    Outcome::ok(describe(&settings::load(paths).language))
}

/// Set the dictation language from user text (`es`, `spanish`, …).
pub fn set(paths: &Paths, raw: &str) -> Outcome {
    let Some(code) = parse_language(raw) else {
        return Outcome::fail(format!(
            "Unsupported language '{}'. Use: en (English) or es (Spanish)",
            raw.trim()
        ));
    };
    let mut s = settings::load(paths);
    if s.language == code && paths.settings_file().exists() {
        return Outcome::ok(describe(code));
    }
    s.language = code.to_string();
    if let Err(e) = settings::save(paths, &s) {
        return Outcome::fail(e.to_string());
    }
    crate::ipc::notify_reload(paths);
    Outcome::ok(describe(code))
}

/// Map an answer to the setup prompt: empty keeps `current`; `1`/`2` or a
/// language name/code; `None` = not understood.
pub fn parse_choice(answer: &str, current: &str) -> Option<&'static str> {
    match answer.trim() {
        "" => parse_language(current).or(Some("en")),
        "1" => Some("en"),
        "2" => Some("es"),
        other => parse_language(other),
    }
}

/// Ask for the dictation language on the terminal (used by `setup`).
pub fn prompt(current: &str) -> &'static str {
    let default = if current == "es" { "2" } else { "1" };
    loop {
        print!("Dictation language — 1) English  2) Spanish [{default}]: ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).is_err() || line.is_empty() {
            return parse_language(current).unwrap_or("en");
        }
        match parse_choice(&line, current) {
            Some(code) => return code,
            None => println!("Please answer 1 (English) or 2 (Spanish)."),
        }
    }
}

pub fn run(value: Option<String>) -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => return Outcome::fail(e.to_string()).print(),
    };
    match value {
        None => show(&paths),
        Some(v) => set(&paths, &v),
    }
    .print()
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
    fn english_by_default_and_spanish_selectable() {
        let (_t, p) = paths();
        assert_eq!(show(&p).message, "Dictation language: English (en)");
        assert_eq!(
            set(&p, "spanish").message,
            "Dictation language: Spanish (es)"
        );
        assert_eq!(settings::load(&p).language, "es");
        assert_eq!(set(&p, "en").message, "Dictation language: English (en)");
    }

    #[test]
    fn unsupported_language_is_rejected_without_writing() {
        let (_t, p) = paths();
        let o = set(&p, "french");
        assert!(!o.ok && o.message.contains("en (English) or es (Spanish)"));
        assert!(!p.settings_file().exists());
    }

    #[test]
    fn setup_prompt_answers() {
        assert_eq!(parse_choice("", "es"), Some("es"));
        assert_eq!(parse_choice("", "en"), Some("en"));
        assert_eq!(parse_choice("2", "en"), Some("es"));
        assert_eq!(parse_choice(" 1 ", "es"), Some("en"));
        assert_eq!(parse_choice("Spanish", "en"), Some("es"));
        assert_eq!(parse_choice("3", "en"), None);
    }
}
