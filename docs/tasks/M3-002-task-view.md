---
id: M3-002
title: Task list view
phase: M3
status: doing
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

- [ ] The Tasks tab lists indexed tasks with correct markers and metadata, open tasks
      first.
- [ ] Arrow keys move the task selection and Enter opens the source note; a dirty buffer
      refuses the switch with the existing message.
- [ ] An empty vault says there are no tasks; an index failure shows the error and leaves
      notes usable.
- [ ] Showing or opening tasks writes nothing to the vault.
- [ ] `./scripts/check.sh` passes.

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

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
