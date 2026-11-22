//! `vozclip history …`: review and reuse past dictations.

use std::process::ExitCode;

use super::args::HistoryCommand;
use super::{Outcome, confirm};
use crate::platform::{Runner, SystemRunner};
use crate::storage::Paths;
use crate::storage::history::{self, Entry, Outcome as Delivered};

fn when(e: &Entry) -> String {
    // `2026-11-21T17:59:20Z` → `2026-11-21 17:59 UTC`
    let s = e.created_at.replace('T', " ");
    format!("{} UTC", s.get(..16).unwrap_or(&s))
}

fn how(e: &Entry) -> &'static str {
    match e.outcome {
        Delivered::Typed => "typed",
        Delivered::Clipboard => "clipboard",
    }
}

fn preview(text: &str) -> String {
    let mut p: String = text.chars().take(80).collect();
    if text.chars().count() > 80 {
        p.push('…');
    }
    p
}

pub fn list(paths: &Paths, limit: usize, json: bool) -> Outcome {
    let all = history::load(paths);
    let shown: Vec<&Entry> = all.iter().take(limit).collect();
    if json {
        return Outcome::ok(serde_json::to_string_pretty(&shown).unwrap_or_default());
    }
    if shown.is_empty() {
        return Outcome::ok("The history is empty.");
    }
    let lines: Vec<String> = shown
        .iter()
        .enumerate()
        .map(|(i, e)| {
            format!(
                "{:>3}. {}  {:.1} s  {}\n     {}",
                i + 1,
                when(e),
                e.duration_ms as f64 / 1000.0,
                how(e),
                preview(&e.text)
            )
        })
        .collect();
    Outcome::ok(lines.join("\n"))
}

fn missing(n: usize) -> Outcome {
    Outcome::fail(format!(
        "There is no dictation {n}. See the list with: vozclip history list"
    ))
}

pub fn show(paths: &Paths, n: usize) -> Outcome {
    match history::get(paths, n) {
        Some(e) => Outcome::ok(e.text),
        None => missing(n),
    }
}

pub fn copy(paths: &Paths, n: usize, runner: &dyn Runner) -> Outcome {
    let Some(e) = history::get(paths, n) else {
        return missing(n);
    };
    match runner.output("wl-copy", &["--", &e.text]) {
        Ok(o) if o.status.success() => {
            Outcome::ok(format!("Dictation {n} copied to the clipboard."))
        }
        _ => Outcome::fail(crate::errors::ErrorCode::ClipboardUnavailable.message(None)),
    }
}

pub fn delete(paths: &Paths, n: usize) -> Outcome {
    match history::delete(paths, n) {
        Ok(Some(_)) => Outcome::ok(format!("Dictation {n} deleted.")),
        Ok(None) => missing(n),
        Err(e) => Outcome::fail(e.to_string()),
    }
}

pub fn clear(paths: &Paths, confirmed: bool) -> Outcome {
    if !confirmed {
        return Outcome::ok("Nothing was deleted.");
    }
    match history::clear(paths) {
        Ok(n) => Outcome::ok(format!("History cleared ({n} dictations).")),
        Err(e) => Outcome::fail(e.to_string()),
    }
}

pub fn run(cmd: HistoryCommand) -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => return Outcome::fail(e.to_string()).print(),
    };
    match cmd {
        HistoryCommand::List { limit, json } => list(&paths, limit, json),
        HistoryCommand::Show { n } => show(&paths, n),
        HistoryCommand::Copy { n } => copy(&paths, n, &SystemRunner),
        HistoryCommand::Delete { n } => delete(&paths, n),
        HistoryCommand::Clear(y) => {
            let ok = y.yes || confirm("Delete the whole history?");
            clear(&paths, ok)
        }
    }
    .print()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::FakeRunner;

    fn seeded() -> (tempfile::TempDir, Paths) {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::under(t.path());
        history::add(&p, Entry::new("primero", "es", 1200, Delivered::Typed), 50).unwrap();
        history::add(
            &p,
            Entry::new(&"x".repeat(100), "es", 3400, Delivered::Clipboard),
            50,
        )
        .unwrap();
        (t, p)
    }

    #[test]
    fn list_numbers_newest_first_and_truncates() {
        let (_t, p) = seeded();
        let out = list(&p, 20, false).message;
        assert!(out.contains("  1. ") && out.contains("clipboard") && out.contains('…'));
        assert!(out.find("clipboard").unwrap() < out.find("typed").unwrap());
        let one: Vec<serde_json::Value> = serde_json::from_str(&list(&p, 1, true).message).unwrap();
        assert_eq!(one.len(), 1);
    }

    #[test]
    fn empty_history_message() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(
            list(&Paths::under(t.path()), 20, false).message,
            "The history is empty."
        );
    }

    #[test]
    fn show_copy_delete_clear() {
        let (_t, p) = seeded();
        assert_eq!(show(&p, 2).message, "primero");
        assert!(!show(&p, 9).ok);
        let r = FakeRunner::default();
        assert!(copy(&p, 2, &r).ok);
        assert_eq!(r.calls(), vec!["wl-copy -- primero".to_string()]);
        assert!(delete(&p, 1).ok);
        assert_eq!(history::load(&p).len(), 1);
        assert_eq!(clear(&p, false).message, "Nothing was deleted.");
        assert!(clear(&p, true).message.contains("1 dictations"));
    }
}
