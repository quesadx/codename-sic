---
id: M6-002
title: Three-way vault sync and conflicts
phase: M6
status: done
depends_on: [M6-001]
branch: task/M6-002-vault-sync
---

## Goal

Sync a vault's Markdown notes with a `RemoteStore`: a first sync uploads or downloads,
later syncs push one-sided edits, pull one-sided remote edits, merge disjoint edits with
a three-way merge, and preserve both versions when a merge conflicts. Sync state lives in
SQLite and never becomes the only copy of a file.

## Context

- Stack §9: sync state in SQLite (path, blake3 hash, remote ETag/revision), three-way
  merge with `diffy`, conflict copies when merge fails.
- AGENTS.md: files are the source of truth; never silently delete or overwrite a user
  file; unresolvable conflicts become conflict copies.
- M6-001 provides `RemoteStore` and conditional writes/deletes. M4-008 is the closest
  prior art for pairing by path, attributing changes and refusing stale writes.
- D-0031 records the state schema, merge limits and deletion policy.

## Scope

In:

- `app-core::index`: a third migration adding a `sync_state` table
  (`path TEXT PRIMARY KEY`, `local_hash TEXT`, `remote_etag TEXT`, `base BLOB`,
  `synced_at TEXT`) plus typed get/put/remove/all methods. `rebuild` and `rescan` do not
  touch it; deleting the database loses sync history only, never a note.
- `app-sync::sync_vault(vault, store, index, options) -> Result<SyncReport,
  SyncError>` for `.md` notes only. `SyncReport` counts pulled, pushed, merged,
  conflicts, deleted remote, kept local, warnings; every warning names the path and the
  reason.
- Per-path rules:
  - No state, local only: create the remote file with `CreateOnly`; a condition failure
    means both sides added, so go to the merge/conflict path.
  - No state, remote only: pull to a new local note atomically; never overwrite an
    existing local file.
  - No state, both: treat as both-added; merge with an empty base only when both are
    UTF-8 and small enough; otherwise conflict.
  - Unchanged on both sides (hash and ETag match state): no-op.
  - Local changed, remote unchanged: push with `IfMatch`; a condition failure is a
    conflict, not a retry.
  - Remote changed, local unchanged: pull through `Vault::write_note` and update state.
  - Both changed: three-way merge with `diffy` using the stored base bytes. Clean merge:
    write the merged note atomically, then push with `IfMatch`; if the push loses the
    race, keep the merged local and report it for the next sync. Conflicted merge: keep
    the local note as primary and write the remote bytes to a conflict copy; report it.
  - Local deleted, remote unchanged: delete remote with `IfMatch` and drop state.
  - Remote deleted, local unchanged or changed: keep the local file and warn; remote
    deletion never deletes a local note. Both missing: drop state.
  - Only `todo -> done` style rules do not apply here; sync never rewrites note text
    except for a pull or a clean merge, and both go through the atomic write path.
- Merge limit: files up to 1 MiB and valid UTF-8. Larger or non-UTF-8 pairs become
  conflict copies. `diffy` is added at its current 0.5.x with default features off.
- Conflict copy name: `{stem} (conflict copy {YYYYMMDD-HHMMSS}){ext}`, unique on disk,
  written atomically in the same directory. The copy is not uploaded in the same run.
- Local scan uses `Vault::list_notes`; remote non-Markdown files are left untouched and
  counted as skipped. Attachments are out of scope for M6.
- Tests with a fake in-memory `RemoteStore` and a temp vault: first sync each direction,
  no-op, local push, remote pull, clean merge, overlapping conflict preserves both
  bytes, stale ETag changes nothing, both-added, local delete propagates, remote delete
  keeps the local file, both missing, non-UTF-8 pair conflicts, state survives an index
  rescan, deleted state forces a conservative reconcile.
- D-0031 records the schema, merge limit, conflict naming and deletion asymmetry.

Out:

- Attachments and non-Markdown files; empty directories; symlinks.
- Automatic periodic sync, retries, resumable transfers and large-file streaming.
- Deciding deletion interactively; the UI action and policy (M6-003).
- Secret storage (M6-004) and Drive (M6-005).

## Acceptance criteria

- [x] A first sync uploads local notes and downloads remote notes; a second run is a
      no-op.
- [x] One-sided local and remote edits converge; a clean three-way merge keeps both
      sets of edits.
- [x] An overlapping edit writes one conflict copy containing the remote bytes, keeps
      the local note, and loses neither version.
- [x] A stale ETag aborts the write and leaves both sides unchanged.
- [x] Remote deletion never removes a local note; local deletion removes the remote
      file only when its ETag is unchanged.
