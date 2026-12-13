//! Read-only local git facts for project dashboards.
//!
//! Only opening, status, branch/upstream and log are exposed. Network and write
//! operations stay with the system `git` CLI so credentials, hooks and SSH config
//! match the user's environment.

use std::path::{Path, PathBuf};

use git2::{BranchType, Repository, RepositoryOpenFlags, Sort, Status, StatusOptions};
use jiff::Timestamp;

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

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("cannot open a git repository at {path}: {source}")]
    Open { path: PathBuf, source: git2::Error },
    #[error(transparent)]
    Git(#[from] git2::Error),
}

/// Open the repository whose root is `path` itself. It never walks upward: a project
/// folder that is not a repository, inside a vault that is one, would otherwise report
/// the vault's status and commits as its own.
fn open_here(path: &Path) -> Result<Repository, git2::Error> {
    Repository::open_ext(
        path,
        RepositoryOpenFlags::NO_SEARCH,
        std::iter::empty::<&std::ffi::OsStr>(),
    )
}

/// Read the repository rooted at `path`; a folder inside a repository is not one.
pub fn snapshot(path: &Path, log_limit: usize) -> Result<RepoSnapshot, GitError> {
    let repo = open_here(path).map_err(|source| GitError::Open {
        path: path.to_owned(),
        source,
    })?;

    let (head_id, branch) = match repo.head() {
        Ok(reference) => {
            let branch = reference
                .is_branch()
                .then(|| reference.shorthand().ok().map(str::to_owned))
                .flatten();
            (reference.target(), branch)
        }
        // An unborn branch has no commit yet; HEAD still names the branch.
        Err(_) => {
            let branch = repo
                .find_reference("HEAD")
                .ok()
                .and_then(|head| head.symbolic_target().ok().flatten().map(str::to_owned))
                .and_then(|target| target.strip_prefix("refs/heads/").map(str::to_owned));
            (None, branch)
        }
    };

    let counts = status_counts(&repo)?;
    let (ahead, behind) = if let Some(branch) = branch.as_deref() {
        ahead_behind(&repo, head_id, branch)
    } else {
        (0, 0)
    };
    let commits = match head_id {
        Some(_) => recent_commits(&repo, log_limit)?,
        None => Vec::new(),
    };

    Ok(RepoSnapshot {
        branch,
        head: head_id.map(|id| short_id(id.to_string().as_str())),
        staged: counts.staged,
        unstaged: counts.unstaged,
        untracked: counts.untracked,
        conflicted: counts.conflicted,
        ahead,
        behind,
        commits,
    })
}

/// The URL of a repository's `origin` remote, or of its first remote.
///
/// Read-only and local: a remote without a URL (a bare name or a broken config)
/// reads as `None`, and a path that is not a repository reads as `None` too.
pub fn remote_url(path: &Path) -> Option<String> {
    let repo = open_here(path).ok()?;
    let name = match repo.find_remote("origin") {
        Ok(_) => "origin".to_owned(),
        Err(_) => repo
            .remotes()
            .ok()?
            .iter()
            .filter_map(|name| name.ok().flatten())
            .next()?
            .to_owned(),
    };
    repo.find_remote(&name).ok()?.url().ok().map(str::to_owned)
}

#[derive(Default)]
struct Counts {
    staged: usize,
    unstaged: usize,
    untracked: usize,
    conflicted: usize,
}

fn status_counts(repo: &Repository) -> Result<Counts, GitError> {
    let mut options = StatusOptions::new();
    options
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .include_ignored(false);
    let statuses = repo.statuses(Some(&mut options))?;

    let mut counts = Counts::default();
    for entry in statuses.iter() {
        let status = entry.status();
        if status.is_conflicted() {
            counts.conflicted += 1;
            continue;
        }
        if status.intersects(
            Status::INDEX_NEW
                | Status::INDEX_MODIFIED
                | Status::INDEX_DELETED
                | Status::INDEX_RENAMED
                | Status::INDEX_TYPECHANGE,
        ) {
            counts.staged += 1;
        }
        // A path can be staged and modified at the same time (`AM`).
        if status.contains(Status::WT_NEW) {
            counts.untracked += 1;
        } else if status.intersects(
            Status::WT_MODIFIED | Status::WT_DELETED | Status::WT_RENAMED | Status::WT_TYPECHANGE,
        ) {
            counts.unstaged += 1;
        }
    }
    Ok(counts)
}

