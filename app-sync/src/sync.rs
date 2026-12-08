//! Three-way synchronization between a Markdown vault and a [`RemoteStore`].
//!
//! Files stay the source of truth. The SQLite sync state only records the last agreed
//! bytes, hash and ETag, so a missing state row forces a conservative reconcile and
//! never a deletion. Every remote write is conditional; when a merge cannot be
//! represented safely both versions are kept.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Component, Path};
use std::str;

use app_core::index::{Index, IndexError, SyncStateRecord};
use app_core::vault::{Vault, VaultError};
use blake3::Hash;
use jiff::Timestamp;

use crate::remote::{RemoteError, RemoteFile, RemoteStore, WriteCondition, validate_path};

/// Default ceiling for files taking part in a three-way merge.
pub const MERGE_LIMIT: u64 = 1024 * 1024;

/// Options for one vault sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncOptions {
    /// Files larger than this become conflict copies instead of merges.
    pub merge_limit: u64,
}

impl Default for SyncOptions {
    fn default() -> Self {
        Self {
            merge_limit: MERGE_LIMIT,
        }
    }
}

/// What one sync changed. Warnings do not stop the remaining paths.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncReport {
    pub pulled: usize,
    pub pushed: usize,
    pub merged: usize,
    pub conflicts: usize,
    pub deleted_remote: usize,
    pub kept_local: usize,
    pub skipped: usize,
    /// Each entry is `path: reason`.
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("cannot list the vault: {0}")]
    Vault(#[from] VaultError),
    #[error("cannot use the sync state: {0}")]
    Index(#[from] IndexError),
    #[error("cannot list the remote store: {0}")]
    Remote(#[from] RemoteError),
}

struct LocalNote {
    bytes: Vec<u8>,
    hash: Hash,
}

struct RemoteNote {
    etag: String,
}

/// Sync every Markdown note in `vault` with `store`.
///
/// The call blocks on remote I/O; run it off the UI thread. Per-path failures become
/// report warnings so one unreadable note cannot stop the rest.
pub fn sync_vault(
    vault: &Vault,
    store: &dyn RemoteStore,
    index: &mut Index,
    options: &SyncOptions,
) -> Result<SyncReport, SyncError> {
    let mut local = BTreeMap::new();
    let mut broken = BTreeMap::new();
    for path in vault.list_notes()? {
        match fs::read(vault.root().join(&path)) {
            Ok(bytes) => {
                local.insert(
                    path,
                    LocalNote {
                        hash: blake3::hash(&bytes),
                        bytes,
                    },
                );
            }
            Err(error) => {
                // An unreadable note is not a deleted note: never delete its remote copy.
                broken.insert(path, format!("cannot read local note: {error}"));
            }
        }
    }

    let mut remote = BTreeMap::new();
    let mut report = SyncReport::default();
    for entry in store.list()? {
        if !entry.path.ends_with(".md") {
            report.skipped += 1;
            continue;
        }
        if let Err(error) = validate_path(&entry.path) {
            report
                .warnings
                .push(format!("{}: {error}", entry.path.escape_debug()));
            continue;
        }
        let etag = match entry.etag {
            Some(etag) => etag,
            None => match store.stat(&entry.path) {
                Ok(Some(meta)) => meta.etag,
                Ok(None) => {
                    report.warnings.push(format!(
                        "{}: remote file vanished during listing",
                        entry.path
                    ));
                    continue;
                }
                Err(error) => {
                    report.warnings.push(format!("{}: {error}", entry.path));
                    continue;
                }
            },
        };
        remote.insert(entry.path, RemoteNote { etag });
    }

    let states: BTreeMap<String, SyncStateRecord> = index
        .sync_states()?
        .into_iter()
        .map(|state| (state.path.clone(), state))
        .collect();
    let mut syncer = Syncer {
        vault,
        store,
        index,
        options,
        report,
    };

    let mut paths = BTreeSet::new();
    paths.extend(states.keys().cloned());
    paths.extend(local.keys().cloned());
    paths.extend(remote.keys().cloned());
    paths.extend(broken.keys().cloned());
    for path in paths {
        if let Some(reason) = broken.get(&path) {
            syncer.warn(&path, reason);
            continue;
        }
        syncer.sync_path(
            &path,
            local.get(&path),
            remote.get(&path),
            states.get(&path),
        )?;
    }

    Ok(syncer.report)
}

struct Syncer<'a> {
    vault: &'a Vault,
    store: &'a dyn RemoteStore,
    index: &'a mut Index,
    options: &'a SyncOptions,
    report: SyncReport,
}

impl Syncer<'_> {
    fn sync_path(
        &mut self,
        path: &str,
        local: Option<&LocalNote>,
        remote: Option<&RemoteNote>,
        state: Option<&SyncStateRecord>,
    ) -> Result<(), SyncError> {
        match (local, remote, state) {
            (None, None, Some(_)) => self.index.remove_sync_state(path)?,
            (None, None, None) => {}
            (None, Some(remote), Some(state)) => self.local_deleted(path, remote, state)?,
            (None, Some(_), None) => self.pull_new(path)?,
            (Some(_), None, Some(_)) => self.remote_deleted(path)?,
            (Some(local), None, None) => self.create_remote(path, local)?,
            (Some(local), Some(remote), Some(state)) => {
                self.reconcile(path, local, remote, state)?
            }
            (Some(local), Some(_), None) => self.both_added(path, local)?,
        }
        Ok(())
    }

    fn local_deleted(
        &mut self,
        path: &str,
        remote: &RemoteNote,
        state: &SyncStateRecord,
    ) -> Result<(), SyncError> {
        // `list_notes` intentionally skips ignored and non-UTF-8 paths. A file that is
        // still on disk is not a local deletion, so never delete its remote copy.
        if fs::symlink_metadata(self.vault.root().join(path)).is_ok() {
            self.report.kept_local += 1;
            self.warn(
                path,
                "local note exists but is hidden from the vault listing; remote file kept",
            );
            return Ok(());
        }
        if remote.etag == state.remote_etag {
            match self.store.delete(path, &remote.etag) {
                Ok(()) => {
                    self.index.remove_sync_state(path)?;
                    self.report.deleted_remote += 1;
                }
                Err(RemoteError::ConditionFailed(_)) => self.warn(
                    path,
                    "remote ETag changed before the delete; remote file kept",
                ),
                Err(RemoteError::NotFound(_)) => self.index.remove_sync_state(path)?,
                Err(error) => self.warn(path, format!("cannot delete the remote file: {error}")),
            }
        } else {
            self.warn(
                path,
                "local note was deleted but the remote changed; pulling remote",
            );
            self.pull_new(path)?;
        }
        Ok(())
    }

    fn remote_deleted(&mut self, path: &str) -> Result<(), SyncError> {
        self.report.kept_local += 1;
        self.warn(path, "remote file was deleted; local note kept");
        self.index.remove_sync_state(path)?;
        Ok(())
    }

    fn create_remote(&mut self, path: &str, local: &LocalNote) -> Result<(), SyncError> {
        match self
            .store
            .write(path, &local.bytes, WriteCondition::CreateOnly)
        {
            Ok(meta) => {
                self.put_state(path, &local.bytes, &meta.etag)?;
                self.report.pushed += 1;
            }
            Err(RemoteError::ConditionFailed(_)) => match self.store.read(path) {
                Ok(file) => self.both_added_file(path, local, &file)?,
                Err(error) => self.warn(
                    path,
                    format!("remote file appeared but cannot be read: {error}"),
                ),
            },
            Err(error) => self.warn(path, format!("cannot create the remote file: {error}")),
        }
        Ok(())
    }

    fn pull_new(&mut self, path: &str) -> Result<(), SyncError> {
        match self.store.read(path) {
            Ok(file) => self.pull_new_file(path, &file)?,
            Err(error) => self.warn(path, format!("cannot read the remote file: {error}")),
        }
        Ok(())
    }

    fn pull_new_file(&mut self, path: &str, file: &RemoteFile) -> Result<(), SyncError> {
        let Ok(text) = str::from_utf8(&file.bytes) else {
            self.warn(path, "remote note is not valid UTF-8; left unpulled");
            return Ok(());
        };
        if let Err(error) = ensure_parent(self.vault, path) {
            self.warn(path, error);
            return Ok(());
        }
        match self.vault.create_note(path, text) {
            Ok(_) => {
                self.put_state(path, &file.bytes, &file.etag)?;
                self.report.pulled += 1;
            }
            Err(VaultError::AlreadyExists(_)) => match fs::read(self.vault.root().join(path)) {
                Ok(bytes) => {
                    let local = LocalNote {
                        hash: blake3::hash(&bytes),
                        bytes,
                    };
                    self.both_added_file(path, &local, file)?;
                }
                Err(error) => self.warn(
                    path,
                    format!("local note appeared but cannot be read: {error}"),
                ),
            },
            Err(error) => self.warn(path, format!("cannot create the local note: {error}")),
        }
        Ok(())
    }

    fn both_added(&mut self, path: &str, local: &LocalNote) -> Result<(), SyncError> {
        match self.store.read(path) {
            Ok(file) => self.both_added_file(path, local, &file)?,
            Err(error) => self.warn(path, format!("cannot read the remote file: {error}")),
        }
        Ok(())
    }

    fn both_added_file(
        &mut self,
        path: &str,
        local: &LocalNote,
        file: &RemoteFile,
    ) -> Result<(), SyncError> {
        if local.bytes == file.bytes {
            self.put_state(path, &local.bytes, &file.etag)?;
            return Ok(());
        }
        self.merge_or_conflict(path, local, &file.bytes, &file.etag, None)
    }

    fn reconcile(
        &mut self,
        path: &str,
        local: &LocalNote,
        remote: &RemoteNote,
        state: &SyncStateRecord,
    ) -> Result<(), SyncError> {
        let local_changed = local.hash.to_hex().to_string() != state.local_hash;
        let remote_changed = remote.etag != state.remote_etag;
        match (local_changed, remote_changed) {
            (false, false) => {}
            (true, false) => self.push_existing(path, local, remote)?,
            (false, true) => self.pull_existing(path, &state.local_hash)?,
            (true, true) => match self.store.read(path) {
                Ok(file) => {
                    self.merge_or_conflict(path, local, &file.bytes, &file.etag, Some(&state.base))?
                }
                Err(RemoteError::NotFound(_)) => {
                    self.report.kept_local += 1;
                    self.warn(path, "remote file disappeared during sync; local note kept");
                    self.index.remove_sync_state(path)?;
                }
                Err(error) => self.warn(path, format!("cannot read the remote file: {error}")),
            },
        }
        Ok(())
    }

    fn push_existing(
        &mut self,
        path: &str,
        local: &LocalNote,
        remote: &RemoteNote,
    ) -> Result<(), SyncError> {
        match self
            .store
            .write(path, &local.bytes, WriteCondition::IfMatch(&remote.etag))
        {
            Ok(meta) => {
                self.put_state(path, &local.bytes, &meta.etag)?;
                self.report.pushed += 1;
            }
            Err(RemoteError::ConditionFailed(_)) => {
                self.report.conflicts += 1;
                self.warn(
                    path,
                    "remote ETag changed before the push; both sides left unchanged",
                );
            }
            Err(RemoteError::NotFound(_)) => {
                self.report.kept_local += 1;
                self.warn(
                    path,
                    "remote file disappeared during the push; local note kept",
                );
                self.index.remove_sync_state(path)?;
            }
            Err(error) => self.warn(path, format!("cannot push the local note: {error}")),
        }
        Ok(())
    }

    fn pull_existing(&mut self, path: &str, expected: &str) -> Result<(), SyncError> {
        match self.store.read(path) {
            Ok(file) => {
                let Ok(text) = str::from_utf8(&file.bytes) else {
                    self.warn(path, "remote note is not valid UTF-8; left untouched");
                    return Ok(());
                };
                if !self.local_unchanged(path, expected) {
                    self.warn(
                        path,
                        "local note changed during the pull; remote note left unpulled",
                    );
                    return Ok(());
                }
                match self.vault.write_note(path, text) {
                    Ok(_) => {
                        self.put_state(path, &file.bytes, &file.etag)?;
                        self.report.pulled += 1;
                    }
                    Err(error) => self.warn(path, format!("cannot write the local note: {error}")),
                }
            }
            Err(RemoteError::NotFound(_)) => {
                self.report.kept_local += 1;
                self.warn(path, "remote file disappeared during sync; local note kept");
                self.index.remove_sync_state(path)?;
            }
            Err(error) => self.warn(path, format!("cannot read the remote file: {error}")),
        }
        Ok(())
    }

    /// Re-read a note just before a local write; an edit made after the scan wins.
    fn local_unchanged(&self, path: &str, expected: &str) -> bool {
        fs::read(self.vault.root().join(path))
            .is_ok_and(|bytes| blake3::hash(&bytes).to_hex().as_str() == expected)
    }

    fn merge_or_conflict(
        &mut self,
        path: &str,
        local: &LocalNote,
        remote_bytes: &[u8],
        remote_etag: &str,
        base: Option<&[u8]>,
    ) -> Result<(), SyncError> {
        if local.bytes == remote_bytes {
            self.put_state(path, &local.bytes, remote_etag)?;
            return Ok(());
        }
        let Some((base_text, local_text, remote_text)) =
            mergeable_texts(&local.bytes, remote_bytes, base, self.options.merge_limit)
        else {
            return self.conflict_copy(path, local, remote_bytes, remote_etag);
        };
        match diffy::merge(base_text, local_text, remote_text) {
            Ok(merged) => self.push_merged(path, local, &merged, remote_etag),
            Err(_) => self.conflict_copy(path, local, remote_bytes, remote_etag),
        }
    }

    fn push_merged(
        &mut self,
        path: &str,
        local: &LocalNote,
        merged: &str,
        remote_etag: &str,
    ) -> Result<(), SyncError> {
        if !self.local_unchanged(path, local.hash.to_hex().as_str()) {
            self.warn(
                path,
                "local note changed during the merge; both sides left unchanged",
            );
            return Ok(());
        }
        if let Err(error) = self.vault.write_note(path, merged) {
            self.warn(path, format!("cannot write the merged note: {error}"));
            return Ok(());
        }
        self.report.merged += 1;
        match self
            .store
            .write(path, merged.as_bytes(), WriteCondition::IfMatch(remote_etag))
        {
            Ok(meta) => self.put_state(path, merged.as_bytes(), &meta.etag)?,
            Err(RemoteError::ConditionFailed(_)) => self.warn(
                path,
                "remote ETag changed before the merged note was pushed; merged local kept for the next sync",
            ),
            Err(error) => self.warn(
                path,
                format!(
                    "cannot push the merged note: {error}; merged local kept for the next sync"
                ),
            ),
        }
        Ok(())
    }

    fn conflict_copy(
        &mut self,
        path: &str,
        local: &LocalNote,
        remote_bytes: &[u8],
        remote_etag: &str,
    ) -> Result<(), SyncError> {
        let copy = match write_conflict_copy(self.vault, path, remote_bytes) {
            Ok(copy) => copy,
            Err(error) => {
                self.warn(
                    path,
                    format!("cannot write a conflict copy: {error}; both sides left unchanged"),
                );
                return Ok(());
            }
        };
        self.report.conflicts += 1;
        match self
            .store
            .write(path, &local.bytes, WriteCondition::IfMatch(remote_etag))
        {
            Ok(meta) => {
                self.put_state(path, &local.bytes, &meta.etag)?;
                self.warn(path, format!("overlapping edits; remote bytes kept at {copy}"));
            }
            Err(RemoteError::ConditionFailed(_)) => self.warn(
                path,
                format!(
                    "overlapping edits; remote bytes kept at {copy}; remote changed again, retry next sync"
                ),
            ),
            Err(error) => self.warn(
                path,
                format!("overlapping edits; remote bytes kept at {copy}; cannot push local note: {error}"),
            ),
        }
        Ok(())
    }

    fn put_state(&mut self, path: &str, bytes: &[u8], remote_etag: &str) -> Result<(), SyncError> {
        self.index.put_sync_state(&SyncStateRecord {
            path: path.to_owned(),
            local_hash: blake3::hash(bytes).to_hex().to_string(),
            remote_etag: remote_etag.to_owned(),
            base: bytes.to_vec(),
            synced_at: Timestamp::now().to_string(),
        })?;
        Ok(())
    }

    fn warn(&mut self, path: &str, reason: impl std::fmt::Display) {
        self.report.warnings.push(format!("{path}: {reason}"));
    }
}

