//! Vault-local workspace state: open tabs, the selected tab and folded folders.
//!
//! Stored in `<vault>/.ksic/workspace.json` so it travels with the vault and can be
//! versioned. The note walk skips dot-directories, so the file never counts as a
//! note; a missing or malformed file is an empty workspace.

use app_core::fs;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The Tasks view's group-by toggle. A missing field reads as By project.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskGrouping {
    #[default]
    Project,
    /// One flat list. Older files called this By due, which was the same flat date
    /// order once the closed tasks had a filter of their own.
    #[serde(alias = "due")]
    Flat,
}

/// The Tasks view filter: which tasks the list shows. A missing field reads as Today.
///
/// Today, Upcoming, Overdue and No date list open tasks by their due date; Done lists
/// closed ones (done and cancelled).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskFilter {
    #[default]
    Today,
    Upcoming,
    Overdue,
    NoDate,
    Done,
}

/// One saved tab. A bare string is a note path, the only form older workspaces wrote,
/// so they keep loading.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TabEntry {
    /// A note tab, by vault-relative path.
    Note(String),
    /// A view tab: `{"view": "calendar"}`.
    View(ViewEntry),
}

impl TabEntry {
    pub fn note(path: impl Into<String>) -> Self {
        Self::Note(path.into())
    }
}

/// A saved view tab. A kind this build does not know reads as `Unknown` and is
/// skipped on restore, so a newer file never blanks the whole workspace.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "view", rename_all = "snake_case")]
pub enum ViewEntry {
    Home,
    Calendar,
    Garden,
    Tasks,
    /// The project list.
    Projects,
    /// A project hub, by its vault-relative folder.
    Project {
        folder: String,
    },
    /// A drawing, by its vault-relative path.
    Drawing {
        path: String,
    },
    #[serde(other)]
    Unknown,
}

/// One vault's saved workspace.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    /// Tabs in strip order.
    #[serde(default)]
    pub tabs: Vec<TabEntry>,
    /// The selected tab; None when no tab was open.
    #[serde(default)]
    pub active: Option<TabEntry>,
    /// Folded folders, vault-relative paths.
    #[serde(default)]
    pub collapsed: BTreeSet<String>,
    /// The Tasks view's group-by toggle.
    #[serde(default)]
    pub task_grouping: TaskGrouping,
    /// The Tasks view's filter.
    #[serde(default)]
    pub task_filter: TaskFilter,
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
    if !app_core::fs::path_exists(&ignore) {
        crate::config::write_atomic(&ignore, b"workspace.json\n")?;
    }
    Ok(dir)
}

/// Write a durable state file in `<vault>/.ksic/` atomically, creating the directory
/// (and its `.gitignore`) on first use.
pub fn write_ksic_file(root: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    crate::config::write_atomic(&ensure_ksic_dir(root)?.join(name), bytes)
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
            tabs: vec![
                TabEntry::View(ViewEntry::Home),
                TabEntry::note("a.md"),
                TabEntry::View(ViewEntry::Calendar),
                TabEntry::note("folder/b.md"),
                TabEntry::View(ViewEntry::Project {
                    folder: "Projects/Sic".to_owned(),
                }),
                TabEntry::View(ViewEntry::Garden),
                TabEntry::View(ViewEntry::Tasks),
            ],
            active: Some(TabEntry::View(ViewEntry::Tasks)),
            collapsed: BTreeSet::from(["folder".to_owned()]),
            task_grouping: TaskGrouping::Flat,
            task_filter: TaskFilter::Overdue,
        };
        workspace.save(root).expect("save");
        assert_eq!(Workspace::load(root), workspace);

        fs::write(Workspace::path(root), "{ not json").expect("write garbage");
        assert_eq!(Workspace::load(root), Workspace::default());
    }

    #[test]
    fn an_older_workspace_reads_tasks_by_project_and_today() {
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
        assert_eq!(workspace.task_filter, TaskFilter::Today);
        assert_eq!(workspace.tabs, [TabEntry::note("a.md")]);
        assert_eq!(workspace.active, Some(TabEntry::note("a.md")));
    }

    #[test]
    fn the_old_by_due_grouping_reads_as_flat() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        fs::create_dir_all(root.join(".ksic")).expect("state dir");
        fs::write(Workspace::path(root), r#"{"task_grouping":"due"}"#).expect("write old");

        assert_eq!(Workspace::load(root).task_grouping, TaskGrouping::Flat);
    }

    #[test]
    fn an_unknown_view_kind_is_kept_apart_not_fatal() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        fs::create_dir_all(root.join(".ksic")).expect("state dir");
        fs::write(
            Workspace::path(root),
            r#"{"tabs":["a.md",{"view":"holograms"},{"view":"calendar"}],"active":{"view":"calendar"}}"#,
        )
        .expect("write newer workspace");

        let workspace = Workspace::load(root);
        assert_eq!(
            workspace.tabs,
            [
                TabEntry::note("a.md"),
                TabEntry::View(ViewEntry::Unknown),
                TabEntry::View(ViewEntry::Calendar),
            ]
        );
        assert_eq!(workspace.active, Some(TabEntry::View(ViewEntry::Calendar)));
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
