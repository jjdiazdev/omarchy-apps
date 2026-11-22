//! Keyring health (fix v1.0.1): find keyring files that the Secret Service did
//! not load — e.g. gnome-keyring's "invalid or unrecognized format" after another
//! application stored a multi-line secret in a plaintext keyring.
//!
//! gnome-keyring publishes a collection per file in `~/.local/share/keyrings/`
//! at `/org/freedesktop/secrets/collection/<escaped stem>`, where every byte
//! that is not ASCII alphanumeric becomes `_xx` (lowercase hex).

use std::path::{Path, PathBuf};

use super::Runner;

const COLLECTION_PREFIX: &str = "/org/freedesktop/secrets/collection/";

/// gnome-keyring object-path escaping of a keyring file stem.
pub fn escape(stem: &str) -> String {
    stem.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                (b as char).to_string()
            } else {
                format!("_{b:02x}")
            }
        })
        .collect()
}

/// Parse `busctl --user get-property … Collections` output
/// (`ao 2 "/org/…/Default_5fkeyring" "/org/…/session"`) into escaped names.
pub fn parse_collections(out: &str) -> Vec<String> {
    out.split('"')
        .filter_map(|s| s.strip_prefix(COLLECTION_PREFIX))
        .map(str::to_string)
        .collect()
}

/// Keyring files in `dir` (sorted).
pub fn keyring_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "keyring"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// File names in `files` with no loaded collection in `loaded`.
pub fn unloaded_from(files: &[PathBuf], loaded: &[String]) -> Vec<String> {
    files
        .iter()
        .filter_map(|p| {
            let stem = p.file_stem()?.to_str()?;
            (!loaded.iter().any(|c| c == &escape(stem))).then(|| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(stem)
                    .to_string()
            })
        })
        .collect()
}

/// `~/.local/share/keyrings` (honours `XDG_DATA_HOME`).
pub fn keyrings_dir() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("keyrings"))
}

/// Keyring files that exist but were not loaded. `None` when it cannot be
/// determined (no Secret Service on D-Bus, no keyring dir).
pub fn unloaded(r: &dyn Runner, dir: &Path) -> Option<Vec<String>> {
    let files = keyring_files(dir);
    if files.is_empty() {
        return Some(Vec::new());
    }
    let out = r
        .output(
            "busctl",
            &[
                "--user",
                "get-property",
                "org.freedesktop.secrets",
                "/org/freedesktop/secrets",
                "org.freedesktop.Secret.Service",
                "Collections",
            ],
        )
        .ok()
        .filter(|o| o.status.success())?;
    Some(unloaded_from(
        &files,
        &parse_collections(&String::from_utf8_lossy(&out.stdout)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::FakeRunner;

    const BUSCTL: &str = r#"ao 2 "/org/freedesktop/secrets/collection/Default_5fkeyring" "/org/freedesktop/secrets/collection/session""#;

    #[test]
    fn escapes_like_gnome_keyring() {
        assert_eq!(escape("Default_keyring"), "Default_5fkeyring");
        assert_eq!(escape("vozclip-app"), "vozclip_2dapp");
        assert_eq!(escape("vozclip"), "vozclip");
        assert_eq!(escape("login"), "login");
    }

    #[test]
    fn parses_collections() {
        assert_eq!(
            parse_collections(BUSCTL),
            vec!["Default_5fkeyring", "session"]
        );
        assert!(parse_collections("ao 0").is_empty());
    }

    #[test]
    fn reports_files_that_were_not_loaded() {
        let files = vec![
            PathBuf::from("/k/Default_keyring.keyring"),
            PathBuf::from("/k/vozclip.keyring"),
        ];
        let loaded = parse_collections(BUSCTL);
        assert_eq!(unloaded_from(&files, &loaded), vec!["vozclip.keyring"]);
    }

    #[test]
    fn end_to_end_with_a_fake_busctl() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("Default_keyring.keyring"), "x").unwrap();
        std::fs::write(t.path().join("Broken.keyring"), "x").unwrap();
        std::fs::write(t.path().join("default"), "Default_keyring").unwrap();
        let r = FakeRunner::default().answer("busctl", BUSCTL);
        assert_eq!(
            unloaded(&r, t.path()),
            Some(vec!["Broken.keyring".to_string()])
        );
        let failing = FakeRunner {
            fail: vec!["busctl".into()],
            ..FakeRunner::default()
        };
        assert_eq!(unloaded(&failing, t.path()), None);
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(unloaded(&failing, empty.path()), Some(vec![]));
    }
}
