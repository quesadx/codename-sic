---
id: M10-005
title: Tasks pane, capture and due dates
phase: M10
status: doing
depends_on: [M10-001, M10-004]
branch: task/M10-005-tasks-pane
---

## Goal

Tasks groups open work by project folder, with closed rows dimmed and the source note
shown. Capture writes to the open project's `Inbox.md`, the active project's inbox, or
the vault Inbox, and names the target. `d` sets a due date and `shift-d` clears it,
rewriting only the task line. The palette and context menus mirror the actions.

## Context

- M10-002a gave the project page tasks; the Tasks pane is still one flat list and
  capture always lands in the vault `Inbox.md`.
- M10-004 removes the old metadata; `sort_tasks` already orders open first by due date
  then source order.
- The writer follows the toggle contract: read the note from disk, match the task by
  start offset and title, write once, refuse a dirty buffer or stale line.

## Scope

In: `app-core/src/task.rs`, `app-ui/src/shell/{mod,panes,rows,tasks,sidebar,render,palette,status_bar,projects,tests}.rs`,
`docs/decisions/0016-quick-capture.md`, this task file.

Out: agenda shape, calendar, task dependencies, recurring tasks, a date-picker popover,
drag and drop.

## Acceptance criteria

- [ ] Tasks lists open tasks grouped by project folder, then closed rows dimmed in the
      same group; **No project** is last and legacy notes form their own group.
- [ ] Rows show due/scheduled/priority and the source note basename, omitting `Inbox.md`;
      arrows and Home/End skip group headers; `Space` toggles, `Enter` opens.
- [ ] Capture target is the open project's `Inbox.md`, else the active note's project
      inbox or legacy note, else the vault `Inbox.md`; the prompt names the target and
      a dirty target refuses the write.
- [ ] `d` opens a due-date prompt prefilled with the task's date or today; Enter
      rewrites only the `📅` token, `shift-d` removes it, and the context menu and
      palette mirror both.
- [ ] Set-twice is idempotent and clear leaves the line minus the token; CRLF is kept;
      a dirty buffer or stale line refuses. Proptest covers the writer.
- [ ] The status bar counts open tasks only; an empty Tasks pane says "No open tasks"
      and keeps capture.
- [ ] `./scripts/check.sh` passes and UI evidence is recorded.

## Verification

```
nix develop -c cargo test -p app-core task
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: cut from the tasks/projects plan; branch pending.

## Result
