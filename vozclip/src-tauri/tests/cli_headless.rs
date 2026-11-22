//! Guardrail 2: every command except `daemon` runs without a display.
use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_vozclip"))
        .args(args)
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DISPLAY")
        .env(
            "XDG_CONFIG_HOME",
            std::env::temp_dir().join("vozclip-headless-cfg"),
        )
        .env(
            "XDG_DATA_HOME",
            std::env::temp_dir().join("vozclip-headless-data"),
        )
        .output()
        .expect("binary runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn help_runs_without_display() {
    let (code, stdout, _) = run(&["--help"]);
    assert_eq!(code, 0);
    assert!(stdout.contains("SUPER + D"));
}

#[test]
fn terminal_commands_never_need_gtk() {
    for args in [
        &["config", "path"][..],
        &["key", "status"],
        &["history", "list"],
        &["doctor"],
        &["language"],
    ] {
        let (code, _, stderr) = run(args);
        assert!(
            !stderr.contains("Failed to initialize gtk") && !stderr.contains("panicked"),
            "{args:?} touched GTK or panicked: {stderr}"
        );
        assert!(code >= 0, "{args:?} was killed");
    }
}

#[test]
fn bad_arguments_exit_2() {
    let (code, _, _) = run(&["config", "set"]);
    assert_eq!(code, 2);
}
