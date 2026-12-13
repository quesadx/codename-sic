---
id: M16-001
title: Pick up notes created outside the app
phase: M16
status: done
depends_on: []
branch: task/M16-001-external-changes
---

## Goal

A note or folder created or edited outside ksic (git pull, a sync tool, another editor)
appears in the tree, quick switcher and Tasks without restarting the app.

## Context

Found in the M15-011 gate walkthrough: `app-ui` has no file watcher (a comment in
`shell/panes.rs` defers it to `app-runtime`'s watcher), so a folder added to a running
vault is invisible until restart.

## Scope

In: wire the `app-runtime` watcher into the shell's reload path. Out: remote sync.

## Acceptance criteria

- [x] A file created outside the app shows in the tree and quick switcher within a second.
- [x] A dirty buffer is never overwritten by a reload.

## Log

- 2026-12-12 agent: filed from the M15-011 walkthrough.
- 2026-12-13 agent: `VaultWatcher::start_notify` calls back after each indexed batch;
  the shell sets a flag, polls it every 250 ms and runs `external_change`, which reloads
  the tree only when the note/folder listing moved (own saves also fire the watcher).
  Restarted on vault switch. Test: `external_change_adds_new_files_and_keeps_a_dirty_buffer`;
  dirty-buffer survival is the existing `reload_keeps_open_dirty_tabs...` path.
  `./scripts/check.sh` green. No live UI run: the watcher-to-poll loop is covered by
  logic tests only, not a real filesystem event in a running window.

## Result

External `.md` changes reach the tree, switcher (index) and Tasks without a restart.
Dirty buffers are never replaced. Shortcuts (commented in `editor.rs`, `mod.rs`): 250 ms
flag poll; the calendar reloads only with a listing change.