/// A merge needs both files, the base and their sizes to fit the limit.
fn mergeable_texts<'a>(
    local: &'a [u8],
    remote: &'a [u8],
    base: Option<&'a [u8]>,
    limit: u64,
) -> Option<(&'a str, &'a str, &'a str)> {
    if local.len() as u64 > limit
        || remote.len() as u64 > limit
        || base.is_some_and(|base| base.len() as u64 > limit)
    {
        return None;
    }
    let local = str::from_utf8(local).ok()?;
    let remote = str::from_utf8(remote).ok()?;
    let base = match base {
        Some(base) => str::from_utf8(base).ok()?,
        None => "",
    };
    Some((base, local, remote))
}

fn ensure_parent(vault: &Vault, path: &str) -> Result<(), String> {
    let Some(parent) = Path::new(path).parent() else {
        return Ok(());
    };
    let mut current = vault.root().to_path_buf();
    for component in parent.components() {
        let Component::Normal(part) = component else {
            return Err("note directory must stay relative".to_owned());
        };
        current.push(part);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(format!(
                    "note directory {} is a symlink; refusing to write outside the vault",
                    current.display()
                ));
            }
            Ok(metadata) if !metadata.is_dir() => {
                return Err(format!(
                    "note directory {} is not a directory",
                    current.display()
                ));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(|error| {
                    format!(
                        "cannot create note directory {}: {error}",
                        current.display()
                    )
                })?;
            }
            Err(error) => {
                return Err(format!(
                    "cannot inspect note directory {}: {error}",
                    current.display()
                ));
            }
        }
    }
    Ok(())
}

/// Write the remote bytes next to the local note without replacing anything.
fn write_conflict_copy(vault: &Vault, path: &str, bytes: &[u8]) -> Result<String, String> {
    let stamp = jiff::ZonedDateTime::now()
        .strftime("%Y%m%d-%H%M%S")
        .to_string();
    let (directory, file) = match path.rsplit_once('/') {
        Some((directory, file)) => (Some(directory), file),
        None => (None, path),
    };
    let stem = file.strip_suffix(".md").unwrap_or(file);
    for attempt in 1..=100 {
        let suffix = if attempt == 1 {
            String::new()
        } else {
            format!("-{attempt}")
        };
        let name = format!("{stem} (conflict copy {stamp}{suffix}).md");
        let candidate = match directory {
            Some(directory) => format!("{directory}/{name}"),
            None => name,
        };
        match vault.create_note_bytes(&candidate, bytes) {
            Ok(_) => return Ok(candidate),
            Err(VaultError::AlreadyExists(_)) => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("too many conflict copies share the same timestamp".to_owned())
}
