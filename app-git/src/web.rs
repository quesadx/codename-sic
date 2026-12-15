//! The web build has no local git repositories (D-0058): every path reads as "not a
//! repository", so the project UI shows no git facts.

use std::path::Path;

use crate::RepoSnapshot;

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("git is not available in the web build")]
    Unavailable,
}

pub fn snapshot(_path: &Path, _log_limit: usize) -> Result<RepoSnapshot, GitError> {
    Err(GitError::Unavailable)
}

pub fn remote_url(_path: &Path) -> Option<String> {
    None
}