- [x] Rebuild/rescan of the index leaves sync state intact; a missing state row only
      causes a conservative reconcile.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-sync
nix develop -c cargo test -p app-core
nix develop -c ./scripts/check.sh
```

Record the fixture notes before/after each scenario, the merge output, the conflict copy
bytes and the state rows in the log.

## Log

- 2026-11-26 agent: cut from the PLAN M6 order as the stateful sync engine.
- 2026-11-26 agent: started on branch `task/M6-002-vault-sync`.
- 2026-11-26 agent: `app-core` migration 3 adds `sync_state(path, local_hash,
  remote_etag, base, synced_at)` with `sync_state`, `sync_states`, `put_sync_state` and
  `remove_sync_state`. `rebuild` and `rescan` leave it alone. `Vault::create_note` and
  `create_note_bytes` add an atomic create-only write (temp file + hard link), so a pull
  or conflict copy can never replace an existing local file.
- 2026-11-26 agent: `app-sync::sync` adds `sync_vault`, `SyncOptions` (1 MiB merge
  limit) and `SyncReport` (pulled, pushed, merged, conflicts, deleted remote, kept
  local, skipped, warnings). `diffy` 0.5.2 is added with default features off. Every
  remote write/delete is conditional; conflict copies use
  `{stem} (conflict copy YYYYMMDD-HHMMSS).md` in the note's directory. D-0031 records
  the schema, limits, conflict naming and deletion asymmetry.
- 2026-11-26 agent: sync tests with an in-memory `RemoteStore` and temp vault. First
  sync: `local.md` `# Local\n` was created remotely, `remote.md` `# Remote\n` was
  written locally, and two state rows were recorded; the second run was all zeros. A
  local-only edit pushed `local edit\n`; a remote-only edit pulled `remote edit\n`.
  Clean merge: base `one\ntwo\nthree\n`, local `ONE\ntwo\nthree\n`, remote
  `one\ntwo\nTHREE\n` produced `ONE\ntwo\nTHREE\n` locally and remotely with the same
  bytes in the state row.
- 2026-11-26 agent: conflict evidence. Base `base\n`, local `local\n`, remote
  `remote\n`: the local note stayed `local\n`, the remote was pushed to `local\n`, and
  `note (conflict copy 20261126-031523).md` contained exactly `remote\n`. A forced
  stale ETag left the local note `local edit\n`, the remote `base\n`, the old state row
  and reported one conflict. A non-UTF-8 pair (`ff fe` local, `fe ff` remote) kept the
  local bytes, wrote `fe ff` to a conflict copy and pushed `ff fe` to the remote.
- 2026-11-26 agent: deletion evidence. Removing the local note deleted the remote file
  once and dropped the state; removing the remote file kept the local note, counted it
  as kept local and dropped the state (the next run re-uploaded it, so remote deletion
  never deletes local data). Both missing dropped the state. A symlinked local directory
  was refused before a nested remote note could be pulled through it.
  `Index::rescan` and `Index::rebuild` preserved the state row and the next sync was a
  no-op; deleting the state row made the next run treat both copies as added and
  preserve the local one plus a conflict copy.
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy, 263 nextest tests with 3
  skipped, doctests, machete, deny, audit, task board and dependency policy. `cargo
  deny` first rejected the new `app-core` path dependency as a wildcard; adding
  `version = "0.0.0"` fixed it. `cargo tree -p app-sync` shows `diffy 0.5.2` and no
  `openssl-sys` or `aws-lc-sys`.

## Result

M6-002 adds the stateful three-way vault sync. `app-core` migration 3 keeps per-path
blake3, ETag and common-ancestor bytes in SQLite without touching them on rebuild or
rescan. `app-sync::sync_vault` scans local Markdown notes, lists the remote store, and
applies the conditional create/update/delete rules. Clean merges go through `diffy` and
are written atomically; overlapping, oversized or non-UTF-8 pairs keep the local note
primary and write the remote bytes to a same-directory conflict copy. Remote deletion
never deletes a local note; local deletion removes the remote file only when its ETag is
unchanged. D-0031 records the schema, 1 MiB/UTF-8 merge limit, conflict naming and
deletion policy.

Evidence: 15 tests in `app-sync/tests/vault_sync.rs`, the new app-core state and
create-only tests, and `./scripts/check.sh` green. The fake store exercises the full
matrix; the real Nextcloud two-way gate remains M6-003.

Follow-ups: M6-003 wires settings, the sync action and the real Nextcloud gate;
conflict copies become ordinary notes on a later sync, so a merge-back view may follow;
the local pull has the same small read/write race window as the editor; periodic sync,
retries and attachments remain out of scope.
