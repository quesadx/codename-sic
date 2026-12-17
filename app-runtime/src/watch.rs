//! Keep the derived index current when files change outside the app.
//!
//! Notify events are debounced, reduced to vault-relative note paths and applied
//! through [`Index::sync_paths`], which re-reads and hashes each candidate before
//! touching rows. Events for directories or unknown paths fall back to a full
//! [`Index::rescan`], which is also the explicit fallback when watching fails.
// Desktop-only module (dormant CalDAV, file watcher, log files): D-0058 web limits
// do not apply.
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use app_core::index::{Index, IndexError};
use app_core::vault::Vault;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_full::{
    DebounceEventResult, DebouncedEvent, Debouncer, RecommendedCache, new_debouncer,
};

const DEBOUNCE: Duration = Duration::from_millis(500);

/// A running vault watcher. Dropping it stops watching and joins the worker.
pub struct VaultWatcher {
    debouncer: Option<Debouncer<RecommendedWatcher, RecommendedCache>>,
    worker: Option<JoinHandle<()>>,
}

impl VaultWatcher {
    /// Watch a vault and keep its index current. Returns once watching is armed.
    pub fn start(vault: &Vault, index_path: &Path) -> Result<Self, WatchError> {
        Self::start_with(vault, index_path, DEBOUNCE, || {})
    }

