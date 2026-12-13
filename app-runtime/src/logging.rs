use std::io;
use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, fmt};

use crate::RuntimeError;

pub struct LoggingGuard {
    _guard: WorkerGuard,
}

pub fn init(log_dir: &Path) -> Result<LoggingGuard, RuntimeError> {
    let appender = tracing_appender::rolling::daily(log_dir, "ksic.log");
    // The default queue holds 128,000 lines and allocates (and touches) all of it up
    // front, about 4 MB. 1,024 is plenty for info-level lines; a full queue drops the
    // newest lines (lossy), never blocks the UI.
    let (file_writer, guard) = tracing_appender::non_blocking::NonBlockingBuilder::default()
        .buffered_lines_limit(1_024)
        .finish(appender);

    // The terminal stays quiet by default so CLI output remains scriptable; the
    // file records info-level diagnostics. RUST_LOG raises both when needed.
    let stderr_filter = env_filter("warn");
    let file_filter = env_filter("info");

    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .with_writer(io::stderr)
                .with_filter(stderr_filter),
        )
        .with(
            fmt::layer()
                .with_writer(file_writer)
                .with_ansi(false)
                .with_filter(file_filter),
        )
        .try_init()
        .map_err(|err| RuntimeError::Logging(err.to_string()))?;

    Ok(LoggingGuard { _guard: guard })
}

fn env_filter(default: &str) -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default))
}
