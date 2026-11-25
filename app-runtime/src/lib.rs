//! Application runtime services shared by the CLI and the UI.
//!
//! This crate owns logging and filesystem locations. It must never depend on GPUI;
//! UI code calls into it through plain paths and functions.

mod logging;
mod paths;

use std::path::PathBuf;

pub use paths::AppPaths;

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
    tracing::info!(version = app_core::VERSION, "sic starting");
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
        let contents = std::fs::read_dir(&log_dir)
            .expect("log dir")
            .filter_map(Result::ok)
            .map(|entry| std::fs::read_to_string(entry.path()).unwrap_or_default())
            .collect::<String>();

        assert!(contents.contains("runtime-test-marker"), "log: {contents}");
        assert!(contents.contains("sic starting"), "log: {contents}");
    }
}
