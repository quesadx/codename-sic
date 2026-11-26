---
id: M4-005
title: Calendar event editor
phase: M4
status: doing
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

- [ ] `n` creates a new event on the selected day from the overlay; `calendar/` appears on
      the first save and the event renders in month and week views.
- [ ] Clicking an event pill, or `enter` on a selected day with events, opens that event;
      saving rewrites its summary/start and keeps unrelated properties in the file.
- [ ] Invalid date or time text, a non-existent event and a stale file show an error in
      the overlay and write nothing; Cancel leaves the file untouched.
- [ ] Delete removes the selected event's resource only after the hash check.
- [ ] `./scripts/check.sh` passes.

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

## Result

