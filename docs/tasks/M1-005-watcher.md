---
id: M1-005
title: Incremental indexing and file watching
phase: M1
status: done
depends_on: [M1-004]
branch: "task/M1-005-watcher"
---

## Goal

Keep the index current when files change outside the app, with a debounced watcher and
an explicit rescan fallback for folders where native watching is unreliable.

## Context

- Stack §5 (`notify` 8.2.x + `notify-debouncer-full` 0.6.0), §14 risk 16 (synced,
  network and virtual folders).
- `gpui-component` pins `notify ^8.2`; do not move to v9.

## Scope

In:

- Watcher service in `app-runtime`: debounced events, coalesce by path, ignore-filtered.
- Update the index for create/modify/delete/rename; blake3 short-circuit for unchanged
  content.
- `rescan` command/API that rebuilds or diffs without the watcher.
- Graceful behaviour when the watch limit is exhausted or the backend fails: log and
  offer rescan.
- Tests for event coalescing/rename mapping with synthetic events; manual test against
  a temp vault.

Out:

- Sync conflict resolution, editor-driven change notifications, UI status.
- Network-filesystem polling implementation (document the fallback; add later if
  needed).

## Acceptance criteria

- [x] Editing, adding and deleting a note updates the index within the debounce window.
- [x] Unchanged saves do not rewrite rows (blake3 check).
- [x] Rename is treated as delete+create with no stale path left in FTS.
- [x] Watch failure logs a clear error and leaves `rescan` working.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-runtime watch
nix develop -c ./scripts/check.sh
# manual: run a watcher against a temp vault and edit files
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.
- 2026-11-25 agent: started; branch `task/M1-005-watcher` from main.
- 2026-11-25 agent: `app-core` index gained `sync_paths` and `rescan` plus `SyncStats`.
  Both share one transactional apply path: re-read candidate notes, compare the blake3
  hex with the indexed hash and skip unchanged rows, delete+insert changed notes, and
  delete rows and their FTS entries when a note disappears. Any added or removed path
  triggers one full link-resolution pass so backlinks to a new or renamed target are
  never stale. `rebuild` reuses the same per-note insert helper, so full and incremental
  indexing parse identically.
- 2026-11-25 agent: `app-runtime` gained `watch::VaultWatcher` on notify `8.2.2` and
  `notify-debouncer-full` `0.6.0` (stack pins). Debounced batches go through a channel
  to a worker that owns the write connection, coalesces queued batches, maps both sides
  of renames to paths, drops hidden/`target`/root-`.gitignore` paths, and falls back to a
  full diff for directory or non-note events. The worker runs one `rescan` before
  processing events so changes made while the app was closed are caught up. Start
  failures log an error naming rescan; backend errors log a warning per batch.
  `app_runtime::rescan(vault, index_path)` is the watcher-free API.
- 2026-11-25 agent: tests: `cargo test -p app-core index` 10/10 (incremental modify,
  unchanged-hash row identity, delete, rename with clean FTS, full rescan diff, link
  re-resolution when a target appears, plus the earlier rebuild/query tests);
  `cargo test -p app-runtime watch` 4/4 (synthetic coalescing, rename Both/From/To,
  hidden and gitignored filtering, directory/non-note rescan, start failure then
  rescan). The ignored real-filesystem test
  `cargo test -p app-runtime watch_indexes_create_modify_and_delete -- --ignored`
  passed in 0.50 s with a 150 ms debounce, covering modify, create and delete against a
  temp vault. `./scripts/check.sh` is green.

## Result

The index now stays current without the app driving writes. `Index::sync_paths` takes
the paths from a debounced watcher batch (or any caller) and only rewrites notes whose
bytes changed; unchanged saves keep their row id, and removed paths lose their FTS rows
in the same transaction. `Index::rescan` diffs the whole vault without a watcher and is
the documented fallback for exhausted watch limits, backend errors and network or
virtual folders. `VaultWatcher` runs the debouncer plus a worker thread, catches up on
start, and keeps going after per-batch errors by logging and leaving the index
rebuildable. Full rebuilds and incremental updates share one parser/insert path, so
their row contents agree; row ids are deterministic only for a full rebuild.

Follow-ups: M1-006 exposes `rescan`/watch through the CLI. Watcher-side filtering only
reads the vault-root `.gitignore` (nested ignore files are still enforced by
`Vault::list_notes` before indexing); add nested matchers if they cause repeated
rescans. A polling watcher for network filesystems remains deferred; rescan is the
fallback.
