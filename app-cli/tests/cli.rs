#![allow(clippy::unwrap_used)]

use std::process::Command;

#[test]
fn version_flag_prints_the_package_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_sic"))
        .arg("--version")
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("sic {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn unknown_argument_exits_non_zero() {
    let output = Command::new(env!("CARGO_BIN_EXE_sic"))
        .arg("--not-a-flag")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown argument"));
}
