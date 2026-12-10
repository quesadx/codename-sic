---
id: M10-007
title: Workspace state
phase: M10
status: doing
depends_on: []
branch: task/M10-007-workspace-state
---

## Goal

The vault carries its own workspace: open note tabs, the active note and folded folders
live in `<vault>/.sic/workspace.json`, are written atomically on each change and return
on the next open. A missing note is skipped, a malformed file is an empty workspace, and
`.sic/` stays out of the note walk, tree and index.

## Context

- Folded folders were kept in an app-data `collapsed` file beside the zoom/layout state,
  so they did not travel with the vault; open tabs were not persisted at all.
- `app-runtime` already has the atomic JSON write helper and `serde_json_lenient`
  (settings and keymap), so the state file needs no new dependency.
- The vault walk already skips dot-directories, and the index reads that walk, so
  `.sic/` is excluded without a second rule.

## Scope

In: `app-runtime/src/workspace.rs`, `app-runtime/src/config.rs`,
`app-runtime/src/lib.rs`, `app-ui/src/shell/mod.rs`, `app-ui/src/shell/vault.rs`,
`app-ui/src/shell/tabs.rs`, `app-ui/src/shell/tree.rs`, `app-ui/src/shell/tests.rs`,
this task file.

Out: tab drag-reorder, splits, binary/protobuf state, an index of tabs, syncing the
workspace through remote sync.

## Acceptance criteria

- [x] Tabs in strip order, the active note and folded folders round-trip through
      `<vault>/.sic/workspace.json`.
- [x] Each save is atomic and creates `.sic/` on first use; a failed save only logs.
- [x] Restore skips notes that no longer exist and keeps the saved order and active note.
- [x] A missing or malformed file falls back to an empty workspace and never blocks
      opening the vault.
- [x] `.sic/` stays out of the note walk, tree and index.
- [x] Tests cover the round-trip, malformed input, restore and save-on-change.
- [x] `nix develop -c cargo test -p app-runtime` and `cargo test -p app-ui --lib` pass.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-runtime
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M10-007-workspace-state`. Took over the in-flight
  implementation already in the tree and cut this task file for it.
- 2026-12-10 agent: `app-runtime` gains `Workspace` (tabs, active, collapsed) with
  `load`/`save`; `config::write_atomic` is shared and names the temp file after its
  target. `app-ui` saves on activate, open, close, replace, rename, fold and vault
  switch; `Shell::new` and `open_vault` restore, filtering missing notes and folders.
- 2026-12-10 agent: `cargo test -p app-runtime workspace`: 1 passed; `cargo test -p
  app-ui --lib workspace`: 2 passed (restore, save-on-change).
- 2026-12-10 agent: removed the app-data `collapsed` file path and helpers; the state
  now lives only in the vault.
- 2026-12-10 agent: `nix develop -c ./scripts/check.sh` green (fmt, clippy, nextest,
  doctests, machete, deny, audit, task board, dependency policy).

## Result

Done. `<vault>/.sic/workspace.json` holds open tabs in strip order, the active note and
folded folders. `Workspace::load`/`save` are atomic (temp file, sync, rename), a missing
or malformed file is empty, and restore skips notes and folders that are gone. `app-ui`
writes after every tab, fold and vault change, so reopening a vault returns the same
tabs and folds. The vault walk already skips dot-directories, so `.sic/` is invisible to
the tree and index; no index or dependency involvement. Verification: app-runtime
workspace test and the two app-ui workspace tests pass; full `scripts/check.sh` green.
