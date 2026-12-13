---
id: M23-004
title: ctrl-s off the UI thread
phase: M23
status: done
depends_on: [M23-001]
branch: task/M23-004-save-background
---

## Goal

The save's guard read and atomic write blocked the UI thread (`hardening.md`, M23).

## Scope

In: the ctrl-s path (`start_save_active` in `editor.rs`). The text and loaded hash are
snapshotted on the UI thread; the guard read and write run in the background; landing sets
`saved` to the snapshot, so keys typed meanwhile stay dirty. Out: `try_save_tab`, which the
save-then-quit, save-then-close and save-then-replace prompt flows still call
synchronously: each continues only on success, so making them async means turning three
modal flows into continuations. It refuses while a background save runs (`saving`).
shortcut: modal prompt saves block, upgrade when one is seen to hitch.

## Acceptance criteria

- [x] Typing during a save stays dirty (`typing_during_a_save_stays_dirty`).
- [x] A change on disk before the guard read still conflicts, never overwrites
      (`a_change_during_a_save_conflicts_instead_of_overwriting`).
- [x] A failed write keeps the buffer and message (existing test).
- [x] `scripts/check.sh` green.

## Result

Done. Not covered: closing the tab during a save (the landing finds no tab and the write
stands; no data is lost, the file is the saved text).
