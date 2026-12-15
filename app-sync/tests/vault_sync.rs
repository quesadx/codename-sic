// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]
#![allow(clippy::unwrap_used)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use app_core::index::Index;
use app_core::vault::Vault;
use app_sync::remote::{
    RemoteEntry, RemoteError, RemoteFile, RemoteMeta, RemoteStore, WriteCondition,
};
use app_sync::{SyncOptions, SyncReport, sync_vault};
use tempfile::TempDir;

type ReadHook = Box<dyn Fn(&str)>;

#[derive(Default)]
struct FakeRemote {
    files: RefCell<BTreeMap<String, (String, Vec<u8>)>>,
    next_etag: Cell<usize>,
    reject_updates: Cell<bool>,
    /// Simulates another process editing the vault during a remote read.
    before_read: RefCell<Option<ReadHook>>,
}

impl FakeRemote {
    fn insert(&self, path: &str, bytes: impl AsRef<[u8]>) -> String {
        let etag = self.new_etag();
        self.files
            .borrow_mut()
            .insert(path.to_owned(), (etag.clone(), bytes.as_ref().to_vec()));
        etag
    }

    fn remove(&self, path: &str) {
        self.files.borrow_mut().remove(path);
    }

    fn bytes(&self, path: &str) -> Vec<u8> {
        self.files.borrow()[path].1.clone()
    }

    fn etag(&self, path: &str) -> String {
        self.files.borrow()[path].0.clone()
    }

    fn new_etag(&self) -> String {
        let next = self.next_etag.get() + 1;
        self.next_etag.set(next);
        format!("\"{next}\"")
    }
}

impl RemoteStore for FakeRemote {
    fn list(&self) -> Result<Vec<RemoteEntry>, RemoteError> {
        Ok(self
            .files
            .borrow()
            .iter()
            .map(|(path, (etag, bytes))| RemoteEntry {
                path: path.clone(),
                size: bytes.len() as u64,
                etag: Some(etag.clone()),
            })
            .collect())
    }

    fn stat(&self, path: &str) -> Result<Option<RemoteMeta>, RemoteError> {
        Ok(self
            .files
            .borrow()
            .get(path)
            .map(|(etag, bytes)| RemoteMeta {
                path: path.to_owned(),
                size: bytes.len() as u64,
                etag: etag.clone(),
            }))
    }

    fn read(&self, path: &str) -> Result<RemoteFile, RemoteError> {
        if let Some(hook) = self.before_read.borrow().as_ref() {
            hook(path);
        }
        match self.files.borrow().get(path) {
            Some((etag, bytes)) => Ok(RemoteFile {
                bytes: bytes.clone(),
                etag: etag.clone(),
            }),
            None => Err(RemoteError::NotFound(path.to_owned())),
        }
    }

    fn write(
        &self,
        path: &str,
        bytes: &[u8],
        condition: WriteCondition<'_>,
    ) -> Result<RemoteMeta, RemoteError> {
        let mut files = self.files.borrow_mut();
        match condition {
            WriteCondition::CreateOnly if files.contains_key(path) => {
                return Err(RemoteError::ConditionFailed(path.to_owned()));
            }
            WriteCondition::IfMatch(etag) => match files.get(path) {
                None => return Err(RemoteError::NotFound(path.to_owned())),
                Some((current, _)) if current != etag => {
                    return Err(RemoteError::ConditionFailed(path.to_owned()));
                }
                Some(_) => {}
            },
            WriteCondition::CreateOnly => {}
        }
        if self.reject_updates.get() && matches!(condition, WriteCondition::IfMatch(_)) {
            return Err(RemoteError::ConditionFailed(path.to_owned()));
        }
        let etag = self.new_etag();
        files.insert(path.to_owned(), (etag.clone(), bytes.to_vec()));
        Ok(RemoteMeta {
            path: path.to_owned(),
            size: bytes.len() as u64,
            etag,
        })
    }

    fn delete(&self, path: &str, if_match: &str) -> Result<(), RemoteError> {
        let mut files = self.files.borrow_mut();
        match files.get(path) {
            None => Err(RemoteError::NotFound(path.to_owned())),
            Some((etag, _)) if etag != if_match => {
                Err(RemoteError::ConditionFailed(path.to_owned()))
            }
            Some(_) => {
                files.remove(path);
                Ok(())
            }
        }
    }
}

