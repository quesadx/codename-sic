---
id: M4-004
title: Calendar month and week views
phase: M4
status: doing
depends_on: [M4-003]
branch: task/M4-004-calendar-views
---

## Goal

Show the local vdir calendar from `app-calendar` as read-only month and week grids in
`app-ui`, with keyboard navigation and the events of every visible `.ics` resource placed
on their start date. This is the first user-facing calendar surface; the event editor,
recurrence expansion and CalDAV remain later tasks.

## Context

- Stack §6 (vdir layout, month/week grids are custom GPUI elements), §13 (`app-ui` is the
  only crate with GPUI; `app-calendar` owns vdir).
- PRODUCT: local vdir `.ics` calendars, month/week/agenda views, keyboard first.
- D-0018 (typed views are read-only), D-0020 (one `CalendarStore` per collection folder).
- M4-003 delivered `CalendarStore::open/list_calendar/read_calendar`; M4-001 delivered
  `CalendarFile::events` with `jiff` civil dates.

## Scope

In:

- `app-ui` depends on `app-calendar`. The local collection is `<vault>/calendar`, opened
  read-only; a missing folder shows a friendly empty state and is never created.
- New `app-ui/src/calendar_view.rs` with pure helpers: the vdir loader (one typed item per
  VEVENT: start date, `HH:MM` for timed events, summary, recurrence marker), a stable sort
  (all-day first, then time, then summary), month and week date ranges, and labels.
  Cancelled events are hidden. A malformed resource or VEVENT becomes a warning and does
  not hide its siblings.
- Shell: `calendar::ToggleCalendar` (`ctrl-shift-c`, keymap-configurable) and a
  "Toggle calendar" command switch the content pane to the calendar and back without
  touching the open note buffer. The header has previous/today/next, Month/Week, and a
  close action; month view is a six-week Monday-first grid with up to two event labels per
  day and a `+N` overflow count; week view is seven day columns listing every event.
- Keyboard while the calendar is open: left/right move one day, up/down one week,
  pageup/pagedown one month/week, `t` jumps to today, `m`/`w` switch view, `r` reloads the
  collection, `ctrl-shift-c` closes.
- Tests: loader (timed, all-day, cancelled, recurring marker, malformed isolation, missing
  folder, sort order), grid ranges (Monday start, 42 days, week boundaries), and a
  `#[gpui_kit::test]` covering open/close, month labels, navigation, week switch and the
  missing-folder state.
- D-0021 records the fixed `<vault>/calendar` collection and the read-only view limits.

Out:

- Creating, editing or deleting events, event selection/detail panes, event editor.
- Recurrence expansion (only the DTSTART occurrence is shown and marked `↻`), multi-day
  spans (only the start date is used), time-zone conversion (civil date/time from the
  `.ics` is shown as written), time-of-day week grid.
- Multiple calendar collections, `displayname`/`color`, subscriptions, reminders, ICS
  import/export, CalDAV and file watching.

## Acceptance criteria

- [ ] Opening the calendar shows a month grid for today with every visible event on its
      start date; cancelled events are absent and recurring events carry a marker.
- [ ] Left/right, up/down, pageup/pagedown, `t`, `m`/`w` and `r` update the view as
      described; the note editor and its unsaved buffer survive opening and closing.
- [ ] A missing `calendar/` folder shows the empty state, and a malformed `.ics` produces a
      warning while its siblings still render.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Record the view interactions, fixture shapes and warning behaviour in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M4 order after the vdir store as the month/week
  view task; started on branch `task/M4-004-calendar-views`.

## Result