fn ahead_behind(repo: &Repository, head: Option<git2::Oid>, branch: &str) -> (usize, usize) {
    let Some(head) = head else {
        return (0, 0);
    };
    let upstream = repo
        .find_branch(branch, BranchType::Local)
        .and_then(|branch| branch.upstream())
        .and_then(|upstream| {
            upstream
                .get()
                .target()
                .ok_or_else(|| git2::Error::from_str("no upstream commit"))
        });
    let Ok(upstream) = upstream else {
        return (0, 0);
    };
    repo.graph_ahead_behind(head, upstream).unwrap_or((0, 0))
}

fn recent_commits(repo: &Repository, limit: usize) -> Result<Vec<CommitSummary>, GitError> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
    walk.push_head()?;

    let mut commits = Vec::with_capacity(limit.min(64));
    for oid in walk.take(limit) {
        let commit = repo.find_commit(oid?)?;
        let author = commit.author();
        commits.push(CommitSummary {
            id: short_id(commit.id().to_string().as_str()),
            summary: commit
                .summary()
                .ok()
                .flatten()
                .unwrap_or("(no commit message)")
                .to_owned(),
            author: author.name().unwrap_or("unknown").to_owned(),
            time: Timestamp::from_second(commit.time().seconds()).unwrap_or(Timestamp::UNIX_EPOCH),
        });
    }
    Ok(commits)
}

