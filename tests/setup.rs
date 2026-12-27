//! The `ubi setup` command as the install scripts call it.
#![cfg(feature = "native-ui")]

use std::process::{Command, Stdio};

fn setup(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ubi"))
        .arg("setup")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn probe_is_silent() {
    let output = setup(&["--probe"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
}

#[test]
fn unknown_argument_is_rejected() {
    let output = setup(&["--nope"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--nope"));
}

#[test]
fn menu_without_a_terminal_explains_itself() {
    let output = setup(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("--yes"));
}
