//! Application runtime services shared by the CLI and the UI.
//!
//! This crate owns logging, filesystem locations and background index maintenance.
//! It must never depend on GPUI; UI code calls into it through plain paths and
//! functions.
// Tests run on the desktop only; D-0058 limits apply to code the web build runs.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod config;
pub mod garden;
// The web build has no log files and no file watcher (D-0058).
#[cfg_attr(target_family = "wasm", path = "logging_web.rs")]
mod logging;
mod paths;
#[cfg_attr(target_family = "wasm", path = "watch_web.rs")]
pub mod watch;
pub mod workspace;

use std::path::{Path, PathBuf};

use app_core::index::{Index, IndexError, SyncStats};
use app_core::vault::Vault;

pub use config::{Config, DEFAULT_INBOX, GardenTime, Keymap, SaveSettingsError, Settings, Theme};
pub use paths::{AppPaths, home_dir};
pub use watch::{VaultWatcher, WatchError};

/// Reconcile a vault's index with its files, without a watcher.
///
/// Used at startup and whenever watching is unavailable or unreliable.
pub fn rescan(vault: &Vault, index_path: &Path) -> Result<SyncStats, IndexError> {
    let mut index = Index::open(index_path)?;
    index.rescan(vault)
}

/// Startup failures that should stop the process with a clear message.
#[derive(Debug, thiserror::Error)]
pub enum RuntimeError {
    #[error("could not determine the {0} directory")]
    MissingDir(&'static str),
    #[error("failed to create {kind} directory {path}: {source}")]
    CreateDir {
        kind: &'static str,
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("failed to install the tracing subscriber: {0}")]
    Logging(String),
}

/// Keeps the logging worker alive for the lifetime of the process.
pub struct Runtime {
    pub paths: AppPaths,
    _logging: logging::LoggingGuard,
}

/// Resolve the standard paths, create them, and start logging.
pub fn init() -> Result<Runtime, RuntimeError> {
    let paths = AppPaths::resolve()?;
    init_with_paths(paths)
}

/// Same as [`init`], but with caller-supplied paths (tests, alternate profiles).
pub fn init_with_paths(paths: AppPaths) -> Result<Runtime, RuntimeError> {
    paths.ensure_dirs()?;
    let logging = logging::init(&paths.log_dir())?;
    tracing::info!(version = app_core::VERSION, "ksic starting");
    Ok(Runtime {
        paths,
        _logging: logging,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logging_writes_a_startup_line_and_messages_to_a_file() {
        let temp = tempfile::tempdir().expect("temp dir");
        let paths = AppPaths::from_dirs(
            temp.path().join("config"),
            temp.path().join("data"),
            temp.path().join("state"),
        );

        let runtime = init_with_paths(paths.clone()).expect("runtime starts");
        tracing::info!("runtime-test-marker");
        drop(runtime);

        let log_dir = paths.log_dir();
        let contents = app_core::fs::read_dir(&log_dir)
            .expect("log dir")
            .filter_map(Result::ok)
            .map(|entry| app_core::fs::read_to_string(entry.path()).unwrap_or_default())
            .collect::<String>();

        assert!(contents.contains("runtime-test-marker"), "log: {contents}");
        assert!(contents.contains("ksic starting"), "log: {contents}");

        // A panic leaves a readable line in panic.log, written before any unwinding.
        let _ = std::panic::catch_unwind(|| panic!("panic-test-marker"));
        let _ = std::panic::take_hook();
        let panic_log = app_core::fs::read_to_string(log_dir.join("panic.log")).expect("panic.log");
        assert!(panic_log.contains("panic-test-marker"), "{panic_log}");
    }
}
