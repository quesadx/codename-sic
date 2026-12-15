// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use serde_json::Value;
use tempfile::TempDir;

struct Env {
    dir: TempDir,
    vault: PathBuf,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let vault = dir.path().join("vault");
        fs::create_dir_all(&vault).unwrap();
        Self { dir, vault }
    }

    fn note(&self, relative: &str, text: &str) {
        let path = self.vault.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn command(&self) -> Command {
        let mut command = self.base_command();
        command.arg("--vault").arg(&self.vault);
        command
    }

    fn base_command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ksic"));
        command
            .env("KSIC_CONFIG_DIR", self.dir.path().join("config"))
            .env("KSIC_DATA_DIR", self.dir.path().join("data"))
            .env("KSIC_STATE_DIR", self.dir.path().join("state"));
        command
    }

    fn output(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn version_flag_prints_the_package_version() {
    let env = Env::new();
    let output = env.base_command().arg("--version").output().unwrap();

    assert!(output.status.success());
    assert_eq!(
        stdout(&output).trim(),
        format!("ksic {}", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn unknown_argument_exits_non_zero() {
    let env = Env::new();
    let output = env.base_command().arg("--not-a-flag").output().unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("unexpected argument"));
}

#[test]
fn note_ls_exits_cleanly_when_the_reader_closes_the_pipe() {
    let env = Env::new();
    let name = "x".repeat(60);
    for index in 0..2_000 {
        env.note(&format!("notes/{index:04}-{name}.md"), "note");
    }

    let mut child = env
        .command()
        .args(["note", "ls"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
}

#[test]
fn note_show_exits_cleanly_when_the_reader_closes_the_pipe() {
    let env = Env::new();
    env.note("one.md", &"x".repeat(512));

    let mut child = env
        .command()
        .args(["note", "show", "one.md"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!String::from_utf8_lossy(&output.stderr).contains("panicked"));
}

#[test]
fn secret_set_rejects_unknown_names() {
    let env = Env::new();
    let output = env.output(&["secret", "set", "not-a-secret"]);

    assert_eq!(output.status.code(), Some(2));
    let error = stderr(&output);
    assert!(error.contains("unknown secret name"), "{error}");
}

#[test]
fn startup_creates_a_log_file_under_the_state_directory() {
    let env = Env::new();
    let output = env.output(&["note", "ls"]);
    assert!(output.status.success());

    let logs = env.dir.path().join("state").join("logs");
    let has_log = fs::read_dir(logs)
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| entry.file_name().to_string_lossy().starts_with("ksic.log"));
    assert!(has_log);
}

#[test]
fn help_and_version_have_no_side_effects() {
    let env = Env::new();
    for flag in ["--help", "--version"] {
        let output = env.base_command().arg(flag).output().unwrap();
        assert!(output.status.success(), "{flag}");
    }
    let help = stdout(&env.base_command().arg("--help").output().unwrap());
    assert!(!help.contains("secret"), "{help}");
    for dir in ["config", "data", "state"] {
        assert!(
            !env.dir.path().join(dir).exists(),
            "{flag} created {dir}",
            flag = "--help"
        );
    }
}

#[test]
fn note_ls_lists_sorted_relative_paths() {
    let env = Env::new();
    env.note("b.md", "# B\n");
    env.note("a.md", "# A\n");
    env.note("sub/c.md", "# C\n");
    env.note("skip.txt", "not a note");
    env.note(".hidden.md", "# hidden\n");

    let output = env.output(&["note", "ls"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(stdout(&output), "a.md\nb.md\nsub/c.md\n");

    let output = env.output(&["note", "ls", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let listed: Vec<String> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(listed, ["a.md", "b.md", "sub/c.md"]);
}

#[test]
fn note_show_prints_exact_bytes() {
    let env = Env::new();
    let text = "---\r\ntitle: Exact\r\n---\r\nline one\r\nline two";
    env.note("exact.md", text);

    let output = env.output(&["note", "show", "exact.md"]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(output.stdout, text.as_bytes());
    assert!(output.stderr.is_empty());

    let output = env.output(&["note", "show", "exact.md", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let shown: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(shown["path"], "exact.md");
    assert_eq!(shown["text"], text);
}

#[test]
fn note_show_rejects_paths_outside_the_vault() {
    let env = Env::new();
    env.note("a.md", "# A\n");

    let output = env.output(&["note", "show", "../outside.md"]);
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(error.contains("must stay relative"), "{error}");
    assert!(!error.contains("panicked"), "{error}");
}

#[test]
fn search_returns_path_and_snippet_after_rebuild() {
    let env = Env::new();
    env.note("one.md", "# One\n\nA hello from the index.\n");
    env.note("two.md", "# Two\n\nunrelated words\n");
    env.note("three.md", "# Three\n\nhello again\n");

    let rebuilt = env.output(&["index", "rebuild"]);
    assert!(rebuilt.status.success(), "{}", stderr(&rebuilt));
    assert_eq!(stdout(&rebuilt), "indexed 3 notes\n");

    let output = env.output(&["search", "hello"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("one.md: ")));
    assert!(lines.iter().any(|line| line.starts_with("three.md: ")));
    assert!(lines.iter().all(|line| line.contains("hello")));

    let output = env.output(&["search", "hello", "--json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let hits: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().any(|hit| {
        hit["path"] == "one.md" && hit["snippet"].as_str().unwrap().contains("hello")
    }));
}

#[test]
fn index_rebuild_reports_counts_and_is_deterministic() {
    let env = Env::new();
    env.note("a.md", "# A\n\nhello\n");
    env.note("b.md", "# B\n\nworld\n");

    let first = env.output(&["index", "rebuild"]);
    let second = env.output(&["index", "rebuild"]);
    assert!(first.status.success(), "{}", stderr(&first));
    assert!(second.status.success(), "{}", stderr(&second));
    assert_eq!(stdout(&first), "indexed 2 notes\n");
    assert_eq!(stdout(&first), stdout(&second));
}

#[test]
fn index_rescan_reports_added_and_removed_notes() {
    let env = Env::new();
    env.note("a.md", "# A\n");
    assert!(env.output(&["index", "rebuild"]).status.success());

    env.note("b.md", "# B\n");
    let added = env.output(&["index", "rescan"]);
    assert!(added.status.success(), "{}", stderr(&added));
    assert_eq!(stdout(&added), "indexed 1, unchanged 1, removed 0\n");

    fs::remove_file(env.vault.join("a.md")).unwrap();
    let removed = env.output(&["index", "rescan"]);
    assert!(removed.status.success(), "{}", stderr(&removed));
    assert_eq!(stdout(&removed), "indexed 0, unchanged 1, removed 1\n");
}

#[test]
fn vault_info_reports_root_notes_and_index_state() {
    let env = Env::new();
    env.note("a.md", "# A\n");
    env.note("b.md", "# B\n");

    let output = env.output(&["vault", "info"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("notes: 2"), "{text}");
    assert!(text.contains("not built"), "{text}");

    let output = env.output(&["vault", "info", "--json"]);
    let info: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(info["notes"], 2);
    assert!(info["indexed"].is_null());

    assert!(env.output(&["index", "rebuild"]).status.success());
    let output = env.output(&["vault", "info", "--json"]);
    let info: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(info["indexed"], 2);
}

#[test]
fn missing_vault_is_actionable() {
    let env = Env::new();
    let missing = env.dir.path().join("missing");
    let output = env
        .base_command()
        .arg("--vault")
        .arg(&missing)
        .args(["note", "ls"])
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(error.contains("vault does not exist"), "{error}");
    assert!(!error.contains("panicked"), "{error}");
}

#[test]
fn search_without_an_index_points_at_rebuild() {
    let env = Env::new();
    env.note("a.md", "# A\n\nhello\n");

    let output = env.output(&["search", "hello"]);
    assert_eq!(output.status.code(), Some(1));
    let error = stderr(&output);
    assert!(error.contains("no index"), "{error}");
    assert!(error.contains("index rebuild"), "{error}");
    assert!(!error.contains("panicked"), "{error}");
}
