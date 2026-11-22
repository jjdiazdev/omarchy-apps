//! Overlay colours from the active Omarchy theme (`docs/api/ipc.md` §3,
//! ADR-0006), ported from the Phase 00 spike.
//!
//! Source: `~/.local/state/omarchy/current/theme/colors.toml` (flat
//! `key = "#hex"` lines, plus `mode = "dark"|"light"`), read on every overlay
//! show. Fallback: the VozClip palette. Tests may point
//! `VOZCLIP_THEME_FILE` at another file. No user file is ever written.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayTheme {
    pub source: &'static str,
    pub dark: bool,
    pub veil: String,
    pub veil_alpha: f64,
    pub text: String,
    pub text_secondary: String,
    pub bar_low: String,
    pub bar_high: String,
}

type Rgb = (u8, u8, u8);

fn hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_matches('"').strip_prefix('#')?;
    if s.len() != 6 {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

fn to_hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

/// Linear mix: `t = 0` → `a`, `t = 1` → `b`.
fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn alpha(dark: bool, opacity: Option<f64>) -> f64 {
    opacity.unwrap_or(if dark { 0.72 } else { 0.80 })
}

/// VozClip palette ("bosque al anochecer").
pub fn brand(opacity: Option<f64>) -> OverlayTheme {
    OverlayTheme {
        source: "vozclip",
        dark: true,
        veil: "#121a17".into(),
        veil_alpha: alpha(true, opacity),
        text: "#f1f5f3".into(),
        text_secondary: "#b5c2bc".into(),
        bar_low: to_hex(mix((0x1d, 0x9e, 0x75), (0x12, 0x1a, 0x17), 0.35)),
        bar_high: "#9fe1cb".into(),
    }
}

fn theme_file() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VOZCLIP_THEME_FILE") {
        return Some(PathBuf::from(p));
    }
    dirs::home_dir().map(|h| h.join(".local/state/omarchy/current/theme/colors.toml"))
}

fn parse(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_string(), v.trim().trim_matches('"').to_string()))
        })
        .collect()
}

/// Build the theme from `colors.toml` text, or `None` if it lacks the
/// required colours.
pub fn from_colors(text: &str, opacity: Option<f64>) -> Option<OverlayTheme> {
    let kv = parse(text);
    let get = |k: &str| kv.get(k).and_then(|v| hex(v));
    let (accent, bg, fg) = (get("accent")?, get("background")?, get("foreground")?);
    let dark = kv.get("mode").is_none_or(|m| m != "light");
    let veil = if dark {
        get("darker_background").unwrap_or(bg)
    } else {
        bg
    };
    Some(OverlayTheme {
        source: "omarchy",
        dark,
        veil: to_hex(veil),
        veil_alpha: alpha(dark, opacity),
        text: to_hex(fg),
        text_secondary: to_hex(get("light_foreground").unwrap_or_else(|| mix(fg, bg, 0.35))),
        bar_low: to_hex(mix(accent, veil, 0.55)),
        bar_high: to_hex(mix(accent, fg, 0.20)),
    })
}

/// Current theme: Omarchy if available, else the VozClip palette.
pub fn load(opacity: Option<f64>) -> OverlayTheme {
    theme_file()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| from_colors(&t, opacity))
        .unwrap_or_else(|| brand(opacity))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EVERFOREST: &str = "mode = \"dark\"\n# comment\naccent = \"#7fbbb3\"\nbackground = \"#2d353b\"\ndarker_background = \"#181d20\"\nforeground = \"#d3c6aa\"\nlight_foreground = \"#9da9a0\"\n";

    #[test]
    fn parses_omarchy_colors() {
        let t = from_colors(EVERFOREST, None).unwrap();
        assert_eq!(
            (t.source, t.dark, t.veil.as_str()),
            ("omarchy", true, "#181d20")
        );
        assert_eq!(t.text, "#d3c6aa");
        assert_eq!(t.text_secondary, "#9da9a0");
        assert_eq!(t.veil_alpha, 0.72);
        assert_ne!(t.bar_low, t.bar_high);
    }

    #[test]
    fn light_mode_uses_background_and_higher_alpha() {
        let light = EVERFOREST.replace("\"dark\"", "\"light\"");
        let t = from_colors(&light, None).unwrap();
        assert!(!t.dark);
        assert_eq!(t.veil, "#2d353b");
        assert_eq!(t.veil_alpha, 0.80);
    }

    #[test]
    fn opacity_setting_overrides_alpha() {
        assert_eq!(from_colors(EVERFOREST, Some(0.5)).unwrap().veil_alpha, 0.5);
        assert_eq!(brand(Some(0.3)).veil_alpha, 0.3);
    }

    #[test]
    fn missing_colors_fall_back() {
        assert!(from_colors("accent = \"#7fbbb3\"", None).is_none());
        assert!(from_colors("garbage", None).is_none());
        assert_eq!(brand(None).source, "vozclip");
    }

    #[test]
    fn mix_endpoints_and_hex() {
        assert_eq!(mix((0, 0, 0), (255, 255, 255), 0.0), (0, 0, 0));
        assert_eq!(mix((0, 0, 0), (255, 255, 255), 1.0), (255, 255, 255));
        assert_eq!(hex("#7fbbb3"), Some((0x7f, 0xbb, 0xb3)));
        assert_eq!(hex("#7fb"), None);
    }

    #[test]
    fn serializes_camel_case() {
        let v = serde_json::to_value(brand(None)).unwrap();
        assert!(v.get("veilAlpha").is_some() && v.get("barHigh").is_some());
    }
}
