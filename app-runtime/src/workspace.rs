//! Vault-local workspace state: open tabs, the selected tab and folded folders.
//!
//! Stored in `<vault>/.ksic/workspace.json` so it travels with the vault and can be
//! versioned. The note walk skips dot-directories, so the file never counts as a
//! note; a missing or malformed file is an empty workspace.

use app_core::fs;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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
    /// A drawing, by its vault-relative path.
    Drawing {
        path: String,
    },
    /// A non-note file ksic lists but cannot open, by its vault-relative path.
    File {
        path: String,
    },
    #[serde(other)]
    Unknown,
}

/// Which edge of the content area holds the split pane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitSide {
    Left,
    #[default]
    Right,
}

/// The one split pane: the tab it shows and which side it sits on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitEntry {
    pub tab: TabEntry,
    #[serde(default)]
    pub side: SplitSide,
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
    /// The split pane, when one is open, with its tab and edge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<SplitEntry>,
    /// Folded folders, vault-relative paths.
    #[serde(default)]
    pub collapsed: BTreeSet<String>,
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
                TabEntry::View(ViewEntry::Garden),
            ],
            active: Some(TabEntry::View(ViewEntry::Garden)),
            split: Some(SplitEntry {
                tab: TabEntry::note("split.md"),
                side: SplitSide::Left,
            }),
            collapsed: BTreeSet::from(["folder".to_owned()]),
        };
        workspace.save(root).expect("save");
        assert_eq!(Workspace::load(root), workspace);

        // A workspace from before splits loads with no split pane.
        fs::write(
            Workspace::path(root),
            r#"{"tabs":["a.md"],"active":"a.md"}"#,
        )
        .expect("write old workspace");
        let old = Workspace::load(root);
        assert_eq!(old.split, None);
        assert_eq!(old.tabs, [TabEntry::note("a.md")]);

        fs::write(Workspace::path(root), "{ not json").expect("write garbage");
        assert_eq!(Workspace::load(root), Workspace::default());
    }

    #[test]
    fn retired_task_and_project_state_reads_as_unknown() {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = temp.path();
        fs::create_dir_all(root.join(".ksic")).expect("state dir");
        fs::write(
            Workspace::path(root),
            r#"{"tabs":["a.md",{"view":"tasks"},{"view":"project","folder":"P"}],"task_grouping":"due","task_filter":"done"}"#,
        )
        .expect("write old workspace");

        let workspace = Workspace::load(root);
        assert_eq!(
            workspace.tabs,
            [
                TabEntry::note("a.md"),
                TabEntry::View(ViewEntry::Unknown),
                TabEntry::View(ViewEntry::Unknown)
            ]
        );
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
