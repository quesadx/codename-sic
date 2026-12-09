---
id: M8-005
title: Hardening pass over the recent UI changes
phase: M8
status: done
depends_on: [M8-004]
branch: task/M8-005-ui-hardening
---

## Goal

Audit the M8 UI work for code smells and latent bugs, tighten the shared code
paths without changing the visual design, and leave the quality gate green.

## Context

M8-001 and M8-004 added tabs, context menus, the panel layout and the shell
module split. The split moved ~12k lines mechanically, so duplicated row
builders, index-based dispatch and a few empty-state strings came along. A
separate agent owns visual UI work; this task is behaviour-preserving cleanup
plus small correctness/perf fixes.

## Scope

In:

- Remove duplicate and dead-ish code in the shell modules: palette prompt
  selection, calendar header buttons, task/project loading views, note-opening
  paths and pane refresh.
- Replace the double `match` plus `unreachable!()` in the project board.
- Fix small correctness issues found in review (case-insensitive `.md` suffix,
  stale visible shortcut hint, redundant notify, unused parameters).
- Keep every element id, label and rendered layout used by tests and the design.

Out:

- New features, visual redesign, dependency or token changes (the other agent
  owns the look).

## Acceptance criteria

- [x] No `unreachable!`/`unwrap`/`expect` in shell library code.
- [x] Palette, calendar and project rendering keep their ids, labels and
      behaviour while sharing one code path per repeated pattern.
- [x] `nix develop -c cargo test -p app-ui` passes.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-08 agent: branch `task/M8-005-ui-hardening`; baseline `check.sh` green
  before edits; audit of `shell/` under way.
- 2026-12-08 agent: deduplicated the ignore paths. The command palette now maps
  labels and actions through `CommandId` instead of positional rows; the four
  prompt palettes share `prompt_command`; confirm/cancel are wired once per
  render. The calendar header text buttons share one builder, and its buttons
  keep their ids and labels. Project task/board loading and error rows share
  `loading_row`/`error_row`; the board's second `match` and `unreachable!()` are
  gone. Note opening (task, backlink, project note, dashboard task) shares
  `open_vault_note`; task and agenda pane switching shares `show_task_pane`.
- 2026-12-08 agent: fixed review findings: the repo snapshot read now has a load
  id like every other background query; the calendar load counter moved to the
  shell so closing and reopening cannot accept a stale result; `.md` detection is
  case-insensitive through `markdown_file_name`; reloading a note refreshes
  visible tasks and links; overwriting no longer re-reads the text it just wrote;
  the visible "press r" hint is gone; `file_url` percent-encodes without a
  per-byte allocation; the unused `_window` save parameter and a redundant
  `cx.notify()` were removed. `cargo test -p app-ui`: 124 passed.
- 2026-12-08 agent: full gate green on the task commit in an isolated worktree
  (`/tmp/opencode/sic-m8-005`, detached at `914a52b`): `nix develop -c
  ./scripts/check.sh` printed `all checks passed` (fmt, clippy, nextest,
  doctests, machete, deny, audit, task board, dependency policy).
- 2026-12-08 agent: corrected the `.md` fix in review: the vault lists only
  lowercase `.md`, so a created `Note.MD` would vanish from the list after a
  reload. `markdown_file_name` now canonicalises any case to `.md` (and keeps a
  single suffix); the helper test covers `note`, `note.md` and `note.MD`.

## Result

Done. The M8 shell modules keep their rendering and behavior while sharing the
repeated paths: command dispatch is label-bound, prompt palettes and calendar
header buttons have one builder, project task/board states share row builders,
and note opening/pane switching have single entry points. Two stale-result races
(repo snapshots and calendar reloads) are closed, new note names always keep a single
lowercase `.md` suffix that the vault lists, and a leftover shortcut hint is removed. No
dependency, token or visual-design change.
