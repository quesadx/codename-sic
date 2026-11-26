---
id: M4-005
title: Calendar event editor
phase: M4
status: done
depends_on: [M4-004]
branch: task/M4-005-event-editor
---

## Goal

Create, edit and delete local vdir events from the calendar view. A new event is written
as its own `.ics` resource; an edit mutates the matching VEVENT in its parsed file so
RRULE, EXDATE, VALARM, VTIMEZONE and `X-` properties survive (D-0018, D-0020). The typed
`CalendarEvent` view stays read-only.

## Context

- Stack §6 (vdir layout, iCalendar round-trip, no data loss), §13 (`app-ui` is the only
  crate with GPUI; `app-calendar` owns vdir).
- PRODUCT: local vdir `.ics` calendars, month/week views, keyboard first.
- D-0018 (targeted mutations, not a rebuilt file), D-0020 (store create/update/delete with
  hashes), D-0021 (fixed `<vault>/calendar`).
- M4-004 delivered the read-only views and `calendar_view::load`; M4-003 delivered
  `CalendarStore::{create,update,delete}_calendar`.

## Scope

In:

- `app-calendar`: `EventFields { summary, date, time }` (no time means all-day).
  `CalendarFile::from_event` builds a new one-VEVENT calendar with UID, DTSTAMP, SUMMARY
  and DTSTART; `CalendarFile::update_event` mutates the matching VEVENT in place: SUMMARY
  and DTSTART are replaced, DTSTAMP is refreshed and SEQUENCE incremented when present.
  A start move shifts DTEND by the same delta; a Duration end is kept. A change between
  all-day and timed drops DTEND/DURATION. An unknown UID or an empty UID is an error.
  Timed edits keep the event's zone; new timed events are floating; a date→timed edit
  becomes floating.
- `app-ui/src/calendar_view.rs`: items carry the resource name and UID so the view can
  address one event; a helper formats an item's editable title/date/time.
- Shell: `n` starts a new event on the selected day, `enter` edits the selected day's
  first event, clicking an event pill edits that event. The editor overlay has title, date
  (`YYYY-MM-DD`) and time (`HH:MM`, empty means all-day) inputs, with Save, Delete (only
  for an existing event) and Cancel. Enter saves, Escape cancels; a validation or store
  error stays in the overlay. A missing `calendar/` folder is created on the first
  successful save; viewing still never creates it.
- Tests: creation (all-day and timed), edit preserves unmodelled data and shifts the end,
  kind change drops the end, unknown UID, store conflict surfaced; `#[gpui_kit::test]`
  covers create, edit title, delete and the missing-folder create path.
- D-0022 records the editor limits (no end-time field, no recurrence editing, floating
  new times, folder created on save).

Out:

- End times, durations, recurrence rules, alarms, locations, descriptions and multiple
  calendars in the form.
- Drag/drop, event selection lists, conflict copies, ICS import/export, CalDAV and file
  watching.

## Acceptance criteria

- [x] `n` creates a new event on the selected day from the overlay; `calendar/` appears on
      the first save and the event renders in month and week views.
- [x] Clicking an event pill, or `enter` on a selected day with events, opens that event;
      saving rewrites its summary/start and keeps unrelated properties in the file.
- [x] Invalid date or time text, a non-existent event and a stale file show an error in
      the overlay and write nothing; Cancel leaves the file untouched.
- [x] Delete removes the selected event's resource only after the hash check.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Record the overlay interactions, edited file shapes and any X11 evidence in the log.

## Log

- 2026-11-26 agent: cut from the M4-004 follow-up as the event editor task; started on
  branch `task/M4-005-event-editor`.
- 2026-11-26 agent: added `app-calendar/src/event.rs`. `EventFields` is summary, date and
  optional time; a blank time is all-day. `from_event` writes a one-VEVENT calendar;
  `update_event` finds the VEVENT by UID, replaces SUMMARY/DTSTART, refreshes DTSTAMP,
  increments SEQUENCE when present, shifts DTEND by a same-kind start delta, keeps a
  DURATION and drops DTEND/DURATION when the start changes between all-day and timed.
  Other components and properties are untouched. Date and timestamp builders moved to
  `lib.rs` so the VEVENT and VTODO paths share them.
- 2026-11-26 agent: `calendar_view::CalendarItem` now carries the resource name and UID.
  `app-ui` adds a modal editor: title, date, time, Save/Delete/Cancel, error line. `n`
  creates on the selected day, `enter` edits the first event on it, clicking a pill edits
  that event. Enter saves from the focused input; Escape and Cancel close without writing;
  errors keep the overlay open. A missing collection is created by `CalendarStore::create`
  on the first successful save, never by viewing. D-0022 records the limits.
- 2026-11-26 agent: `cargo test -p app-calendar` passes 31/31 with 6 new event tests
  (create all-day/timed, edit preserving RRULE/X-prop/VALARM and shifting DTEND, kind
  change dropping DTEND, timed-to-all-day dropping DURATION, DURATION kept, unknown and
  empty UID). `cargo test -p app-ui` passes 54/54 with 2 new `#[gpui_kit::test]` cases
  (create/edit/delete round-trip and validation plus missing-folder creation), including
  Escape cancel and the note buffer staying untouched.
- 2026-11-26 agent: X11 evidence (`env -u WAYLAND_DISPLAY`) against
  `/tmp/opencode/m4-005-vault`. `ctrl-shift-c` showed November 2026 with `09:00 Morning
  standup` on the 25th and `Release day` on the 26th; `n` opened `New event` with the
  selected date, typing `Design review` and Enter created
  `calendar/1795665583498960479-2536292@sic.ics` (`DTSTART;VALUE=DATE:20261125`), which
  appeared on the 25th; Enter opened `Edit event` for it and a rename saved as
  `Design review v2` with the UID preserved. Screenshots:
  `/tmp/opencode/m4-005-ours-calendar4.png`, `/tmp/opencode/m4-005-ours-editor.png`,
  `/tmp/opencode/m4-005-ours-created.png`, `/tmp/opencode/m4-005-ours-edit-keyboard.png`,
  `/tmp/opencode/m4-005-ours-edited.png`. Synthetic pointer clicks were unreliable under
  this X11 run; pill clicks, delete and the stale path are covered by the tests.

## Result

Events can now be created, renamed/moved and deleted from the calendar. New resources are
one-VEVENT `.ics` files named from a timestamp UID; `<vault>/calendar` is created on the
first save. Edits patch the parsed VEVENT, so recurrence rules, alarms, timezones and
unknown properties survive; DTEND follows a moved start and is dropped only when the
value type changes. The modal keeps keyboard focus, validates title/date/time, surfaces
store conflicts and never writes on Cancel. Deleting uses the hash from the read that
opened the editor.

Follow-ups: end-time and duration fields, recurrence and alarm editing, location and
description, multiple collections, reminders, ICS import/export and CalDAV remain later
tasks. Clicking a day cell can open the event under the pointer, and a pointer click on a
non-focusable calendar cell may leave keyboard navigation unfocused until the window or
shell regains focus; both are inherited pointer-focus behaviour rather than this task's
scope.
