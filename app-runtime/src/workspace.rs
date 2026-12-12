//! Vault-local workspace state: open tabs, the active note and folded folders.
//!
//! Stored in `<vault>/.ksic/workspace.json` so it travels with the vault and can be
//! versioned. The note walk skips dot-directories, so the file never counts as a
//! note; a missing or malformed file is an empty workspace.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The Tasks pane grouping. A missing or older field reads as By project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskGrouping {
    #[default]
    Project,
    Due,
}

/// One vault's saved workspace.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    /// Note tabs in strip order, vault-relative paths.
    #[serde(default)]
    pub tabs: Vec<String>,
    /// The active tab's path; None when no tab was open.
    #[serde(default)]
    pub active: Option<String>,
    /// Folded folders, vault-relative paths.
    #[serde(default)]
    pub collapsed: BTreeSet<String>,
    /// The Tasks pane grouping.
    #[serde(default)]
    pub task_grouping: TaskGrouping,
}

/// The vault's own state directory: durable settings and keymap beside the disposable
/// `workspace.json` (D-0048).
pub fn ksic_dir(root: &Path) -> PathBuf {
    root.join(".ksic")
}

/// Create `.ksic/` and, once, a `.gitignore` for the one disposable file so the rest
/// commits with the vault. An existing `.gitignore` is the user's and is left alone.
fn ensure_ksic_dir(root: &Path) -> std::io::Result<PathBuf> {
    let dir = ksic_dir(root);
    fs::create_dir_all(&dir)?;
    let ignore = dir.join(".gitignore");
    if !ignore.exists() {
        crate::config::write_atomic(&ignore, b"workspace.json\n")?;
    }
    Ok(dir)
}

impl Workspace {
    pub fn path(root: &Path) -> PathBuf {
        ksic_dir(root).join("workspace.json")
    }

    /// Read the workspace; a missing, unreadable or malformed file is empty.
    pub fn load(root: &Path) -> Self {
        let path = Self::path(root);
        match fs::read_to_string(&path) {
            Ok(text) => match serde_json_lenient::from_str(&text) {
                Ok(workspace) => workspace,
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "could not parse workspace state");
                    Self::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "could not read workspace state");
                Self::default()
            }
        }
    }

    /// Write the workspace atomically, creating `.ksic` on first use.
    pub fn save(&self, root: &Path) -> std::io::Result<()> {
        let path = ensure_ksic_dir(root)?.join("workspace.json");
        let text = serde_json_lenient::to_string_pretty(self)
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        crate::config::write_atomic(&path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_falls_back_to_empty() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        assert_eq!(Workspace::load(root), Workspace::default());

        let workspace = Workspace {
            tabs: vec!["a.md".to_owned(), "folder/b.md".to_owned()],
            active: Some("folder/b.md".to_owned()),
            collapsed: BTreeSet::from(["folder".to_owned()]),
            task_grouping: TaskGrouping::Due,
        };
        workspace.save(root).expect("save");
        assert_eq!(Workspace::load(root), workspace);

        fs::write(Workspace::path(root), "{ not json").expect("write garbage");
        assert_eq!(Workspace::load(root), Workspace::default());
    }

    #[test]
    fn an_older_workspace_reads_tasks_by_project() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        fs::create_dir_all(root.join(".ksic")).expect("state dir");
        fs::write(
            Workspace::path(root),
            r#"{"tabs":["a.md"],"active":"a.md","collapsed":["x"]}"#,
        )
        .expect("write old workspace");

        let workspace = Workspace::load(root);
        assert_eq!(workspace.task_grouping, TaskGrouping::Project);
        assert_eq!(workspace.tabs, ["a.md"]);
    }

    #[test]
    fn saving_writes_a_gitignore_for_only_the_disposable_file() {
        let temp = tempfile::tempdir().expect("temp dir");
        let ignore = temp.path().join(".ksic/.gitignore");

        Workspace::default().save(temp.path()).expect("save");
        assert_eq!(
            fs::read_to_string(&ignore).expect("ignore"),
            "workspace.json\n"
        );

        // A later save, or a hand-edited file, is never rewritten.
        fs::write(&ignore, "workspace.json\nmine\n").expect("edit");
        Workspace::default().save(temp.path()).expect("save again");
        assert_eq!(
            fs::read_to_string(&ignore).expect("ignore"),
            "workspace.json\nmine\n"
        );
    }
}
