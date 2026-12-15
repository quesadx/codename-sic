//! The web vault lives in memory and only ksic writes to it, so there is nothing to
//! watch. Starting a watcher reports that, and the shell carries on without one.

use std::path::Path;

use app_core::vault::Vault;

pub struct VaultWatcher;

#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error("the web build does not watch files")]
    Unsupported,
}

impl VaultWatcher {
    pub fn start(_vault: &Vault, _index_path: &Path) -> Result<Self, WatchError> {
        Err(WatchError::Unsupported)
    }

    pub fn start_notify(
        _vault: &Vault,
        _index_path: &Path,
        _on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, WatchError> {
        Err(WatchError::Unsupported)
    }
}
