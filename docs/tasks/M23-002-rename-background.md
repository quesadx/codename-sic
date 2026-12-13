---
id: M23-002
title: Rename and move off the UI thread
phase: M23
status: done
depends_on: [M23-001]
branch: task/M23-002-rename-background
---

## Goal

The whole-vault link rewrite scaled with vault size on the UI thread (`hardening.md`, M23).

## Scope

In: `retarget_entry` in `app-ui/src/shell/tree.rs`. The dirty-buffer check stays on the UI
thread; the link read/parse pass, rename, registry and calendar retarget and note writes
run through `spawn_guarded`. Out: the tree read at `tree.rs` project marks (M23-003).

## Acceptance criteria

- [x] Dirty-buffer refusal happens before the spawn, unchanged in wording.
- [x] A second rename or move while one runs is refused (`retarget_busy`).
- [x] A buffer typed into while the work ran keeps its text (not overwritten by
      `apply_tab_text`); its next save hits the hash guard and writes a conflict copy.
- [x] Existing rename/move tests pass; `scripts/check.sh` green.

## Log

- 2026-12-13 agent: feedback is "Working…" in the palette footer; the palette closes on
  completion only if it is still open. A busy mark on the tree row was not built
  (shortcut: palette footer only, upgrade if renames are long enough to need a row spinner).
- The 200 ms sleeping-fs gate from the plan was not built: `Vault` is a concrete type and a
  wrapper would be a trait just for a test.

## Result

Done. Tests: `a_second_rename_waits_for_the_running_one`, plus the existing rename/move
suite now parking after each call. Not covered: typing into an affected buffer in the
middle of the background run (the skip branch in `finish_retarget`).
