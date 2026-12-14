---
id: M11-003
title: Calendar Day list with due tasks and month dots
phase: M11
status: done
depends_on: [M11-001]
branch: task/M11-003-calendar-day-list
---

## Goal

The Calendar sidebar becomes the Day list: open tasks due that day, then all-day events,
then timed events by time. A task marker toggles without opening the note, the row opens
the source note, the month grid marks days with open due tasks, and the duplicate pinned
New event is removed.

## Context

- The plan is [plans/markdown-first.md](../archive/plans/markdown-first.md), step 3; D-0039.
- Tasks load through the existing in-memory index pass; the calendar does not need
  project discovery.
- `refresh_tasks_if_visible` already reloads the Tasks pane after a toggle, capture or
  due edit; it must cover Calendar too.

## Scope

In: `app-ui/src/shell/{calendar,sidebar,rows,tasks,panes,status_bar,tests}.rs`, this task
file.

Out: multi-day spans (M11-004), a keyboard focus model for the Day list (pointer-first
shortcut), event categories.

## Acceptance criteria

- [x] Opening the calendar loads tasks through `load_tasks`; task and event loads are
      independent, and one failure shows a muted inline error while the other list still
      renders.
- [x] The Day list order is open due tasks, all-day events, timed events by time. Closed
      tasks never appear.
- [x] A task marker click toggles the task and stops propagation; the row opens the
      source note; an event row opens the editor.
- [x] The day header counts open tasks and events; "Nothing on this day" appears only
      when both are empty.
- [x] The month grid draws an accent dot on days with open due tasks.
- [x] `refresh_tasks_if_visible` covers Calendar, so toggles and due edits update the
      list.
- [x] The sidebar's pinned New event is gone; the calendar header keeps one New event.
- [x] Tests cover the order, the marker click, the independent failures, the empty state,
      the dots and the refresh; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M11-003-calendar-day-list`. Opening the calendar calls
  `load_tasks`; `refresh_tasks_if_visible` already covers Calendar.
- 2026-12-10 agent: the Calendar sidebar is the Day list: open tasks due the selected
  day, all-day events, then timed events. `calendar_task_row` gives the marker its own
  toggle click that stops propagation; the row opens the source note.
- 2026-12-10 agent: task and event loads render independently. `calendar-task-error` is a
  muted inline line; `calendar-sidebar-error` keeps its event retry. The empty state is
  "Nothing on this day" when both lists are empty (the missing calendar folder keeps its
  own message).
- 2026-12-10 agent: the day header counts `N open tasks` then `N events`; the month cell
  draws a 4px accent square on days with open due tasks. The pinned sidebar New event is
  deleted; the header keeps the one New event action.
- 2026-12-10 agent: tests cover order by rendered bounds, marker toggle without opening
  the note, row open, the header counts, the month dot, both independent failures, the
  empty state and the post-toggle refresh. app-ui has 220 tests.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. The Calendar Day list is the one place where a day's events and due tasks meet:
open tasks first, then all-day events, then timed events, with one header count and one
empty state. The task marker toggles in place; the row opens its source note. The month
grid marks due days with the accent, and the duplicate sidebar New event is gone. Task
and event loads fail independently. Verification: 220 app-ui tests and the full check
pass.
