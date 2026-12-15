//! Domain logic for ksic.
//!
//! This crate must never depend on GPUI. UI types stay in `app-ui`; this crate exchanges
//! plain strings, byte offsets and file paths.
// Tests run on the desktop only; D-0058 limits apply to code the web build runs.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

pub mod capture;
pub mod frontmatter;
pub mod fs;
pub mod index;
pub mod markdown;
pub mod note;
pub mod task;
pub mod vault;

/// The workspace version, for diagnostics.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::VERSION;

    #[test]
    fn version_is_present() {
        assert!(!VERSION.is_empty());
    }
}
