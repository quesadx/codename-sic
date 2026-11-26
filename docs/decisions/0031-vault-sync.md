# D-0031: Three-way vault sync, merge limits and conflict copies

- Status: accepted
- Date: 2026-11-26
- Task: M6-002

## Context

Stack §9 chooses a stateful file sync over `RemoteStore` with sync state in SQLite, a
three-way merge through `diffy`, and conflict copies when a merge fails. Files must stay
the source of truth: sync may not silently overwrite or delete a note, and a deleted
database may only lose sync history. M6-001 already guarantees conditional remote writes
and deletes; M6-002 adds the local scan, state and merge policy.

## Decision

- `app-core` migration 3 adds
  `sync_state(path TEXT PRIMARY KEY, local_hash TEXT, remote_etag TEXT, base BLOB,
  synced_at TEXT)`. The row records the last agreed local blake3 hash, remote ETag and
  common-ancestor bytes. `Index::rebuild` and `Index::rescan` never touch it. Deleting the
  database loses merge history only; the next sync treats every path as a fresh,
  conservative reconcile.
- `app-sync::sync_vault` handles `.md` notes only. The local side comes from
  `Vault::list_notes` and raw bytes; the remote side from `RemoteStore::list` with a
  `stat` fallback when a listing has no ETag. Remote non-Markdown files are left in place
  and counted as skipped. Unreadable local notes are skipped with a warning and are never
  treated as deletions.
- Every write is conditional: `CreateOnly` for a new remote file, `IfMatch` for updates
  and deletes. There is no unconditional write path.
- Per path: unchanged/unchanged is a no-op; local-only change pushes; remote-only change
  pulls through `Vault::write_note`; both changed merges; no state and one side present
  creates or pulls; no state and both present merges with an empty base. Identical
  both-added bytes just record state.
- A merge requires both sides and the base to be valid UTF-8 and at most 1 MiB
  (`SyncOptions::merge_limit`, default 1 MiB). `diffy 0.5` is used with default features
  off. `diffy::merge(base, local, remote)` produces the merged text; conflict or an
  oversized/non-UTF-8 pair goes to the conflict-copy path.
- A clean merge writes the merged note through `Vault::write_note`, then pushes it with
  `IfMatch`. If that push loses the ETag race the merged local note stays and the next
  sync retries; the state row is not advanced.
- A conflict writes the remote bytes to
  `{stem} (conflict copy {YYYYMMDD-HHMMSS}){ext}` in the note's directory using the
  create-only atomic path. A same-second collision gets `-2`, `-3`, ... The local note
  remains primary; after the copy exists the local bytes are pushed with `IfMatch` so the
  two sides converge and the remote bytes survive only in the copy. If the copy cannot be
  written, neither side is changed. The copy is not in the scanned local list, so it is
  not uploaded in the same run; a later sync treats it as an ordinary local note.
- Deletion is asymmetric. A local deletion deletes the remote file only when its ETag
  equals the state's ETag, then drops the state. A remote deletion never deletes the local
  note: the local file is kept, the state is dropped and a warning is reported; the next
  sync sees a local-only note and uploads it again. Both missing drops the state. A stale
  ETag on a local push is reported as a conflict and leaves both sides unchanged; a stale
  ETag on a delete leaves the remote file in place.
- State is written after each successful path operation. A state write failure aborts the
  sync; the remote/local change already made is safe because the next run reconciles
  conservatively.
- A pull into a nested path creates each missing parent directory one component at a time
  and refuses an existing symlinked component, so a crafted remote path cannot make the
  sync create files or directories outside the vault.

## Consequences

The sync engine is deterministic and testable with an in-memory `RemoteStore`; no GPUI
dependency is needed. Conflict copies preserve both versions but are not merged back
automatically, and a remote deletion cannot be expressed as a tombstone: local
authority re-uploads the note. The local `Vault::write_note` pull has the same small
read-then-write race window as the editor; a concurrent local edit during a sync can be
overwritten. A note still on disk but hidden from `Vault::list_notes` (for example by an
ignore rule) is never treated as a local deletion: the remote copy is kept with a warning.
Remote paths whose leading or trailing whitespace OpenDAL would trim are rejected, because
the raw conditional PUT would otherwise address a different file. Attachments, periodic
sync, retries, resumable transfers and the sync UI are later tasks. The index is not
refreshed by `sync_vault` itself: the watcher or the M6-003 action reloads it after a run.