    /// Like [`start`](Self::start), and call `on_change` on the worker thread after
    /// each batch that touched the vault, once the index reflects it.
    pub fn start_notify(
        vault: &Vault,
        index_path: &Path,
        on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, WatchError> {
        Self::start_with(vault, index_path, DEBOUNCE, on_change)
    }

    fn start_with(
        vault: &Vault,
        index_path: &Path,
        debounce: Duration,
        on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, WatchError> {
        Self::start_inner(vault, index_path, debounce, on_change).inspect_err(|error| {
            tracing::error!(
                error = %error,
                "vault watcher failed to start; use rescan to refresh the index"
            );
        })
    }

    fn start_inner(
        vault: &Vault,
        index_path: &Path,
        debounce: Duration,
        on_change: impl Fn() + Send + 'static,
    ) -> Result<Self, WatchError> {
        let index = Index::open(index_path)?;
        let (sender, receiver) = mpsc::channel();
        let mut debouncer = new_debouncer(debounce, Some(debounce), sender)?;
        debouncer
            .watch(vault.root(), RecursiveMode::Recursive)
            .map_err(|source| WatchError::Watch {
                path: vault.root().to_path_buf(),
                source,
            })?;

        let watched = vault.clone();
        let root = watched.root().to_path_buf();
        let worker = thread::Builder::new()
            .name("ksic-index-watch".to_owned())
            .spawn(move || run_worker(receiver, watched, index, on_change))?;
        tracing::info!(vault = %root.display(), "watching vault for changes");
        Ok(Self {
            debouncer: Some(debouncer),
            worker: Some(worker),
        })
    }
}

impl Drop for VaultWatcher {
    fn drop(&mut self) {
        if let Some(debouncer) = self.debouncer.take() {
            debouncer.stop();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run_worker(
    receiver: Receiver<DebounceEventResult>,
    vault: Vault,
    mut index: Index,
    on_change: impl Fn(),
) {
    // Close the gap between the last run and this watch before processing events.
    match index.rescan(&vault) {
        Ok(stats) => tracing::debug!(?stats, "watcher caught up the index on start"),
        Err(error) => tracing::error!(
            error = %error,
            "watcher could not catch up the index on start; use rescan to retry"
        ),
    }

    let mut ignore = ignore_matcher(vault.root());
    while let Ok(result) = receiver.recv() {
        let mut notes = BTreeSet::new();
        let mut rescan = false;
        absorb(result, vault.root(), &ignore, &mut notes, &mut rescan);
        while let Ok(result) = receiver.try_recv() {
            absorb(result, vault.root(), &ignore, &mut notes, &mut rescan);
        }
        if notes.is_empty() && !rescan {
            continue;
        }
        let result = if rescan {
            // A `.gitignore` change alters what the rescan must include.
            ignore = ignore_matcher(vault.root());
            index.rescan(&vault)
        } else {
            index.sync_paths(&vault, &notes.into_iter().collect::<Vec<_>>())
        };
        match result {
            Ok(stats) => {
                tracing::debug!(?stats, "watcher updated the index");
                on_change();
            }
            Err(error) => tracing::error!(
                error = %error,
                "watcher could not update the index; use rescan to retry"
            ),
        }
    }
}

/// Root `.gitignore` rules. Nested ignore files are left to `Vault::list_notes`,
/// which re-checks every path before it is indexed.
// shortcut: only the vault-root `.gitignore` filters watcher events, upgrade when
// nested ignores cause repeated rescans.
fn ignore_matcher(root: &Path) -> Gitignore {
    let mut builder = GitignoreBuilder::new(root);
    let path = root.join(".gitignore");
    if path.is_file()
        && let Some(error) = builder.add(&path)
    {
        tracing::warn!(%error, "could not read the vault .gitignore");
    }
    builder.build().unwrap_or_else(|error| {
        tracing::warn!(%error, "could not build the vault ignore matcher");
        Gitignore::empty()
    })
}

fn absorb(
    result: DebounceEventResult,
    root: &Path,
    ignore: &Gitignore,
    notes: &mut BTreeSet<String>,
    rescan: &mut bool,
) {
    match result {
        Ok(events) => collect(root, ignore, &events, notes, rescan),
        Err(errors) => {
            for error in errors {
                tracing::warn!(
                    %error,
                    "file watcher backend error; use rescan if the index looks stale"
                );
            }
        }
    }
}

/// Reduce a debounced batch to unique note paths plus a rescan flag.
fn collect(
    root: &Path,
    ignore: &Gitignore,
    events: &[DebouncedEvent],
    notes: &mut BTreeSet<String>,
    rescan: &mut bool,
) {
    for event in events {
        // Reads change nothing, and the rescan's own directory walk produces them:
        // counting them would rescan forever.
        if event.kind.is_access() {
            continue;
        }
        // Renames arrive as one event with both paths, or as `From`/`To` pairs;
        // either way both sides are collected and resolved against the vault.
        for path in &event.paths {
            match classify(root, ignore, path) {
                Some(Touch::Note(note)) => {
                    notes.insert(note);
                }
                Some(Touch::Other) => *rescan = true,
                None => {}
            }
        }
    }
}

enum Touch {
    Note(String),
    Other,
}

fn classify(root: &Path, ignore: &Gitignore, path: &Path) -> Option<Touch> {
    let relative = path.strip_prefix(root).ok()?;
    // Ignore files are hidden dotfiles, but changing one changes the whole listing.
    if matches!(
        relative.file_name().and_then(OsStr::to_str),
        Some(".gitignore" | ".ignore")
    ) {
        return Some(Touch::Other);
    }
    let mut note = String::new();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return None;
        };
        let part = part.to_str()?;
        if part.starts_with('.') || part == "target" {
            return None;
        }
        if !note.is_empty() {
            note.push('/');
        }
        note.push_str(part);
    }
    if note.is_empty() {
        return None;
    }
    let is_dir = app_core::fs::metadata(path).is_ok_and(|metadata| metadata.is_dir());
    if ignore.matched_path_or_any_parents(path, is_dir).is_ignore() {
        return None;
    }
    if Path::new(&note).extension() == Some(OsStr::new("md")) {
        Some(Touch::Note(note))
    } else {
        Some(Touch::Other)
    }
}

/// Errors from starting or arming the vault watcher.
#[derive(Debug, thiserror::Error)]
pub enum WatchError {
    #[error(transparent)]
    Index(#[from] IndexError),
    #[error("failed to start the file watcher: {0}")]
    Debouncer(#[from] notify::Error),
    #[error("failed to watch {path}: {source}")]
    Watch {
        path: PathBuf,
        #[source]
        source: notify::Error,
    },
    #[error("failed to start the index worker thread: {0}")]
    Spawn(#[from] std::io::Error),
}

#[cfg(test)]
mod tests {
    use app_core::fs;
    use std::time::Instant;

    use notify::event::{CreateKind, DataChange, ModifyKind, RemoveKind, RenameMode};
    use notify::{Event, EventKind};
    use tempfile::tempdir;

    use super::*;

    fn debounced(kind: EventKind, paths: &[PathBuf]) -> DebouncedEvent {
        let mut event = Event::new(kind);
        for path in paths {
            event = event.add_path(path.clone());
        }
        DebouncedEvent::new(event, Instant::now())
    }

    fn touched(root: &Path, events: &[DebouncedEvent]) -> (Vec<String>, bool) {
        let ignore = ignore_matcher(root);
        let mut notes = BTreeSet::new();
        let mut rescan = false;
        collect(root, &ignore, events, &mut notes, &mut rescan);
        (notes.into_iter().collect(), rescan)
    }

    #[test]
    fn watch_coalesces_duplicate_paths_and_maps_renames() {
        let root = Path::new("/vault");
        let data = EventKind::Modify(ModifyKind::Data(DataChange::Any));
        let events = [
            debounced(data, &[root.join("one.md")]),
            debounced(data, &[root.join("one.md")]),
            debounced(
                EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
                &[root.join("old.md"), root.join("new.md")],
            ),
            debounced(
                EventKind::Modify(ModifyKind::Name(RenameMode::From)),
                &[root.join("gone.md")],
            ),
            debounced(
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                &[root.join("fresh.md")],
            ),
        ];

        assert_eq!(
            touched(root, &events),
            (
                vec![
                    "fresh.md".to_owned(),
                    "gone.md".to_owned(),
                    "new.md".to_owned(),
                    "old.md".to_owned(),
                    "one.md".to_owned()
                ],
                false
            )
        );
    }

    #[test]
    fn watch_ignores_reads() {
        use notify::event::{AccessKind, AccessMode};
        let root = Path::new("/vault");
        let events = [
            debounced(
                EventKind::Access(AccessKind::Open(AccessMode::Any)),
                &[root.join("folder")],
            ),
            debounced(
                EventKind::Access(AccessKind::Close(AccessMode::Read)),
                &[root.join("note.md")],
            ),
        ];

        assert_eq!(touched(root, &events), (Vec::new(), false));
    }

    #[test]
    fn watch_ignores_hidden_skipped_and_gitignored_paths() {
        let directory = tempdir().expect("temp dir");
        let root = directory.path();
        fs::write(root.join(".gitignore"), "build/\n*.tmp.md\n").expect("gitignore");

        let create = EventKind::Create(CreateKind::File);
        let events = [
            debounced(create, &[root.join(".obsidian/workspace.json")]),
            debounced(create, &[root.join("target/debug/note.md")]),
            debounced(create, &[root.join("build/note.md")]),
            debounced(create, &[root.join("scratch.tmp.md")]),
            debounced(create, &[Path::new("/elsewhere/note.md").to_path_buf()]),
        ];

        assert_eq!(touched(root, &events), (Vec::new(), false));
    }

    #[test]
    fn watch_rescans_for_directory_and_non_note_events() {
        let root = Path::new("/vault");
        let events = [
            debounced(
                EventKind::Create(CreateKind::Folder),
                &[root.join("folder")],
            ),
            debounced(EventKind::Remove(RemoveKind::Folder), &[root.join("gone")]),
            debounced(
                EventKind::Modify(ModifyKind::Data(DataChange::Any)),
                &[root.join("notes.txt")],
            ),
            debounced(
                EventKind::Modify(ModifyKind::Data(DataChange::Any)),
                &[root.join(".gitignore"), root.join("folder/.gitignore")],
            ),
        ];

        assert_eq!(touched(root, &events), (Vec::new(), true));
    }

    #[test]
    fn watch_start_failure_leaves_rescan_working() {
        let directory = tempdir().expect("temp dir");
        let root = directory.path().join("vault");
        fs::create_dir_all(&root).expect("vault dir");
        fs::write(root.join("note.md"), "# Note\n").expect("note");
        let vault = Vault::open(&root).expect("vault");
        let index_path = directory.path().join("missing").join("index.sqlite3");

        assert!(VaultWatcher::start(&vault, &index_path).is_err());

        fs::create_dir_all(index_path.parent().expect("index parent")).expect("index dir");
        let stats = crate::rescan(&vault, &index_path).expect("rescan");
        assert_eq!(stats.indexed, 1);
        let index = Index::open(&index_path).expect("index");
        assert!(index.note("note.md").expect("note").is_some());
    }

    fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if condition() {
                return true;
            }
            thread::sleep(Duration::from_millis(50));
        }
        false
    }

    #[test]
    #[ignore = "manual: needs real filesystem events; run with --ignored"]
    fn watch_indexes_create_modify_and_delete() {
        let directory = tempdir().expect("temp dir");
        let root = directory.path().join("vault");
        fs::create_dir_all(&root).expect("vault dir");
        fs::write(root.join("note.md"), "# Note\n\nfirst\n").expect("note");
        let vault = Vault::open(&root).expect("vault");
        let index_path = directory.path().join("index.sqlite3");
        let mut index = Index::open(&index_path).expect("index");
        index.rebuild(&vault).expect("rebuild");
        drop(index);

        let watcher =
            VaultWatcher::start_with(&vault, &index_path, Duration::from_millis(150), || {})
                .expect("watcher");

        fs::write(root.join("note.md"), "# Note\n\nsecond\n").expect("edit");
        assert!(
            wait_until(|| {
                Index::open(&index_path)
                    .expect("index")
                    .search("second", 5)
                    .expect("search")
                    .iter()
                    .any(|hit| hit.path == "note.md")
            }),
            "modified note was not indexed"
        );

        fs::write(root.join("added.md"), "# Added\n\nfresh\n").expect("add");
        assert!(
            wait_until(|| {
                Index::open(&index_path)
                    .expect("index")
                    .note("added.md")
                    .expect("note")
                    .is_some()
            }),
            "added note was not indexed"
        );

        fs::remove_file(root.join("added.md")).expect("delete");
        assert!(
            wait_until(|| {
                Index::open(&index_path)
                    .expect("index")
                    .note("added.md")
                    .expect("note")
                    .is_none()
            }),
            "deleted note stayed in the index"
        );

        drop(watcher);
    }
}
