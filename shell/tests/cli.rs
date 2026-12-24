//! Exercise actual exit codes and stream ownership without sourcing user startup files.
use std::io::Write;
use std::process::{Command, Stdio};
const BIN: &str = env!("CARGO_BIN_EXE_weft");

#[test]
fn help_identifies_the_built_feature_set() {
    let help = Command::new(BIN).arg("--help").output().unwrap();
    assert!(help.status.success());
    let text = String::from_utf8(help.stdout).unwrap();
    assert!(text.contains("--clean") && text.contains("--offline"));
    assert_eq!(text.contains("--allow-cloud"), cfg!(feature = "ai"));
    assert_eq!(text.contains("Standalone build"), !cfg!(feature = "ai"));
}

#[test]
fn command_receives_arguments_and_preserves_status() {
    let output = Command::new(BIN)
        .args(["-c", r#"printf '%s:%s' "$0" "$1"; exit 23"#, "tool", "a b"])
        .output()
        .unwrap();
    assert_eq!(output.stdout, b"tool:a b");
    assert_eq!(output.status.code(), Some(23));
}

#[test]
fn stdin_executes_compound_commands_without_ai_routing() {
    let mut child = Command::new(BIN)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"for i in a b; do\n echo $i\ndone\nfalse\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.stdout, b"a\nb\n");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn prompt_and_editor_controls_are_interactive_only() {
    let output = Command::new(BIN)
        .env_remove("PS1")
        .args(["-c", r#"printf '%s %s' "${PS1-unset}" "/plan""#])
        .output()
        .unwrap();
    assert_eq!(output.stdout, b"unset /plan");
}

#[test]
fn clustered_options_and_pipefail_are_applied_before_execution() {
    let result = Command::new(BIN)
        .args(["-euo", "pipefail", "-c", "false | true; echo unexpected"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    let result = Command::new(BIN)
        .args(["-e", "+e", "-c", "false; echo yes"])
        .output()
        .unwrap();
    assert_eq!(result.stdout, b"yes\n");
    let invalid = Command::new(BIN)
        .args(["-o", "pipefail_typo", "-c", "echo unexpected"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
}

#[test]
fn standard_input_arguments_keep_their_original_boundaries() {
    let mut child = Command::new(BIN)
        .args(["-s", "--", "a b", "--version"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"printf '%s:%s:%s' \"$#\" \"$1\" \"$2\"\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.stdout, b"2:a b:--version");
}

#[test]
fn syntax_only_mode_does_not_run_the_command() {
    let output = Command::new(BIN)
        .args(["-nc", "echo unexpected"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn login_flag_can_be_used_without_loading_profiles() {
    let output = Command::new(BIN)
        .args(["--noprofile", "-lc", "shopt -q login_shell && echo login"])
        .output()
        .unwrap();
    assert_eq!(output.stdout, b"login\n");
}

#[test]
fn a_syntax_error_returns_a_nonzero_status_in_check_mode() {
    let output = Command::new(BIN).args(["-nc", "if true"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
}
