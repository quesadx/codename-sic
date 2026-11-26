---
id: M3-002
title: Task list view
phase: M3
status: done
depends_on: [M3-001, M2-005]
branch: task/M3-002-task-view
---

## Goal

Make indexed tasks visible and navigable in the app: a Tasks pane in the sidebar lists
tasks from the vault, and selecting one opens its source note. The view is read-only, so
notes remain untouched until a later round-trip task adds checkbox editing.

## Context

- Stack §7 (tasks live in notes, views read the index), D-0014 (task model and
  deliberate limits).
- M3-001 parses tasks and indexes them through `Index::tasks`; nothing in `app-ui` uses
  the index yet.
- `app-ui::shell` already owns the vault and keyboard-driven sidebar selection; reuse its
  dirty-buffer guard and note loading rather than adding a second selection path.

## Scope

In:

- Build a throwaway in-memory `Index` for the open vault off the UI thread when the Tasks
  pane is shown; query all tasks once. Closing and reopening the pane refreshes it.
- Sidebar tabs `Notes` and `Tasks`, clickable and bound to a configurable `ctrl-t` toggle
  (`tasks::ToggleTasks`). While Tasks is active, keep keyboard focus on the shell.
- Task rows show completion marker, title, and any due date, priority, project, repo or
  follow-up. Open tasks come before cancelled and done tasks, then by due date, note path
  and source order.
- Up/down/home/end move the task selection. Enter or a click opens the task's source note
  in the Notes pane, through the existing `select` path so unsaved buffers still refuse
  the switch. Refresh the pane after a successful save while it is visible.
- Loading, empty and index-error states stay usable and explain themselves.
- Tests: task rows and ordering, keyboard navigation, opening the source note, the dirty
  guard, empty vault, and a malformed note that makes the index fail.
- Update the task board and the keymap action table.

Out:

- Toggling completion, editing metadata, quick capture or any other note write.
- Task search/filter controls, cursor placement at the task, agenda, VTODO mapping,
  persistent index sharing with the CLI, and file watching.
- Changing the parser, index schema or Markdown rendering.

## Acceptance criteria

- [x] The Tasks tab lists indexed tasks with correct markers and metadata, open tasks
      first.
- [x] Arrow keys move the task selection and Enter opens the source note; a dirty buffer
      refuses the switch with the existing message.
- [x] An empty vault says there are no tasks; an index failure shows the error and leaves
      notes usable.
- [x] Showing or opening tasks writes nothing to the vault.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m3-002-config nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m3-002-vault
nix develop -c ./scripts/check.sh
```

Record fixture tasks and observed rows, the task opened from each note, the dirty-guard
refusal, and the desktop launch result in the log.

## Log

- 2026-11-25 agent: cut after M3-001 from the PLAN's task-view step; started on branch
  `task/M3-002-task-view`.
- 2026-11-25 agent: added Notes/Tasks tabs to the sidebar and a configurable
  `tasks::ToggleTasks` (`ctrl-t`). The Tasks pane builds an in-memory `Index` on the
  background executor, queries all tasks and sorts them open-first, then by due date,
  path and source order. Rows show `[ ]`/`[x]`/`[-]`, title and a wrapped metadata line.
  Up/down/home/end move the selection; Enter or a click switches to Notes and loads the
  source note through the existing dirty guard. A successful save while the pane is
  visible re-queries it. Loading, empty and index-error states are explicit. D-0015
  records the throwaway-index choice and its upgrade limit.
- 2026-11-25 agent: `cargo test -p app-ui --locked` passes 32/32. New tests cover
  ordering and metadata, keyboard navigation, opening the source note, refusal with an
  unsaved buffer, an empty vault and an invalid-UTF-8 note that fails the index while
  notes stay usable.
- 2026-11-25 agent: `nix develop -c ./scripts/check.sh` passes fmt, clippy, nextest
  (119 passed, 1 skipped), doctests, machete, deny, audit, task board and dependency
  policy. Audit reports the existing nine allowed unmaintained-crate warnings and no
  vulnerabilities.
- 2026-11-25 agent: desktop fixture `/tmp/opencode/sic-m3-002-vault` has three tasks in
  `alpha.md` (two open, one done) and one open task in `folder/beta.md`. X11 launch
  with `env -u WAYLAND_DISPLAY` showed the Notes tab, then `ctrl-t` showed four task
  rows in the expected order and the status bar read `4 tasks`.
  `/tmp/opencode/sic-m3-002-tasks-final.png` shows the pane, `-task-selected.png` shows
  Down Down selecting the beta task, and `-opened.png` shows Enter opening
  `folder/beta.md` on the Notes tab. SHA-256 hashes of both notes were identical before
  and after browsing tasks. A Wayland run stayed alive for 8 seconds with only the known
  font/Vulkan warnings. Screenshots: `/tmp/opencode/sic-m3-002-notes.png`,
  `-tasks-final.png`, `-task-selected.png`, `-opened.png`; logs:
  `/tmp/opencode/sic-m3-002-x11.log`, `-wayland.log`.

## Result

The sidebar now has Notes and Tasks panes. Tasks read the same parser and index as
M3-001 through a throwaway in-memory index built off the UI thread, with open tasks
first, due ordering and a wrapped metadata line. Enter opens the source note without
bypassing the unsaved-buffer guard, and showing tasks never touches the vault. Empty and
failed-index states stay usable. Follow-ups: M3-003 should add checkbox round-trip
editing, then quick capture and the agenda; share the persistent index and watcher with
`app-runtime` when pane-open rebuilds become noticeable (D-0015).
