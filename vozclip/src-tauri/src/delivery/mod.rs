//! Typing, clipboard and notifications (Phase 00 findings F5–F8).
//!
//! Order after the overlay hides: Hyprland returns focus by itself; after
//! 80 ms, focus is dispatched only if the recorded window is not active (an
//! immediate dispatch makes the target fullscreen under Omarchy's
//! `on_focus_under_fullscreen = 1`). When the text is ready, it is typed with
//! `wtype -- <text>` only if the recorded window is still active and
//! `autoInsert` is on; otherwise it is copied with `wl-copy` and a
//! notification says so. `wtype` modifier chords are never used (F7).

pub mod text;

use std::sync::Arc;
use std::time::Duration;

use crate::errors::ErrorCode;
use crate::platform::{Runner, hyprland};
use crate::storage::history::Outcome;

pub const APP_NAME: &str = "VozClip";
const FOCUS_CHECK: Duration = Duration::from_millis(80);

pub struct Deliverer {
    runner: Arc<dyn Runner>,
    spacer: text::Spacer,
}

impl Deliverer {
    pub fn new(runner: Arc<dyn Runner>) -> Self {
        Self {
            runner,
            spacer: text::Spacer::default(),
        }
    }

    /// Address of the focused window (recorded at `start`).
    pub fn active_window(&self) -> Option<String> {
        hyprland::active_window(self.runner.as_ref()).map(|w| w.address)
    }

    /// After the overlay hides: wait, then focus `recorded` only if needed.
    pub fn restore_focus_later(&self, recorded: Option<String>) {
        let Some(addr) = recorded else { return };
        let runner = self.runner.clone();
        std::thread::spawn(move || {
            std::thread::sleep(FOCUS_CHECK);
            let active = hyprland::active_window(runner.as_ref()).map(|w| w.address);
            if active.as_deref() != Some(addr.as_str()) {
                let ok = hyprland::focus(runner.as_ref(), &addr);
                log::debug!("focus fallback dispatched ok={ok}");
            }
        });
    }

    /// Deliver prepared text. Returns how it was delivered.
    pub fn deliver(
        &self,
        text: &str,
        recorded: Option<&str>,
        auto_insert: bool,
        delay_ms: u32,
    ) -> Result<Outcome, ErrorCode> {
        std::thread::sleep(Duration::from_millis(delay_ms as u64));
        let active = self.active_window();
        let same = recorded.is_some() && active.as_deref() == recorded;
        if auto_insert && same {
            let target = recorded.unwrap_or_default();
            let typed = self.spacer.apply(target, text);
            let ok = self
                .runner
                .output("wtype", &["--", &typed])
                .is_ok_and(|o| o.status.success());
            if ok {
                self.spacer.record(target);
                log::info!("delivered: typed");
                return Ok(Outcome::Typed);
            }
            log::info!("wtype failed; falling back to clipboard");
        }
        self.copy(text)?;
        let why = if auto_insert {
            "You switched windows: the text is on the clipboard. Paste it yourself."
        } else {
            "Copied: paste it yourself."
        };
        self.notify(why);
        log::info!("delivered: clipboard");
        Ok(Outcome::Clipboard)
    }

    /// Put `text` on the Wayland clipboard.
    pub fn copy(&self, text: &str) -> Result<(), ErrorCode> {
        self.runner
            .output("wl-copy", &["--", text])
            .ok()
            .filter(|o| o.status.success())
            .map(|_| ())
            .ok_or(ErrorCode::ClipboardUnavailable)
    }

    /// Desktop notification (best effort).
    pub fn notify(&self, message: &str) {
        let _ = self.runner.output(
            "notify-send",
            &["-a", APP_NAME, "-i", "vozclip", APP_NAME, message],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::FakeRunner;

    fn window(addr: &str) -> String {
        format!(r#"{{"address":"{addr}","class":"foot","title":"x"}}"#)
    }

    fn deliverer(active: &str) -> (Arc<FakeRunner>, Deliverer) {
        let r = Arc::new(FakeRunner::default().answer("hyprctl activewindow", &window(active)));
        (r.clone(), Deliverer::new(r))
    }

    #[test]
    fn types_into_the_recorded_window_with_spacing() {
        let (r, d) = deliverer("0xaa");
        assert_eq!(d.deliver("uno", Some("0xaa"), true, 0), Ok(Outcome::Typed));
        assert_eq!(d.deliver("dos", Some("0xaa"), true, 0), Ok(Outcome::Typed));
        let calls = r.calls();
        assert!(calls.contains(&"wtype -- uno".to_string()));
        assert!(calls.contains(&"wtype --  dos".to_string()));
        assert!(!calls.iter().any(|c| c.starts_with("wl-copy")));
    }

    #[test]
    fn changed_window_goes_to_clipboard_with_notice() {
        let (r, d) = deliverer("0xbb");
        assert_eq!(
            d.deliver("hello", Some("0xaa"), true, 0),
            Ok(Outcome::Clipboard)
        );
        let calls = r.calls();
        assert!(calls.contains(&"wl-copy -- hello".to_string()));
        assert!(
            calls
                .iter()
                .any(|c| c.starts_with("notify-send") && c.contains("clipboard"))
        );
        assert!(!calls.iter().any(|c| c.starts_with("wtype")));
    }

    #[test]
    fn auto_insert_off_copies() {
        let (r, d) = deliverer("0xaa");
        assert_eq!(
            d.deliver("hello", Some("0xaa"), false, 0),
            Ok(Outcome::Clipboard)
        );
        assert!(
            r.calls()
                .iter()
                .any(|c| c.contains("Copied: paste it yourself."))
        );
    }

    #[test]
    fn wtype_failure_falls_back_and_missing_clipboard_errors() {
        let r = Arc::new(
            FakeRunner {
                fail: vec!["wtype".into()],
                ..FakeRunner::default()
            }
            .answer("hyprctl activewindow", &window("0xaa")),
        );
        let d = Deliverer::new(r.clone());
        assert_eq!(
            d.deliver("x", Some("0xaa"), true, 0),
            Ok(Outcome::Clipboard)
        );
        let broken = Arc::new(FakeRunner {
            fail: vec!["wl-copy".into()],
            ..FakeRunner::default()
        });
        let d2 = Deliverer::new(broken);
        assert_eq!(
            d2.deliver("x", None, true, 0),
            Err(ErrorCode::ClipboardUnavailable)
        );
    }

    #[test]
    fn focus_fallback_only_when_needed() {
        let (r, d) = deliverer("0xaa");
        d.restore_focus_later(Some("0xaa".into()));
        std::thread::sleep(Duration::from_millis(200));
        assert!(!r.calls().iter().any(|c| c.starts_with("hyprctl eval")));
        let (r2, d2) = deliverer("0xbb");
        d2.restore_focus_later(Some("0xaa".into()));
        std::thread::sleep(Duration::from_millis(200));
        assert!(r2.calls().iter().any(|c| c.contains("address:0xaa")));
    }
}
