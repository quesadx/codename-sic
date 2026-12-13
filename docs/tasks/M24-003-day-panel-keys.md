---
id: M24-003
title: Calendar Day panel by keyboard
phase: M24
status: done
depends_on: []
branch: task/M24-003-day-panel-keys
---

## Goal

The Day panel was pointer-only (`hardening.md`, M24).

## Scope

In: `L` enters the panel from the calendar grid; Up/Down walk its rows (due tasks, then
all-day, then timed events), Enter opens a task's note or edits an event, Space toggles a
task, `L` or Escape returns to the grid. The row highlight is the shared item row's
`selected` state. Out: a link-open key for events.

## Acceptance criteria

- [x] Every row is reachable and operable with no pointer.
- [x] `cargo test -p app-ui --lib` and `scripts/check.sh` green.

## Log

- 2026-12-13 agent: the key is `L`, not Tab. GPUI binds Tab to focus traversal, which runs
  before the shell's key handler, so Tab never reaches it. The panel is not a GPUI focus
  handle: the calendar surface already owns the keys, so a cursor on the view is enough.

## Result

Done. Test: `the_calendar_day_panel_works_by_keyboard` (enter, walk, clamp, Space toggle,
Escape back). Not covered: Enter on a row, and a Xephyr walk this round.
