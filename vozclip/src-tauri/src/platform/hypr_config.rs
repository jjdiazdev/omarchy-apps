//! Edits of the user's Hyprland Lua files for `vozclip setup`
//! (`docs/api/cli.md` §4, guardrail 9).
//!
//! Each file gets one block between `-- vozclip:begin` and
//! `-- vozclip:end`. Inserting is idempotent (an existing block is
//! replaced); removing deletes only the block. Callers back up every file
//! before writing it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::hyprland::{WINDOW_RULE_LUA, bind_hold_lua};

pub const BEGIN: &str = "-- vozclip:begin";
pub const END: &str = "-- vozclip:end";

/// One file and the Lua that `setup` puts in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub file: PathBuf,
    pub what: &'static str,
    pub body: String,
}

fn lua_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The three blocks for executable `exe`, in `hypr_dir` (`~/.config/hypr`).
pub fn blocks(hypr_dir: &Path, exe: &str) -> Vec<Block> {
    vec![
        Block {
            file: hypr_dir.join("bindings.lua"),
            what: "SUPER + D shortcut (hold to dictate)",
            body: bind_hold_lua(exe),
        },
        Block {
            file: hypr_dir.join("looknfeel.lua"),
            what: "overlay window rule",
            body: WINDOW_RULE_LUA.to_string(),
        },
        Block {
            file: hypr_dir.join("autostart.lua"),
            what: "autostart of the background process",
            body: format!(r#"o.launch_on_start("{} daemon")"#, lua_string(exe)),
        },
    ]
}

pub fn has_block(text: &str) -> bool {
    text.contains(BEGIN) && text.contains(END)
}

fn wrap(body: &str) -> String {
    format!("{BEGIN}\n{body}\n{END}\n")
}

/// Text with our block inserted (or replaced in place).
pub fn insert_block(text: &str, body: &str) -> String {
    if let (Some(b), Some(e)) = (text.find(BEGIN), text.find(END))
        && b < e
    {
        let end = e + END.len();
        let end = if text[end..].starts_with('\n') {
            end + 1
        } else {
            end
        };
        return format!("{}{}{}", &text[..b], wrap(body), &text[end..]);
    }
    let mut out = text.to_string();
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push('\n');
    out.push_str(&wrap(body));
    out
}

/// Text without our block (and the blank line `insert_block` added before it).
pub fn remove_block(text: &str) -> String {
    let (Some(b), Some(e)) = (text.find(BEGIN), text.find(END)) else {
        return text.to_string();
    };
    if b > e {
        return text.to_string();
    }
    let end = e + END.len();
    let end = if text[end..].starts_with('\n') {
        end + 1
    } else {
        end
    };
    let start = if text[..b].ends_with("\n\n") {
        b - 1
    } else {
        b
    };
    format!("{}{}", &text[..start], &text[end..])
}

/// Copy `file` to `backups/<name>.<unix-seconds>` and return the copy's path.
pub fn backup(file: &Path, backups: &Path) -> io::Result<PathBuf> {
    crate::storage::paths::ensure_private_dir(backups)?;
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let mut dest = backups.join(format!("{name}.{secs}"));
    let mut i = 1;
    while dest.exists() {
        dest = backups.join(format!("{name}.{secs}.{i}"));
        i += 1;
    }
    fs::copy(file, &dest)?;
    Ok(dest)
}

#[derive(Debug, Deserialize)]
struct Bind {
    modmask: u32,
    key: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    release: bool,
}

const SUPER: u32 = 64;

/// If `SUPER + D` (press) is bound to something that is not VozClip, return
/// its description. Input: `hyprctl binds -j`.
pub fn conflict(binds_json: &[u8]) -> Option<String> {
    let binds: Vec<Bind> = serde_json::from_slice(binds_json).ok()?;
    binds
        .into_iter()
        .find(|b| {
            b.modmask == SUPER
                && b.key.eq_ignore_ascii_case("d")
                && !b.release
                && !b.description.starts_with("VozClip")
        })
        .map(|b| {
            if b.description.is_empty() {
                "(no description)".into()
            } else {
                b.description
            }
        })
}

/// True when VozClip already owns `SUPER + D` at runtime.
pub fn ours_bound(binds_json: &[u8]) -> bool {
    serde_json::from_slice::<Vec<Bind>>(binds_json).is_ok_and(|v| {
        v.iter().any(|b| {
            b.modmask == SUPER
                && b.key.eq_ignore_ascii_case("d")
                && b.description.starts_with("VozClip")
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGINAL: &str = "-- Extra autostart processes.\no.exec_on_start(\"numouse daemon\")\n";

    #[test]
    fn insert_is_idempotent_and_remove_restores() {
        let once = insert_block(ORIGINAL, "o.launch_on_start(\"x daemon\")");
        assert!(has_block(&once));
        assert!(once.starts_with(ORIGINAL));
        let twice = insert_block(&once, "o.launch_on_start(\"x daemon\")");
        assert_eq!(once, twice);
        assert_eq!(remove_block(&once), ORIGINAL);
        assert_eq!(remove_block(ORIGINAL), ORIGINAL);
    }

    #[test]
    fn replacing_updates_the_body_in_place() {
        let a = insert_block(ORIGINAL, "old");
        let b = insert_block(&a, "new");
        assert!(b.contains("\nnew\n") && !b.contains("old"));
        assert_eq!(b.matches(BEGIN).count(), 1);
    }

    #[test]
    fn handles_missing_trailing_newline_and_empty_files() {
        let t = insert_block("x = 1", "y");
        assert!(t.starts_with("x = 1\n\n-- vozclip:begin"));
        assert_eq!(insert_block("", "y"), format!("\n{BEGIN}\ny\n{END}\n"));
    }

    #[test]
    fn blocks_quote_the_executable() {
        let b = blocks(Path::new("/h"), "/home/me/.local/bin/vozclip");
        assert_eq!(b.len(), 3);
        assert!(b[0].body.contains("\"/home/me/.local/bin/vozclip start\""));
        assert!(b[1].body.contains("hl.window_rule"));
        assert_eq!(
            b[2].body,
            r#"o.launch_on_start("/home/me/.local/bin/vozclip daemon")"#
        );
        assert_eq!(b[2].file, Path::new("/h/autostart.lua"));
    }

    #[test]
    fn detects_conflicts_but_not_our_own_binds() {
        let other = br#"[{"modmask":64,"key":"D","description":"Launcher","release":false}]"#;
        assert_eq!(conflict(other).as_deref(), Some("Launcher"));
        let ours = br#"[{"modmask":64,"key":"D","description":"VozClip: dictate","release":false},
                       {"modmask":64,"key":"D","description":"VozClip: finish dictation","release":true}]"#;
        assert_eq!(conflict(ours), None);
        assert!(ours_bound(ours));
        let ctrl_d = br#"[{"modmask":68,"key":"D","description":"Display"}]"#;
        assert_eq!(conflict(ctrl_d), None);
    }

    #[test]
    fn backup_copies_with_a_unique_name() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("bindings.lua");
        fs::write(&f, "a").unwrap();
        let b1 = backup(&f, &t.path().join("bk")).unwrap();
        let b2 = backup(&f, &t.path().join("bk")).unwrap();
        assert_ne!(b1, b2);
        assert_eq!(fs::read_to_string(b2).unwrap(), "a");
    }
}
