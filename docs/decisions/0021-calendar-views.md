# D-0021: Calendar month and week views

- Status: accepted
- Date: 2026-11-25
- Task: M4-004

## Context

M4-003 added `CalendarStore` for one vdir collection, but nothing chose where that
collection lives or showed it. PRODUCT puts the calendar in the same vault as notes and
projects; D-0020 leaves multiple-collection discovery out of the store. The stack says
month/week grids are custom GPUI elements (`gpui-kit`'s `Calendar` is a date picker), and
AGENTS.md requires GPUI types only in `app-ui`.

## Decision

- The local collection is `<vault>/calendar`, fixed for now. The view opens it read-only;
  a missing folder shows an empty state and is never created by viewing. This keeps the
  calendar beside the notes, is readable and diffable, and needs no settings surface yet.
- `app-ui` depends on `app-calendar`. `app-ui/src/calendar_view.rs` loads every visible
  `.ics` resource into flat items (start date, wall-clock `HH:MM` for timed events,
  summary, recurrence marker). The typed `CalendarEvent` views stay read-only, as D-0018
  requires; nothing is written back.
- Cancelled VEVENTs are hidden. All-day events sort before timed events; timed events sort
  by their written wall time, then summary. A malformed resource or VEVENT becomes a
  warning and does not hide its siblings; a missing folder is not an error.
- The content pane switches between the note and a six-week Monday-first month grid or
  seven day columns. Only the DTSTART date is used: recurrence is shown with `↻` but not
  expanded, and multi-day events appear on their start date. Civil dates and wall times
  are shown as written in the `.ics`; viewer-zone conversion is deferred.
- `calendar::ToggleCalendar` defaults to `ctrl-shift-c` and is keymap-configurable. The
  command palette lists "Toggle calendar". While the calendar is open, arrows navigate,
  `pageup`/`pagedown` move a month or week, `t` returns to today, `m`/`w` switch the view,
  and `r` reloads the collection.

## Consequences

The first calendar surface is read-only and cannot damage a vault. The fixed folder and
single collection are the smallest shape that renders real `.ics` files; multiple
calendars, `displayname`/`color`, a configurable path, recurrence expansion, multi-day
spans, a time-of-day week grid and zone conversion are later tasks. The event editor will
reuse the same store and can decide whether saving creates the folder. Loading happens off
the UI thread on open, and `r` covers external `.ics` edits until the watcher learns
calendar files.
