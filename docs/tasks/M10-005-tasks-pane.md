---
id: M10-005
title: Tasks pane, capture and due dates
phase: M10
status: done
depends_on: [M10-001, M10-004]
branch: task/M10-005-tasks-pane
---

## Goal

Tasks groups open work by project folder, with closed rows dimmed and the source note
shown. Capture writes to the open project's `Inbox.md`, the active project's inbox, or
the vault Inbox, and names the target. `d` sets a due date and `shift-d` clears it,
rewriting only the task line. The palette and context menus mirror the actions.

## Context

- M10-002a gave the project page tasks; the Tasks pane was still one flat list and
  capture always landed in the vault `Inbox.md`.
- M10-004 removed the old metadata; `sort_tasks` already orders open first by due date
  then source order.
- The writer follows the toggle contract: read the note from disk, match the task by
  start offset and title, write once, refuse a dirty buffer or stale line.

## Scope

In: `app-core/src/task.rs`, `app-ui/src/shell/{mod,panes,rows,tasks,sidebar,render,palette,status_bar,projects,tree,tests}.rs`,
`docs/decisions/0016-quick-capture.md`, this task file.

Out: agenda shape, calendar, task dependencies, recurring tasks, a date-picker popover,
drag and drop.

## Acceptance criteria

- [x] Tasks lists open tasks grouped by project folder, then closed rows dimmed in the
      same group; **No project** is last and legacy notes form their own group.
- [x] Rows show due/scheduled/priority and the source note basename, omitting `Inbox.md`;
      arrows and Home/End skip group headers; `Space` toggles, `Enter` opens.
- [x] Capture target is the open project's `Inbox.md`, else the active note's project
      inbox or legacy note, else the vault `Inbox.md`; the prompt names the target and
      a dirty target refuses the write.
- [x] `d` opens a due-date prompt prefilled with the task's date or today; Enter
      rewrites only the `📅` token, `shift-d` removes it, and the context menu and
      palette mirror both.
- [x] Set-twice is idempotent and clear leaves the line minus the token; CRLF is kept;
      a dirty buffer or stale line refuses. Proptest covers the writer.
- [x] The status bar counts open tasks only; an empty Tasks pane says "No open tasks"
      and keeps capture.
- [x] `./scripts/check.sh` passes and UI evidence is recorded.

## Verification

```
nix develop -c cargo test -p app-core task
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M10-005-tasks-pane`. `Task::set_due` inserts, replaces
  or clears only the `📅` token, keeps the line ending and other metadata, and is a
  no-op when the date is unchanged; a proptest proves set-then-clear restores the line.
- 2026-12-10 agent: `Projects::task_groups` maps each task to its folder project or
  legacy note once per load; the Tasks pane renders project headers, open rows first and
  closed rows dimmed, with the source note in the row detail (hidden for `Inbox.md`).
  Arrows skip headers; the status bar counts open tasks only.
- 2026-12-10 agent: `capture_target` follows the open page, then the active note's
  nearest `_project.md` (or legacy frontmatter), then the vault inbox; the prompt and
  its action name the target. The Tasks pane now loads through the combined project and
  task pass.
- 2026-12-10 agent: `d` opens a prefilled prompt and `shift-d` clears the due date from
  the Tasks/Agenda selection or the project page; the task context menu and the palette
  commands call the same methods. Invalid input keeps the prompt open with
  `Use a due date like 2026-12-01.`; dirty and stale lines refuse.
- 2026-12-10 agent: tests cover grouping and header skipping, capture precedence and
  the project inbox write, due set/clear and invalid input; app-ui has 207 tests.
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/sic-m10e-vault`; Tasks showed
  `Sic · 2 open` (model task with `due 2026-12-01 · alpha`, Inbox task, dimmed old task)
  and `No project · 1 open` (loose task · home); `d` showed the due prompt prefilled
  `2026-12-01`; `ctrl-n` showed `Capture task in Projects/Sic/Inbox.md` and
  `Add to Projects/Sic/Inbox.md`. Screenshots:
  `/tmp/opencode/sic-m10e-tasks3.png`, `/tmp/opencode/sic-m10e-due.png`,
  `/tmp/opencode/sic-m10e-capture.png`.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. Tasks is now the workbench: rows group by project folder, legacy notes and
"No project", with open work first, closed rows dimmed and the source note named. Capture
names and writes the project inbox the user is looking at. `d` sets and `shift-d` clears a
task's due date by rewriting one token, with the same dirty/stale guards as a toggle; the
context menu and palette mirror the actions. Verification: the app-core writer tests and
proptest, 207 app-ui tests and the full check pass; the X11 screenshots above record the
grouped pane, the due prompt and the named capture target.
