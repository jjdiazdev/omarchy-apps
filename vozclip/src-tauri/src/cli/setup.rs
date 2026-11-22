//! `vozclip setup`: install (or remove) the Hyprland binding, the
//! overlay window rule and the autostart line — only after showing the exact
//! change and asking, always with backups (guardrail 9). Changes also apply at
//! runtime with `hyprctl eval`, so no reload is needed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use super::args::SetupArgs;
use super::{Outcome, confirm};
use crate::platform::hypr_config::{self, Block, blocks};
use crate::platform::hyprland::{self, WINDOW_RULE_LUA, bind_hold_lua};
use crate::platform::{Runner, SystemRunner};
use crate::storage::Paths;

pub fn describe(blocks: &[Block], backups: &Path) -> String {
    let mut out = vec!["VozClip will add these lines (between vozclip markers):".to_string()];
    for b in blocks {
        out.push(String::new());
        out.push(format!("{} — {}", b.file.display(), b.what));
        out.push(format!("  {}", b.body));
    }
    out.push(String::new());
    out.push(format!(
        "A backup of each file is saved in {} before writing.",
        backups.display()
    ));
    out.join("\n")
}

/// Insert every block (with backups). Returns the backup paths written.
pub fn install(blocks: &[Block], backups: &Path) -> Result<Vec<PathBuf>, String> {
    let mut saved = Vec::new();
    for b in blocks {
        let current = fs::read_to_string(&b.file).unwrap_or_default();
        if b.file.exists() {
            saved.push(
                hypr_config::backup(&b.file, backups)
                    .map_err(|e| format!("could not back up {}: {e}", b.file.display()))?,
            );
        }
        let next = hypr_config::insert_block(&current, &b.body);
        if next != current {
            if let Some(dir) = b.file.parent() {
                fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            fs::write(&b.file, next)
                .map_err(|e| format!("could not write {}: {e}", b.file.display()))?;
        }
    }
    Ok(saved)
}

/// Remove every block (with backups). Returns how many files changed.
pub fn uninstall(blocks: &[Block], backups: &Path) -> Result<usize, String> {
    let mut changed = 0;
    for b in blocks {
        let Ok(current) = fs::read_to_string(&b.file) else {
            continue;
        };
        if !hypr_config::has_block(&current) {
            continue;
        }
        hypr_config::backup(&b.file, backups)
            .map_err(|e| format!("could not back up {}: {e}", b.file.display()))?;
        fs::write(&b.file, hypr_config::remove_block(&current))
            .map_err(|e| format!("could not write {}: {e}", b.file.display()))?;
        changed += 1;
    }
    Ok(changed)
}

fn binds(r: &dyn Runner) -> Vec<u8> {
    r.output("hyprctl", &["binds", "-j"])
        .map(|o| o.stdout)
        .unwrap_or_default()
}

/// Apply the binding and the rule to the running Hyprland.
pub fn apply_runtime(r: &dyn Runner, exe: &str) -> bool {
    if hypr_config::ours_bound(&binds(r)) {
        hyprland::eval(r, r#"hl.unbind("SUPER + D")"#);
    }
    hyprland::eval(r, &bind_hold_lua(exe)) & hyprland::eval(r, WINDOW_RULE_LUA)
}

pub fn remove_runtime(r: &dyn Runner) {
    if hypr_config::ours_bound(&binds(r)) {
        hyprland::eval(r, r#"hl.unbind("SUPER + D")"#);
    }
}

fn exe_path() -> Result<String, String> {
    let p = std::env::current_exe().map_err(|e| e.to_string())?;
    let p = fs::canonicalize(&p).unwrap_or(p);
    p.to_str()
        .map(String::from)
        .ok_or_else(|| "invalid executable path".into())
}

pub fn run(args: SetupArgs) -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => return Outcome::fail(e.to_string()).print(),
    };
    let exe = match exe_path() {
        Ok(e) => e,
        Err(e) => return Outcome::fail(e).print(),
    };
    let hypr = super::doctor::hypr_dir();
    let bl = blocks(&hypr, &exe);
    let backups = paths.backups_dir();
    let runner = SystemRunner;

    if args.print {
        return Outcome::ok(describe(&bl, &backups)).print();
    }
    if args.remove {
        if !args.yes && !confirm("Remove VozClip's shortcut, window rule and autostart?") {
            return Outcome::ok("Nothing was changed.").print();
        }
        return match uninstall(&bl, &backups) {
            Ok(n) => {
                remove_runtime(&runner);
                Outcome::ok(format!(
                    "Done: {n} file(s) restored. Backups in {}.",
                    backups.display()
                ))
            }
            Err(e) => Outcome::fail(e),
        }
        .print();
    }
    // Dictation language first (ADR-0011): flag, prompt, or keep with --yes.
    let current = crate::storage::settings::load(&paths).language;
    let chosen = match args.language.as_deref() {
        Some(raw) => match crate::storage::settings::parse_language(raw) {
            Some(c) => c,
            None => {
                return Outcome::fail(format!(
                    "Unsupported language '{raw}'. Use: en (English) or es (Spanish)"
                ))
                .print();
            }
        },
        None if args.yes => crate::storage::settings::parse_language(&current).unwrap_or("en"),
        None => super::language::prompt(&current),
    };
    let saved = super::language::set(&paths, chosen);
    if !saved.ok {
        return saved.print();
    }
    println!("{}\n", saved.message);
    if !hyprland::is_hyprland() {
        return Outcome::fail("Hyprland not detected. VozClip works on Omarchy (Hyprland).")
            .print();
    }
    if let Some(other) = hypr_config::conflict(&binds(&runner)) {
        return Outcome::fail(format!(
            "SUPER + D is already bound to '{other}'. Remove it from your config and run setup again."
        ))
        .print();
    }
    println!("{}\n", describe(&bl, &backups));
    if !args.yes && !confirm("Apply?") {
        return Outcome::ok("Nothing was changed.").print();
    }
    match install(&bl, &backups) {
        Ok(saved) => {
            let live = apply_runtime(&runner, &exe);
            let mut msg = format!("Done. Backups: {}.", saved.len());
            msg.push_str(if live {
                "\nThe shortcut works now: hold SUPER + D, speak and release."
            } else {
                "\nRestart the Hyprland session to activate the shortcut."
            });
            Outcome::ok(msg)
        }
        Err(e) => Outcome::fail(e),
    }
    .print()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::FakeRunner;

    fn hypr() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let t = tempfile::tempdir().unwrap();
        let h = t.path().join("hypr");
        fs::create_dir_all(&h).unwrap();
        fs::write(h.join("bindings.lua"), "-- my bindings\n").unwrap();
        fs::write(
            h.join("autostart.lua"),
            "o.exec_on_start(\"numouse daemon\")\n",
        )
        .unwrap();
        let bk = t.path().join("backups");
        (t, h, bk)
    }

    #[test]
    fn install_is_idempotent_and_remove_restores() {
        let (_t, h, bk) = hypr();
        let bl = blocks(&h, "/usr/bin/vozclip");
        let saved = install(&bl, &bk).unwrap();
        assert_eq!(saved.len(), 2); // looknfeel.lua did not exist
        let after = fs::read_to_string(h.join("bindings.lua")).unwrap();
        assert!(
            after.starts_with("-- my bindings\n") && after.contains("o.bind_hold(\"SUPER + D\"")
        );
        assert!(
            fs::read_to_string(h.join("looknfeel.lua"))
                .unwrap()
                .contains("hl.window_rule")
        );
        install(&bl, &bk).unwrap();
        assert_eq!(fs::read_to_string(h.join("bindings.lua")).unwrap(), after);
        assert_eq!(uninstall(&bl, &bk).unwrap(), 3);
        assert_eq!(
            fs::read_to_string(h.join("bindings.lua")).unwrap(),
            "-- my bindings\n"
        );
        assert_eq!(
            fs::read_to_string(h.join("autostart.lua")).unwrap(),
            "o.exec_on_start(\"numouse daemon\")\n"
        );
        assert_eq!(uninstall(&bl, &bk).unwrap(), 0);
    }

    #[test]
    fn describe_shows_every_line_and_the_backup_dir() {
        let (_t, h, bk) = hypr();
        let d = describe(&blocks(&h, "/x/vozclip"), &bk);
        assert!(
            d.contains("bindings.lua")
                && d.contains("looknfeel.lua")
                && d.contains("autostart.lua")
        );
        assert!(d.contains("o.launch_on_start(\"/x/vozclip daemon\")"));
        assert!(d.contains(&bk.display().to_string()));
    }

    #[test]
    fn runtime_replaces_our_old_binding() {
        let ours =
            r#"[{"modmask":64,"key":"D","description":"VozClip start (hold)","release":false}]"#;
        let r = FakeRunner::default()
            .answer("hyprctl binds", ours)
            .answer("hyprctl eval", "ok");
        assert!(apply_runtime(&r, "/usr/bin/vozclip"));
        let calls = r.calls();
        assert!(calls.iter().any(|c| c.contains("hl.unbind(\"SUPER + D\")")));
        assert!(
            calls
                .iter()
                .any(|c| c.contains("o.bind_hold(\"SUPER + D\""))
        );
        assert!(calls.iter().any(|c| c.contains("hl.window_rule")));
    }
}
