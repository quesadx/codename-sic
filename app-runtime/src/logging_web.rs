//! Web logging: nothing to install. The browser console gets panics from the web
//! entry point's panic hook.
// shortcut: tracing events are dropped on web, route them to the console when debugging needs it.

use std::path::Path;

use crate::RuntimeError;

pub struct LoggingGuard;

pub fn init(_log_dir: &Path) -> Result<LoggingGuard, RuntimeError> {
    Ok(LoggingGuard)
}
