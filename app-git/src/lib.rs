//! Read-only local git facts for project dashboards.
//!
//! Only opening, status, branch/upstream and log are exposed. Network and write
//! operations stay with the system `git` CLI so credentials, hooks and SSH config
//! match the user's environment.
// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]

use jiff::Timestamp;

// libgit2 does not build for the browser (D-0058); the web build has no git panes.
#[cfg_attr(target_family = "wasm", path = "web.rs")]
mod native;
pub use native::{GitError, remote_url, snapshot};

/// One repository state as the dashboard shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoSnapshot {
    /// Local branch name; `None` for a detached or unborn HEAD.
    pub branch: Option<String>,
    /// Short id of HEAD's commit; `None` for a repository without commits.
    pub head: Option<String>,
    pub staged: usize,
    pub unstaged: usize,
    pub untracked: usize,
    pub conflicted: usize,
    pub ahead: usize,
    pub behind: usize,
    /// Newest first, at most the requested limit.
    pub commits: Vec<CommitSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitSummary {
    pub id: String,
    pub summary: String,
    pub author: String,
    pub time: Timestamp,
}
