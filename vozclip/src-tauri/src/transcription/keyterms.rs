//! Ported from VozClip src/transcription/defaultPrompt.ts @ v1.4.0.
//!
//! Desktop delta (contracts `docs/api/deepgram.md`): the user's `vocabulary`
//! is **added after** the default list instead of replacing it.

/// Deepgram Nova-3 key terms (docs recommend ~20–50).
pub const DEFAULT_KEYTERMS: &[&str] = &[
    "ssh",
    "git",
    "git commit",
    "git push",
    "git pull",
    "git status",
    "branch",
    "merge",
    "rebase",
    "npm",
    "npx",
    "node",
    "docker",
    "docker compose",
    "kubectl",
    "sudo",
    "systemctl",
    "journalctl",
    "grep",
    "curl",
    "tmux",
    "vim",
    "Claude",
    "Claude Code",
    "Termius",
    "README",
    "JSON",
    "YAML",
    "API",
    "localhost",
    "deploy",
    "pull request",
];

pub const MAX_KEYTERMS: usize = 50;
pub const MAX_TERM_CHARS: usize = 60;

/// Default terms followed by the user's terms (split on `,` `;` or newline,
/// trimmed, empty and > 60-char terms dropped), deduplicated in order, at
/// most 50.
pub fn keyterms_from(vocabulary: &str) -> Vec<String> {
    let custom = vocabulary
        .split([',', ';', '\n'])
        .map(str::trim)
        .filter(|t| !t.is_empty() && t.chars().count() <= MAX_TERM_CHARS);
    let mut out: Vec<String> = Vec::with_capacity(MAX_KEYTERMS);
    for term in DEFAULT_KEYTERMS.iter().copied().chain(custom) {
        if out.len() == MAX_KEYTERMS {
            break;
        }
        if !out.iter().any(|t| t == term) {
            out.push(term.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_vocabulary_gives_the_defaults() {
        assert_eq!(keyterms_from(""), DEFAULT_KEYTERMS.to_vec());
        assert_eq!(keyterms_from(" ,; \n"), DEFAULT_KEYTERMS.to_vec());
    }

    #[test]
    fn custom_terms_follow_the_defaults_in_order() {
        let t = keyterms_from("Hyprland; Omarchy\nVozClip");
        assert_eq!(
            &t[DEFAULT_KEYTERMS.len()..],
            ["Hyprland", "Omarchy", "VozClip"]
        );
    }

    #[test]
    fn dedupes_keeping_the_first() {
        let t = keyterms_from("git, Hyprland, Hyprland");
        assert_eq!(t.iter().filter(|x| *x == "git").count(), 1);
        assert_eq!(t.iter().filter(|x| *x == "Hyprland").count(), 1);
    }

    #[test]
    fn sixty_char_boundary() {
        let ok = "a".repeat(60);
        let long = "b".repeat(61);
        let t = keyterms_from(&format!("{ok},{long}"));
        assert!(t.contains(&ok));
        assert!(!t.contains(&long));
    }

    #[test]
    fn caps_at_fifty_and_keeps_unicode() {
        let many: Vec<String> = (0..40).map(|i| format!("término{i}")).collect();
        let t = keyterms_from(&many.join(","));
        assert_eq!(t.len(), MAX_KEYTERMS);
        assert!(t.contains(&"término0".to_string()));
        assert!(keyterms_from("ñandú").contains(&"ñandú".to_string()));
    }
}
