---
id: M11-003
title: Calendar Day list with due tasks and month dots
phase: M11
status: todo
depends_on: [M11-001]
branch:
---

## Goal

The Calendar sidebar becomes the Day list: open tasks due that day, then all-day events,
then timed events by time. A task marker toggles without opening the note, the row opens
the source note, the month grid marks days with open due tasks, and the duplicate pinned
New event is removed.

## Context

- The plan is [plans/markdown-first.md](../plans/markdown-first.md), step 3; D-0039.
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

- [ ] Opening the calendar loads tasks through `load_tasks`; task and event loads are
      independent, and one failure shows a muted inline error while the other list still
      renders.
- [ ] The Day list order is open due tasks, all-day events, timed events by time. Closed
      tasks never appear.
- [ ] A task marker click toggles the task and stops propagation; the row opens the
      source note; an event row opens the editor.
- [ ] The day header counts open tasks and events; "Nothing on this day" appears only
      when both are empty.
- [ ] The month grid draws an accent dot on days with open due tasks.
- [ ] `refresh_tasks_if_visible` covers Calendar, so toggles and due edits update the
      list.
- [ ] The sidebar's pinned New event is gone; the calendar header keeps one New event.
- [ ] Tests cover the order, the marker click, the independent failures, the empty state,
      the dots and the refresh; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

## Result