fn fixture() -> (TempDir, Vault, Index) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("vault");
    fs::create_dir_all(&root).unwrap();
    let vault = Vault::open(&root).unwrap();
    let index = Index::open_in_memory().unwrap();
    (directory, vault, index)
}

fn write_local(vault: &Vault, path: &str, text: &str) {
    if let Some(parent) = Path::new(path).parent() {
        fs::create_dir_all(vault.root().join(parent)).unwrap();
    }
    fs::write(vault.root().join(path), text).unwrap();
}

fn local_text(vault: &Vault, path: &str) -> String {
    fs::read_to_string(vault.root().join(path)).unwrap()
}

fn local_bytes(vault: &Vault, path: &str) -> Vec<u8> {
    fs::read(vault.root().join(path)).unwrap()
}

fn run(vault: &Vault, remote: &FakeRemote, index: &mut Index) -> SyncReport {
    sync_vault(vault, remote, index, &SyncOptions::default()).unwrap()
}

fn conflict_copies(vault: &Vault) -> Vec<(String, Vec<u8>)> {
    let mut copies = Vec::new();
    for entry in fs::read_dir(vault.root()).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.contains("(conflict copy ") {
            copies.push((name, fs::read(entry.path()).unwrap()));
        }
    }
    copies
}

#[test]
fn first_sync_uploads_and_downloads_then_noops() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "local.md", "# Local\n");
    let remote = FakeRemote::default();
    remote.insert("remote.md", "# Remote\n");

    let report = run(&vault, &remote, &mut index);
    assert_eq!((report.pulled, report.pushed), (1, 1), "{report:?}");
    assert_eq!(local_text(&vault, "remote.md"), "# Remote\n");
    assert_eq!(remote.bytes("local.md"), b"# Local\n".to_vec());
    assert_eq!(index.sync_states().unwrap().len(), 2);

    let report = run(&vault, &remote, &mut index);
    assert_eq!(
        (
            report.pulled,
            report.pushed,
            report.merged,
            report.conflicts
        ),
        (0, 0, 0, 0),
        "{report:?}"
    );
    assert!(report.warnings.is_empty(), "{report:?}");
}

#[test]
fn one_sided_edits_converge() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    write_local(&vault, "a.md", "local edit\n");
    let report = run(&vault, &remote, &mut index);
    assert_eq!(report.pushed, 1, "{report:?}");
    assert_eq!(remote.bytes("a.md"), b"local edit\n".to_vec());

    let etag = remote.etag("a.md");
    remote.insert("a.md", "remote edit\n");
    assert_ne!(remote.etag("a.md"), etag);
    let report = run(&vault, &remote, &mut index);
    assert_eq!(report.pulled, 1, "{report:?}");
    assert_eq!(local_text(&vault, "a.md"), "remote edit\n");
}

#[test]
fn an_external_edit_during_a_pull_is_not_overwritten() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    remote.insert("a.md", "remote\n");
    let root = vault.root().to_path_buf();
    *remote.before_read.borrow_mut() = Some(Box::new(move |path| {
        fs::write(root.join(path), "external\n").unwrap();
    }));

    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.pulled, 0, "{report:?}");
    assert_eq!(local_text(&vault, "a.md"), "external\n");
    assert_eq!(remote.bytes("a.md"), b"remote\n".to_vec());
    assert!(
        report
            .warnings
            .iter()
            .any(|line| line.contains("changed during the pull")),
        "{report:?}"
    );
    assert_eq!(index.sync_state("a.md").unwrap().unwrap().base, b"base\n");
}

#[test]
fn an_external_edit_during_a_merge_is_not_overwritten() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "one\ntwo\nthree\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    write_local(&vault, "a.md", "ONE\ntwo\nthree\n");
    remote.insert("a.md", "one\ntwo\nTHREE\n");
    let root = vault.root().to_path_buf();
    *remote.before_read.borrow_mut() = Some(Box::new(move |path| {
        fs::write(root.join(path), "external\n").unwrap();
    }));

    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.merged, 0, "{report:?}");
    assert_eq!(local_text(&vault, "a.md"), "external\n");
    assert_eq!(remote.bytes("a.md"), b"one\ntwo\nTHREE\n".to_vec());
    assert!(
        report
            .warnings
            .iter()
            .any(|line| line.contains("changed during the merge")),
        "{report:?}"
    );
}

