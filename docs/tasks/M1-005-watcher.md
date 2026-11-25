---
id: M1-005
title: Incremental indexing and file watching
phase: M1
status: todo
depends_on: [M1-004]
branch: ""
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

- [ ] Editing, adding and deleting a note updates the index within the debounce window.
- [ ] Unchanged saves do not rewrite rows (blake3 check).
- [ ] Rename is treated as delete+create with no stale path left in FTS.
- [ ] Watch failure logs a clear error and leaves `rescan` working.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-runtime watch
nix develop -c ./scripts/check.sh
# manual: run a watcher against a temp vault and edit files
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.

## Result
