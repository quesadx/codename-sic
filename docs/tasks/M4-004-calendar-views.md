---
id: M4-004
title: Calendar month and week views
phase: M4
status: done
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

- [x] Opening the calendar shows a month grid for today with every visible event on its
      start date; cancelled events are absent and recurring events carry a marker.
- [x] Left/right, up/down, pageup/pagedown, `t`, `m`/`w` and `r` update the view as
      described; the note editor and its unsaved buffer survive opening and closing.
- [x] A missing `calendar/` folder shows the empty state, and a malformed `.ics` produces a
      warning while its siblings still render.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Record the view interactions, fixture shapes and warning behaviour in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M4 order after the vdir store as the month/week
  view task; started on branch `task/M4-004-calendar-views`.
- 2026-11-26 agent: added `app-ui/src/calendar_view.rs` and the `app-calendar` dependency.
  It loads `<vault>/calendar` through `CalendarStore`, flattens each VEVENT to a start
  date, wall time (`HH:MM`), summary and recurrence marker, hides `STATUS:CANCELLED`, and
  sorts all-day first, then time, then summary. Malformed resources and VEVENTs become
  per-file warnings; a missing folder is an empty calendar. `month_days` always returns
  six Monday-first weeks and `week_days` the anchor week.
- 2026-11-26 agent: shell integration. `calendar::ToggleCalendar` (`ctrl-shift-c`, keymap
  configured, also in the command palette) swaps the content pane between the note and a
  six-week month grid or seven day columns. Month cells show up to two event labels and
  `+N more`; week columns list every event. Header controls cover prev/today/next and
  Month/Week; the keyboard adds arrows, pageup/pagedown, `t`, `m`/`w` and `r`. Choosing
  Notes or another note leaves the calendar; an unsaved buffer is preserved. D-0021
  records the fixed collection folder and the view limits.
- 2026-11-26 agent: `cargo test -p app-ui` passes 52/52, including 6 loader/grid unit
  tests (missing folder, timed/all-day/cancelled/recurring sort, malformed sibling,
  six-week Monday grid, week and labels) and 2 `#[gpui_kit::test]` cases (month navigation
  and view switching with an unsaved buffer; missing folder, bad-resource warning and
  note selection). `cargo clippy -p app-ui --all-targets --all-features -- -D warnings`
  and `cargo fmt --all -- --check` pass.
- 2026-11-26 agent: UI evidence under X11 (`env -u WAYLAND_DISPLAY`) against
  `/tmp/opencode/m4-004-vault` with one vdir file: `ctrl-shift-c` showed November 2026,
  the selected 25th, `09:00 Morning standup`, `16:00 ↻ Weekly sync`, `Ship M4-004` on the
  27th and `14:00 Calendar review` on the 26th; the cancelled event was absent.
  `w` showed the `Nov 23 – Nov 29, 2026` day columns with the same events. Screenshots:
  `/tmp/opencode/m4-004-ours-month.png`, `/tmp/opencode/m4-004-ours-week.png`. A final
  width tweak made week event labels fill their column; later X11 launches failed to
  create a surface (`Failed to create surface for any enabled backend: {}`), so that
  layout change was verified by the tests rather than a new capture.
- 2026-11-26 agent: `nix develop -c cargo nextest run --workspace` passes 168 tests
  (1 skipped), 8 more than M4-003. `nix develop -c ./scripts/check.sh` passes fmt, clippy,
  nextest, doctests, machete, deny, audit, task board and dependency policy; audit still
  reports ten allowed unmaintained-crate warnings and no new vulnerabilities.

## Result

`app-ui` now renders the local vdir calendar as read-only month and week views. The
collection is `<vault>/calendar`; every visible `.ics` resource contributes its VEVENTs,
cancelled events are hidden, and recurring events carry a marker without expansion. Month
view is a fixed six-week Monday-first grid with two labels per day and an overflow count;
week view lists all events in seven day columns. Keyboard navigation follows the day, week
or month, and `r` re-reads the folder so external edits appear without a watcher. A
missing folder and malformed resources are visible states rather than failures, and
opening the calendar leaves the note buffer untouched.

Follow-ups: the event editor is the next M4 task file; it is not cut yet. Recurrence
expansion, multi-day spans, viewer-zone conversion, a time-of-day week grid, multiple
collections (`displayname`, `color`), a configurable calendar path, calendar file
watching, reminders, ICS import/export and CalDAV remain out of scope (D-0021).
