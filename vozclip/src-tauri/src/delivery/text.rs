//! Text rules before typing (guardrail 8: never a newline).

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Newlines and tabs become spaces, whitespace is collapsed, ends trimmed.
pub fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Ported from VozClip src/shared/text/postprocess.ts (`applyCommandMode`)
/// @ v1.4.0: drop one final period (not an ellipsis) and lowercase the first
/// character; the rest keeps its case.
pub fn command_mode(s: &str) -> String {
    let mut r = s.trim().to_string();
    if r.ends_with('.') && !r.ends_with("..") {
        r.pop();
        r = r.trim_end().to_string();
    }
    let mut chars = r.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().collect::<String>() + chars.as_str(),
        None => r,
    }
}

/// Final text for a transcript.
pub fn prepare(raw: &str, command_mode_on: bool) -> String {
    let n = normalize(raw);
    if command_mode_on { command_mode(&n) } else { n }
}

/// Remembers the window that received the last dictation, so the next one
/// into the same window (within `window`) starts with a space.
pub struct Spacer {
    last: Mutex<Option<(String, Instant)>>,
    window: Duration,
}

impl Default for Spacer {
    fn default() -> Self {
        Self::new(Duration::from_secs(600))
    }
}

impl Spacer {
    pub fn new(window: Duration) -> Self {
        Self {
            last: Mutex::new(None),
            window,
        }
    }

    /// `text`, prefixed with a space when the previous dictation went to
    /// `target` recently.
    pub fn apply(&self, target: &str, text: &str) -> String {
        let join = self.last.lock().ok().is_some_and(
            |l| matches!(&*l, Some((a, t)) if a == target && t.elapsed() < self.window),
        );
        if join {
            format!(" {text}")
        } else {
            text.to_string()
        }
    }

    pub fn record(&self, target: &str) {
        if let Ok(mut l) = self.last.lock() {
            *l = Some((target.to_string(), Instant::now()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_never_keeps_newlines() {
        assert_eq!(
            normalize(" hello\n\nworld\r\n  ¿qué?\t "),
            "hello world ¿qué?"
        );
        assert_eq!(normalize("\n\n"), "");
    }

    #[test]
    // Ñ and ¿ are Spanish dictation samples (dictation language es).
    fn command_mode_matches_android() {
        assert_eq!(command_mode("Run git status."), "run git status");
        assert_eq!(command_mode("Wait..."), "wait...");
        assert_eq!(command_mode("Ñandú Grande"), "ñandú Grande");
        assert_eq!(command_mode("¿Qué tal?"), "¿Qué tal?");
        assert_eq!(command_mode(""), "");
    }

    #[test]
    fn prepare_applies_both_rules() {
        assert_eq!(prepare("Hello.\nWorld.", true), "hello. World");
        assert_eq!(prepare("Hello.\nWorld.", false), "Hello. World.");
    }

    #[test]
    fn spacer_joins_only_the_same_window_in_time() {
        let s = Spacer::default();
        assert_eq!(s.apply("0xa", "uno"), "uno");
        s.record("0xa");
        assert_eq!(s.apply("0xa", "dos"), " dos");
        assert_eq!(s.apply("0xb", "tres"), "tres");
        let short = Spacer::new(Duration::from_millis(0));
        short.record("0xa");
        assert_eq!(short.apply("0xa", "x"), "x");
    }
}
