//! The one file-access seam (D-0058). Desktop is plain `std::fs`; the web build uses
//! [`mem`], because `std::fs` compiles on wasm32 but fails at run time. The helpers
//! below replace `Path` methods and std calls that touch the disk or panic on wasm;
//! clippy's `disallowed-methods` points at them.

use std::path::Path;
use std::time::SystemTime;

#[cfg(not(target_family = "wasm"))]
pub use std::fs::*;

#[cfg(target_family = "wasm")]
pub use mem::*;

// Compiled on every target so its tests run on the desktop.
pub mod mem;

/// `Path::is_dir` through the seam.
pub fn is_dir(path: impl AsRef<Path>) -> bool {
    metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// `Path::is_file` through the seam.
pub fn is_file(path: impl AsRef<Path>) -> bool {
    metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// `Path::exists` through the seam: any error reads as absent.
pub fn path_exists(path: impl AsRef<Path>) -> bool {
    exists(path).unwrap_or(false)
}

/// The wall clock for file times and ages. `SystemTime::now` panics on wasm32.
pub fn now() -> SystemTime {
    // A clock before 1970 reads as the epoch; nothing ksic shows predates it.
    let since_epoch = std::time::Duration::try_from(jiff::Timestamp::now().as_duration());
    SystemTime::UNIX_EPOCH + since_epoch.unwrap_or_default()
}

/// A per-process tag for temp-file names. `std::process::id` panics on wasm32,
/// where there is only one process.
pub fn process_tag() -> u32 {
    #[cfg(not(target_family = "wasm"))]
    {
        #[allow(clippy::disallowed_methods)] // the one sanctioned call
        std::process::id()
    }
    #[cfg(target_family = "wasm")]
    {
        0
    }
}