fn short_id(id: &str) -> String {
    id.chars().take(7).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use git2::{RepositoryInitOptions, Signature};
    use tempfile::tempdir;

    use super::*;

    fn init(path: &Path) -> Repository {
        let mut options = RepositoryInitOptions::new();
        options.initial_head("main");
        Repository::init_opts(path, &options).expect("init repo")
    }

    fn commit(repo: &Repository, file: &str, contents: &str, message: &str) -> git2::Oid {
        let workdir = repo.workdir().expect("workdir");
        fs::create_dir_all(workdir.join(file).parent().expect("parent")).expect("dirs");
        fs::write(workdir.join(file), contents).expect("file");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new(file)).expect("add");
        index.write().expect("write index");
        let tree_id = index.write_tree().expect("tree");
        let tree = repo.find_tree(tree_id).expect("tree");
        let signature = Signature::now("Test", "test@example.com").expect("signature");
        let parent = repo
            .head()
            .ok()
            .and_then(|head| head.target())
            .map(|oid| repo.find_commit(oid).expect("parent"));
        let parents: Vec<&git2::Commit> = parent.iter().collect();
        repo.commit(
            Some("HEAD"),
            &signature,
            &signature,
            message,
            &tree,
            &parents,
        )
        .expect("commit")
    }

    #[test]
    fn clean_repo_reports_branch_and_newest_commits_first() {
        let directory = tempdir().expect("temp dir");
        let repo = init(directory.path());
        commit(&repo, "a.txt", "one\n", "first");
        commit(&repo, "b.txt", "two\n", "second");

        let state = snapshot(directory.path(), 10).expect("snapshot");
        assert_eq!(state.branch.as_deref(), Some("main"));
        assert_eq!(state.head.as_ref().map(String::len), Some(7));
        assert_eq!(state.staged, 0);
        assert_eq!(state.unstaged, 0);
        assert_eq!(state.untracked, 0);
        assert_eq!(state.conflicted, 0);
        assert_eq!((state.ahead, state.behind), (0, 0));
        assert_eq!(state.commits.len(), 2);
        assert_eq!(state.commits[0].summary, "second");
        assert_eq!(state.commits[1].summary, "first");
        assert_eq!(state.commits[0].author, "Test");

        let one = snapshot(directory.path(), 1).expect("limited");
        assert_eq!(one.commits.len(), 1);
        assert_eq!(one.commits[0].summary, "second");
    }

    #[test]
    fn status_counts_modified_staged_and_untracked_files_once() {
        let directory = tempdir().expect("temp dir");
        let repo = init(directory.path());
        commit(&repo, "tracked.txt", "base\n", "base");

        let workdir = directory.path();
        fs::write(workdir.join("tracked.txt"), "changed\n").expect("modify");
        fs::write(workdir.join("staged.txt"), "new\n").expect("staged file");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new("staged.txt")).expect("add");
        index.write().expect("write index");
        fs::write(workdir.join("untracked.txt"), "loose\n").expect("untracked");

        let snapshot = snapshot(workdir, 5).expect("snapshot");
        assert_eq!(snapshot.staged, 1, "{snapshot:?}");
        assert_eq!(snapshot.unstaged, 1, "{snapshot:?}");
        assert_eq!(snapshot.untracked, 1, "{snapshot:?}");
        assert_eq!(snapshot.conflicted, 0);
    }

    #[test]
    fn a_file_can_be_staged_and_modified_at_once() {
        let directory = tempdir().expect("temp dir");
        let repo = init(directory.path());
        commit(&repo, "tracked.txt", "base\n", "base");

        let workdir = directory.path();
        fs::write(workdir.join("new.txt"), "first\n").expect("new file");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new("new.txt")).expect("add");
        index.write().expect("write index");
        fs::write(workdir.join("new.txt"), "second\n").expect("modify after add");

        let snapshot = snapshot(workdir, 5).expect("snapshot");
        assert_eq!(snapshot.staged, 1, "{snapshot:?}");
        assert_eq!(snapshot.unstaged, 1, "{snapshot:?}");
        assert_eq!(snapshot.untracked, 0, "{snapshot:?}");
    }

    #[test]
    fn counts_commits_ahead_of_the_upstream() {
        let directory = tempdir().expect("temp dir");
        let remote = directory.path().join("remote.git");
        git2::Repository::init_bare(&remote).expect("bare remote");
        let work = directory.path().join("work");
        let repo = init(&work);
        commit(&repo, "a.txt", "one\n", "first");
        repo.remote("origin", remote.to_str().expect("remote path"))
            .expect("add remote");
        repo.find_remote("origin")
            .expect("remote")
            .push(&["refs/heads/main:refs/heads/main"], None)
            .expect("push");
        repo.find_branch("main", BranchType::Local)
            .expect("branch")
            .set_upstream(Some("origin/main"))
            .expect("upstream");
        commit(&repo, "b.txt", "two\n", "second");

        let snapshot = snapshot(&work, 5).expect("snapshot");
        assert_eq!(snapshot.ahead, 1, "{snapshot:?}");
        assert_eq!(snapshot.behind, 0, "{snapshot:?}");
    }

    #[test]
    fn remote_url_prefers_origin_then_the_first_remote() {
        let directory = tempdir().expect("temp dir");
        let repo = init(directory.path());
        assert_eq!(remote_url(directory.path()), None);

        repo.remote("upstream", "https://gitlab.com/o/r.git")
            .expect("upstream remote");
        assert_eq!(
            remote_url(directory.path()).as_deref(),
            Some("https://gitlab.com/o/r.git"),
            "the first remote stands in for a missing origin"
        );

        repo.remote("origin", "git@github.com:o/r.git")
            .expect("origin remote");
        assert_eq!(
            remote_url(directory.path()).as_deref(),
            Some("git@github.com:o/r.git")
        );
        assert_eq!(remote_url(&directory.path().join("missing")), None);
    }

    #[test]
    fn a_folder_inside_a_repository_is_not_itself_a_repository() {
        let directory = tempdir().expect("temp dir");
        let repo = init(directory.path());
        commit(&repo, "a.txt", "one\n", "first");
        repo.remote("origin", "git@github.com:o/r.git")
            .expect("origin remote");
        let inner = directory.path().join("notes/project");
        fs::create_dir_all(&inner).expect("inner folder");

        assert!(snapshot(&inner, 5).is_err());
        assert_eq!(remote_url(&inner), None);
        assert!(snapshot(directory.path(), 5).is_ok());
    }

    #[test]
    fn unborn_repo_has_a_branch_and_no_commits() {
        let directory = tempdir().expect("temp dir");
        init(directory.path());
        let snapshot = snapshot(directory.path(), 5).expect("snapshot");
        assert_eq!(snapshot.branch.as_deref(), Some("main"));
        assert_eq!(snapshot.head, None);
        assert!(snapshot.commits.is_empty());
    }

    #[test]
    fn missing_and_non_repo_paths_error_with_context() {
        let directory = tempdir().expect("temp dir");
        let missing = directory.path().join("missing");
        let error = snapshot(&missing, 5).expect_err("missing repo");
        assert!(error.to_string().contains("missing"), "{error}");

        let plain = directory.path().join("plain");
        fs::create_dir_all(&plain).expect("plain dir");
        let error = snapshot(&plain, 5).expect_err("not a repo");
        assert!(error.to_string().contains("plain"), "{error}");
    }
}