#[test]
fn clean_three_way_merge_keeps_both_edits() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "note.md", "one\ntwo\nthree\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    write_local(&vault, "note.md", "ONE\ntwo\nthree\n");
    remote.insert("note.md", "one\ntwo\nTHREE\n");
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.merged, 1, "{report:?}");
    assert_eq!(report.conflicts, 0, "{report:?}");
    assert_eq!(local_text(&vault, "note.md"), "ONE\ntwo\nTHREE\n");
    assert_eq!(remote.bytes("note.md"), b"ONE\ntwo\nTHREE\n".to_vec());
    let state = index.sync_state("note.md").unwrap().unwrap();
    assert_eq!(state.base, b"ONE\ntwo\nTHREE\n".to_vec());
    assert_eq!(state.remote_etag, remote.etag("note.md"));
}

#[test]
fn overlapping_edits_write_a_conflict_copy_and_keep_the_local_note() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "note.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    write_local(&vault, "note.md", "local\n");
    remote.insert("note.md", "remote\n");
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.conflicts, 1, "{report:?}");
    assert_eq!(local_text(&vault, "note.md"), "local\n");
    assert_eq!(remote.bytes("note.md"), b"local\n".to_vec());
    let copies = conflict_copies(&vault);
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert!(
        copies[0].0.starts_with("note (conflict copy "),
        "{copies:?}"
    );
    assert_eq!(copies[0].1, b"remote\n".to_vec());
}

#[test]
fn a_stale_etag_aborts_the_push_and_changes_nothing() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);
    let state_before = index.sync_state("a.md").unwrap().unwrap();

    write_local(&vault, "a.md", "local edit\n");
    remote.reject_updates.set(true);
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.conflicts, 1, "{report:?}");
    assert!(
        report
            .warnings
            .iter()
            .any(|line| line.contains("ETag changed"))
    );
    assert_eq!(local_text(&vault, "a.md"), "local edit\n");
    assert_eq!(remote.bytes("a.md"), b"base\n".to_vec());
    assert_eq!(index.sync_state("a.md").unwrap().unwrap(), state_before);
}

#[test]
fn both_added_records_identical_pairs_and_copies_differing_ones() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "same.md", "same\n");
    write_local(&vault, "conflict.md", "local\n");
    let remote = FakeRemote::default();
    remote.insert("same.md", "same\n");
    remote.insert("conflict.md", "remote\n");

    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.merged, 0, "{report:?}");
    assert_eq!(report.conflicts, 1, "{report:?}");
    assert!(index.sync_state("same.md").unwrap().is_some());
    assert_eq!(remote.bytes("same.md"), b"same\n".to_vec());
    assert_eq!(local_text(&vault, "conflict.md"), "local\n");
    assert_eq!(remote.bytes("conflict.md"), b"local\n".to_vec());
    let copies = conflict_copies(&vault);
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].1, b"remote\n".to_vec());
}

#[test]
fn local_delete_removes_the_remote_file_only_when_unchanged() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    fs::remove_file(vault.root().join("a.md")).unwrap();
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.deleted_remote, 1, "{report:?}");
    assert!(remote.stat("a.md").unwrap().is_none());
    assert!(index.sync_state("a.md").unwrap().is_none());
}

#[test]
fn a_hidden_local_note_keeps_its_remote_copy() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    // The vault's own ignore file hides the note from the listing, but the file is
    // still there and must not be treated as a local deletion.
    fs::write(vault.root().join(".gitignore"), "a.md\n").unwrap();
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.deleted_remote, 0, "{report:?}");
    assert_eq!(report.kept_local, 1, "{report:?}");
    assert!(remote.stat("a.md").unwrap().is_some());
    assert!(
        report
            .warnings
            .iter()
            .any(|line| line.contains("hidden from the vault listing"))
    );
    assert_eq!(local_text(&vault, "a.md"), "base\n");
}

#[test]
fn remote_delete_keeps_the_local_note() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    remote.remove("a.md");
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.kept_local, 1, "{report:?}");
    assert_eq!(local_text(&vault, "a.md"), "base\n");
    assert!(
        report
            .warnings
            .iter()
            .any(|line| line.contains("remote file was deleted"))
    );

    // The local note is authoritative, so the next sync uploads it again.
    let report = run(&vault, &remote, &mut index);
    assert_eq!(report.pushed, 1, "{report:?}");
    assert_eq!(remote.bytes("a.md"), b"base\n".to_vec());
}

