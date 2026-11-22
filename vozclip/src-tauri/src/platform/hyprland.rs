//! Hyprland helpers (Phase 00 findings F3, F5, F6, F15).
//!
//! Hyprland 0.56 with the Lua config: `hyprctl dispatch focuswindow` fails, so
//! focus and runtime config go through `hyprctl eval '<lua>'`. Addresses are
//! validated before they are embedded in Lua.

use serde::Deserialize;

use super::Runner;

/// The window that had focus (only the fields we need; titles are never kept).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Window {
    pub address: String,
    pub class: String,
}

/// Window rule for the overlay (F3). Never `pin`: it blocks fullscreen (F2).
pub const WINDOW_RULE_LUA: &str = r#"hl.window_rule({ name = "vozclip-overlay", match = { class = "^vozclip$", title = "^VozClip Dictation$" }, float = true, border_size = 0, no_shadow = true, rounding = 0, no_anim = true, decorate = false, stay_focused = true })"#;

pub fn is_hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
}

/// `0x` followed by 1–16 hex digits.
pub fn valid_address(a: &str) -> bool {
    a.strip_prefix("0x")
        .is_some_and(|h| !h.is_empty() && h.len() <= 16 && h.chars().all(|c| c.is_ascii_hexdigit()))
}

pub fn parse_window(json: &[u8]) -> Option<Window> {
    serde_json::from_slice::<Window>(json)
        .ok()
        .filter(|w| valid_address(&w.address))
}

/// `hyprctl activewindow -j`.
pub fn active_window(r: &dyn Runner) -> Option<Window> {
    let out = r.output("hyprctl", &["activewindow", "-j"]).ok()?;
    out.status
        .success()
        .then(|| parse_window(&out.stdout))
        .flatten()
}

/// Lua that focuses a window by address, or `None` for an invalid address.
pub fn focus_lua(address: &str) -> Option<String> {
    valid_address(address)
        .then(|| format!(r#"hl.dispatch(hl.dsp.focus({{ window = "address:{address}" }}))"#))
}

/// Run Lua through `hyprctl eval`; true when Hyprland answered `ok`.
pub fn eval(r: &dyn Runner, lua: &str) -> bool {
    r.output("hyprctl", &["eval", lua])
        .is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "ok")
}

pub fn focus(r: &dyn Runner, address: &str) -> bool {
    focus_lua(address).is_some_and(|lua| eval(r, &lua))
}

/// Hold-to-talk binding (ADR-0005) for the given executable path.
pub fn bind_hold_lua(exe: &str) -> String {
    let q = exe.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        r#"o.bind_hold("SUPER + D", "VozClip: dictate", "{q} start", "VozClip: finish dictation", "{q} stop")"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::FakeRunner;

    const FIXTURE: &str = include_str!("../../tests/fixtures/hyprctl-activewindow.json");

    #[test]
    fn parses_the_sanitized_fixture() {
        let w = parse_window(FIXTURE.as_bytes()).unwrap();
        assert_eq!(w.address, "0x561d073986c0");
        assert_eq!(w.class, "s2-target");
    }

    #[test]
    fn rejects_bad_addresses() {
        assert!(valid_address("0x561d073986c0"));
        for bad in [
            "",
            "0x",
            "561d",
            "0xZZ",
            "0x1\"); os.exit(",
            "0x12345678901234567",
        ] {
            assert!(!valid_address(bad), "{bad}");
            assert!(focus_lua(bad).is_none());
        }
    }

    #[test]
    fn focus_uses_lua_dispatch() {
        let r = FakeRunner::default().answer("hyprctl eval", "ok");
        assert!(focus(&r, "0xabc"));
        let calls = r.calls();
        assert_eq!(
            calls[0],
            r#"hyprctl eval hl.dispatch(hl.dsp.focus({ window = "address:0xabc" }))"#
        );
    }

    #[test]
    fn active_window_through_runner() {
        let r = FakeRunner::default().answer("hyprctl activewindow", FIXTURE);
        assert_eq!(active_window(&r).unwrap().class, "s2-target");
        let empty = FakeRunner::default().answer("hyprctl activewindow", "{}");
        assert!(active_window(&empty).is_none());
    }

    #[test]
    fn rule_never_pins_and_bind_quotes_the_path() {
        assert!(!WINDOW_RULE_LUA.contains("pin"));
        assert!(WINDOW_RULE_LUA.contains("border_size = 0"));
        let b = bind_hold_lua("/usr/bin/vozclip");
        assert!(b.contains(r#""/usr/bin/vozclip start""#));
        assert!(b.contains(r#""/usr/bin/vozclip stop""#));
    }
}
