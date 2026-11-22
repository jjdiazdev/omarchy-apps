//! `vozclip doctor`: check the environment and explain every fix.
//! Exit code = number of failed required checks.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use serde::Serialize;

use crate::ipc::client::send;
use crate::ipc::protocol::Request;
use crate::platform::hypr_config::has_block;
use crate::platform::{Runner, SystemRunner, env};
use crate::secrets::{KeyringStore, Location, SecretError, SecretStore};
use crate::storage::Paths;

pub trait Probe {
    fn wayland(&self) -> bool;
    fn hyprland(&self) -> bool;
    fn exists(&self, program: &str) -> bool;
    /// `Ok(true)` when a key is stored.
    /// Where the key is (`None` = no key found).
    fn keyring(&self) -> Result<Option<Location>, SecretError>;
    /// Keyring files the Secret Service did not load (`None` = unknown).
    fn unloaded_keyrings(&self) -> Option<Vec<String>>;
    fn microphones(&self) -> usize;
    /// Contents of `~/.config/hypr/<name>`.
    fn hypr_file(&self, name: &str) -> Option<String>;
    fn daemon_running(&self) -> bool;
    fn settings_valid(&self) -> bool;
    /// Dictation language code (`en`/`es`).
    fn language(&self) -> String;
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    pub required: bool,
    pub fix: String,
}

fn check(name: &'static str, ok: bool, fix: impl Into<String>) -> Check {
    Check {
        name,
        ok,
        required: true,
        fix: fix.into(),
    }
}

pub fn checks(p: &dyn Probe) -> Vec<Check> {
    let setup = "Run: vozclip setup";
    let mut v = vec![
        check(
            "Wayland session",
            p.wayland(),
            "Log in to Hyprland (Wayland).",
        ),
        check(
            "Hyprland",
            p.hyprland(),
            "VozClip works on Omarchy (Hyprland).",
        ),
        check(
            "wtype installed",
            p.exists("wtype"),
            "Install: sudo pacman -S wtype",
        ),
        check(
            "wl-clipboard installed",
            p.exists("wl-copy"),
            "Install: sudo pacman -S wl-clipboard",
        ),
        check(
            "notify-send installed",
            p.exists("notify-send"),
            "Install: sudo pacman -S libnotify",
        ),
    ];
    let unloaded = p.unloaded_keyrings().unwrap_or_default();
    v.push(check(
        "System keyrings loaded",
        unloaded.is_empty(),
        format!(
            "gnome-keyring could not read: {}. This happens when another app stores a \
             multi-line secret in a keyring without a password. Restore a backup of \
             ~/.local/share/keyrings or check: journalctl --user -b | grep keyring",
            unloaded.join(", ")
        ),
    ));
    match p.keyring() {
        Ok(location) => {
            v.push(check("Keyring reachable", true, ""));
            let fix = if unloaded.is_empty() {
                "Run: vozclip key set"
            } else {
                "It may be in a keyring that was not loaded (see above); otherwise run: vozclip key set"
            };
            v.push(check("API key stored", location.is_some(), fix));
            if location == Some(Location::Legacy) {
                v.push(Check {
                    name: "Key in VozClip's own keyring",
                    ok: false,
                    required: false,
                    fix: "It is in the shared keyring; move it with: vozclip key migrate".into(),
                });
            }
        }
        Err(SecretError::Locked) => {
            v.push(check(
                "Keyring reachable",
                false,
                "The keyring is locked: unlock it and try again.",
            ));
        }
        Err(_) => v.push(check(
            "Keyring reachable",
            false,
            "No Secret Service: install and start gnome-keyring (sudo pacman -S gnome-keyring).",
        )),
    }
    v.push(check(
        "Microphone",
        p.microphones() > 0,
        "Connect a microphone and check it with: vozclip devices",
    ));
    let block = |f: &str| p.hypr_file(f).is_some_and(|t| has_block(&t));
    v.push(check("SUPER + D shortcut", block("bindings.lua"), setup));
    v.push(check("Overlay window rule", block("looknfeel.lua"), setup));
    v.push(check("Autostart", block("autostart.lua"), setup));
    v.push(check(
        "Settings valid",
        p.settings_valid(),
        "The settings file cannot be read. Restore it with: vozclip config reset",
    ));
    let lang = p.language();
    v.push(Check {
        name: "Dictation language",
        ok: true,
        required: false,
        fix: format!(
            "{} — change it with: vozclip language {}",
            crate::storage::settings::language_name(&lang),
            if lang == "es" { "en" } else { "es" }
        ),
    });
    v.push(Check {
        name: "Background process",
        ok: p.daemon_running(),
        required: false,
        fix: "Not running; it starts by itself when you press SUPER + D.".into(),
    });
    v
}

pub fn failures(v: &[Check]) -> usize {
    v.iter().filter(|c| c.required && !c.ok).count()
}

pub fn render(v: &[Check]) -> String {
    let mut out: Vec<String> = v
        .iter()
        .map(|c| match (c.ok, c.required) {
            (true, false) if !c.fix.is_empty() => format!("· {}: {}", c.name, c.fix),
            (true, _) => format!("✔ {}", c.name),
            (false, true) => format!("✘ {}\n    → {}", c.name, c.fix),
            (false, false) => format!("· {}: {}", c.name, c.fix),
        })
        .collect();
    let n = failures(v);
    out.push(String::new());
    out.push(if n == 0 {
        "All set. Hold SUPER + D and speak.".to_string()
    } else {
        format!("{n} problem(s) to fix.")
    });
    out.join("\n")
}