#[test]
fn both_missing_drops_the_state() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    fs::remove_file(vault.root().join("a.md")).unwrap();
    remote.remove("a.md");
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.deleted_remote, 0, "{report:?}");
    assert!(index.sync_state("a.md").unwrap().is_none());
}

#[test]
fn non_utf8_pairs_become_conflict_copies() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    fs::write(vault.root().join("a.md"), [0xff, 0xfe]).unwrap();
    remote.insert("a.md", [0xfe, 0xff]);
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.conflicts, 1, "{report:?}");
    assert_eq!(local_bytes(&vault, "a.md"), vec![0xff, 0xfe]);
    assert_eq!(remote.bytes("a.md"), vec![0xff, 0xfe]);
    let copies = conflict_copies(&vault);
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].1, vec![0xfe, 0xff]);
}

#[test]
fn files_over_the_merge_limit_become_conflict_copies() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    write_local(&vault, "a.md", "local\n");
    remote.insert("a.md", "remote\n");
    let options = SyncOptions { merge_limit: 5 };
    let report = sync_vault(&vault, &remote, &mut index, &options).unwrap();

    assert_eq!(report.conflicts, 1, "{report:?}");
    assert_eq!(local_text(&vault, "a.md"), "local\n");
    assert_eq!(remote.bytes("a.md"), b"local\n".to_vec());
    let copies = conflict_copies(&vault);
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].1, b"remote\n".to_vec());
}

#[test]
fn sync_state_survives_an_index_rescan_and_rebuild() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);
    let state = index.sync_state("a.md").unwrap().unwrap();

    index.rescan(&vault).unwrap();
    index.rebuild(&vault).unwrap();
    assert_eq!(index.sync_state("a.md").unwrap().unwrap(), state);

    let report = run(&vault, &remote, &mut index);
    assert_eq!(
        (
            report.pulled,
            report.pushed,
            report.merged,
            report.conflicts
        ),
        (0, 0, 0, 0),
        "{report:?}"
    );
}

#[test]
fn a_missing_state_row_reconciles_conservatively() {
    let (_directory, vault, mut index) = fixture();
    write_local(&vault, "a.md", "base\n");
    let remote = FakeRemote::default();
    run(&vault, &remote, &mut index);

    index.remove_sync_state("a.md").unwrap();
    remote.insert("a.md", "remote\n");
    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.conflicts, 1, "{report:?}");
    assert_eq!(local_text(&vault, "a.md"), "base\n");
    assert_eq!(remote.bytes("a.md"), b"base\n".to_vec());
    let copies = conflict_copies(&vault);
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].1, b"remote\n".to_vec());
    assert!(index.sync_state("a.md").unwrap().is_some());
}

#[cfg(unix)]
#[test]
fn a_pull_does_not_follow_a_symlinked_directory() {
    use std::os::unix::fs::symlink;

    let (directory, vault, mut index) = fixture();
    let outside = directory.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    symlink(&outside, vault.root().join("linked")).unwrap();
    let remote = FakeRemote::default();
    remote.insert("linked/nested.md", "# Nested\n");

    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.pulled, 0, "{report:?}");
    assert!(report.warnings.iter().any(|line| line.contains("symlink")));
    assert!(!outside.join("nested.md").exists());
}

#[test]
fn remote_non_markdown_files_are_skipped_and_nested_notes_pull() {
    let (_directory, vault, mut index) = fixture();
    let remote = FakeRemote::default();
    remote.insert("image.png", b"\x89PNG".as_slice());
    remote.insert("notes.txt", "plain text");
    remote.insert("folder/nested.md", "# Nested\n");

    let report = run(&vault, &remote, &mut index);

    assert_eq!(report.skipped, 2, "{report:?}");
    assert_eq!(report.pulled, 1, "{report:?}");
    assert_eq!(local_text(&vault, "folder/nested.md"), "# Nested\n");
    assert_eq!(remote.bytes("image.png"), b"\x89PNG".to_vec());
    assert_eq!(remote.bytes("notes.txt"), b"plain text".to_vec());
}
