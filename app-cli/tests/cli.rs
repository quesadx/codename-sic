#![allow(clippy::unwrap_used)]

use std::process::Command;

fn sic() -> (tempfile::TempDir, Command) {
    let dir = tempfile::tempdir().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_sic"));
    command
        .env("SIC_CONFIG_DIR", dir.path().join("config"))
        .env("SIC_DATA_DIR", dir.path().join("data"))
        .env("SIC_STATE_DIR", dir.path().join("state"));
    (dir, command)
}

#[test]
fn version_flag_prints_the_package_version() {
    let (_dir, mut command) = sic();
    let output = command.arg("--version").output().unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("sic {}", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn unknown_argument_exits_non_zero() {
    let (_dir, mut command) = sic();
    let output = command.arg("--not-a-flag").output().unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown argument"));
}

#[test]
fn startup_creates_a_log_file_under_the_state_directory() {
    let (dir, mut command) = sic();
    let output = command.arg("--version").output().unwrap();
    assert!(output.status.success());

    let logs = dir.path().join("state").join("logs");
    let has_log = std::fs::read_dir(logs)
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().starts_with("sic.log"));
    assert!(has_log);
}
