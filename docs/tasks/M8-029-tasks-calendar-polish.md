---
id: M8-029
title: Tasks and calendar surface polish
phase: M8
status: done
depends_on: [M8-028]
branch: task/M8-029-tasks-calendar-polish
---

## Goal

A task offers the same right-click menu wherever it is a row, and month/week event
pills read like the Day list: muted time, foreground summary.

## Context

- The Tasks pane's task rows had a context menu; the Calendar Day list's task rows did
  not, against the list-row rule in `docs/DESIGN.md`.
- Month and week pills painted the whole line in one color, so the time did not step
  back from the summary the way it does in the Day list.

## Scope

In: `app-ui/src/shell/rows.rs` (one shared `task_context_menu`), `shell/calendar.rs`
(pill colors), `shell/tests.rs`, this task file.

Out: the Day list's category column width (truncation stays the rule), the event form's
inset (tried and reverted; `max_w_full` flush is intended).

## Acceptance criteria

- [x] Calendar Day list task rows carry the same `Open note / Toggle task / Set due
      date… / Clear due date` menu as the Tasks pane.
- [x] Month and week pills show the time muted and the summary in the row foreground,
      truncating only the summary; aria labels unchanged.
- [x] `nix develop -c cargo test -p app-ui` and `./scripts/check.sh` pass.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M8-029-tasks-calendar-polish`. Extracted the task
  context menu so the Day list and the Tasks pane share it, with a test that toggles a
  Day-list task through the menu without leaving the calendar. Event pills split into a
  muted time and a foreground summary, one line, summary truncated. A narrow-pane form
  inset was tried and reverted because it stacked the Date/Time pair and failed the
  calendar editor layout test.
- 2026-12-11 agent: `cargo test -p app-ui` 290 passed and `./scripts/check.sh` green.