pub struct SystemProbe {
    paths: Paths,
    hypr_dir: PathBuf,
}

impl Probe for SystemProbe {
    fn wayland(&self) -> bool {
        env::is_wayland()
    }
    fn hyprland(&self) -> bool {
        env::is_hyprland()
    }
    fn exists(&self, program: &str) -> bool {
        SystemRunner.exists(program)
    }
    fn keyring(&self) -> Result<Option<Location>, SecretError> {
        KeyringStore::default()
            .locate()
            .map(|found| found.map(|(_, l)| l))
    }
    fn unloaded_keyrings(&self) -> Option<Vec<String>> {
        KeyringStore::default().unloaded_keyrings()
    }
    fn microphones(&self) -> usize {
        crate::audio::devices::list().map(|l| l.len()).unwrap_or(0)
    }
    fn hypr_file(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.hypr_dir.join(name)).ok()
    }
    fn daemon_running(&self) -> bool {
        send(
            &self.paths.socket_file(),
            &Request::Status,
            Duration::from_secs(1),
        )
        .is_ok()
    }
    fn language(&self) -> String {
        crate::storage::settings::load(&self.paths).language
    }
    fn settings_valid(&self) -> bool {
        match std::fs::read_to_string(self.paths.settings_file()) {
            Ok(t) => serde_json::from_str::<serde_json::Value>(&t).is_ok(),
            Err(_) => true, // missing file = defaults
        }
    }
}

pub fn hypr_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("~/.config"))
        .join("hypr")
}

pub fn run(json: bool) -> ExitCode {
    let paths = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => return super::Outcome::fail(e.to_string()).print(),
    };
    let v = checks(&SystemProbe {
        paths,
        hypr_dir: hypr_dir(),
    });
    let n = failures(&v);
    if json {
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    } else {
        println!("{}", render(&v));
    }
    ExitCode::from(n.min(255) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        all_ok: bool,
        keyring: Result<Option<Location>, SecretError>,
        unloaded: Vec<String>,
    }
    impl Probe for Fake {
        fn wayland(&self) -> bool {
            self.all_ok
        }
        fn hyprland(&self) -> bool {
            self.all_ok
        }
        fn exists(&self, p: &str) -> bool {
            self.all_ok || p == "wl-copy"
        }
        fn keyring(&self) -> Result<Option<Location>, SecretError> {
            self.keyring.clone()
        }
        fn unloaded_keyrings(&self) -> Option<Vec<String>> {
            Some(self.unloaded.clone())
        }
        fn microphones(&self) -> usize {
            usize::from(self.all_ok)
        }
        fn hypr_file(&self, _: &str) -> Option<String> {
            self.all_ok
                .then(|| "-- vozclip:begin\nx\n-- vozclip:end\n".into())
        }
        fn daemon_running(&self) -> bool {
            false
        }
        fn settings_valid(&self) -> bool {
            true
        }
        fn language(&self) -> String {
            "es".into()
        }
    }

    #[test]
    fn all_green_except_the_optional_daemon() {
        let v = checks(&Fake {
            all_ok: true,
            keyring: Ok(Some(Location::Own)),
            unloaded: vec![],
        });
        assert_eq!(failures(&v), 0);
        let r = render(&v);
        assert!(r.contains("All set") && r.contains("· Background process"));
    }

    #[test]
    fn each_failure_has_a_fix_and_counts() {
        let v = checks(&Fake {
            all_ok: false,
            keyring: Ok(None),
            unloaded: vec![],
        });
        assert!(v.iter().filter(|c| !c.ok).all(|c| !c.fix.is_empty()));
        assert_eq!(failures(&v), 9);
        assert!(render(&v).contains("→ Run: vozclip key set"));
    }

    #[test]
    fn locked_keyring_is_explained() {
        let v = checks(&Fake {
            all_ok: true,
            keyring: Err(SecretError::Locked),
            unloaded: vec![],
        });
        let c = v.iter().find(|c| c.name == "Keyring reachable").unwrap();
        assert!(!c.ok && c.fix.contains("locked"));
        assert!(!v.iter().any(|c| c.name == "API key stored"));
    }

    #[test]
    fn unloaded_keyring_and_legacy_key_are_reported() {
        let v = checks(&Fake {
            all_ok: true,
            keyring: Ok(None),
            unloaded: vec!["Default_keyring.keyring".into()],
        });
        let c = v
            .iter()
            .find(|c| c.name == "System keyrings loaded")
            .unwrap();
        assert!(!c.ok && c.fix.contains("Default_keyring.keyring"));
        let k = v.iter().find(|c| c.name == "API key stored").unwrap();
        assert!(!k.ok && k.fix.contains("not loaded"));
        let legacy = checks(&Fake {
            all_ok: true,
            keyring: Ok(Some(Location::Legacy)),
            unloaded: vec![],
        });
        assert_eq!(failures(&legacy), 0);
        assert!(render(&legacy).contains("key migrate"));
    }

    #[test]
    fn dictation_language_is_shown_as_info() {
        let v = checks(&Fake {
            all_ok: true,
            keyring: Ok(Some(Location::Own)),
            unloaded: vec![],
        });
        assert_eq!(failures(&v), 0);
        assert!(
            render(&v)
                .contains("· Dictation language: Spanish — change it with: vozclip language en")
        );
    }
}
