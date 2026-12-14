---
id: M29-002
title: Calendar time zones, location and notes
phase: M29
status: done
depends_on: []
branch: "task/M29-002-calendar-zones-fields"
---

## Goal

Imported calendars show at the right local time, and an event can carry a location and
notes that the form edits and the Day panel shows.

## Context

D-0021 (zones deferred), D-0018 (targeted edits), D-0054. `app-ui/src/calendar_view.rs`
shows UTC and `TZID` times as written; `app-ui/src/reminders.rs` already resolves the real
instant, so the grid and the reminder disagree. `CalendarEvent` already decodes
`LOCATION` and `DESCRIPTION`; nothing shows them. Release audit 2026-12-14.

## Scope

In:

- Grid, week, Day panel and form show UTC and `TZID` events in the system time zone;
  floating and all-day events stay as written. Saving writes the start/end back in the
  event's own zone, so an untouched time stays byte-identical.
- Event form: Location (one line) and Notes (multi-line) fields; empty clears them,
  untouched keeps them.
- The Day panel row shows the location beside the time.

Out: a zone picker, per-event zone editing, attendees, URL.

## Acceptance criteria

- [x] `DTSTART:20261214T150000Z` shows at the local wall time in the grid and form, and
      saving the untouched form keeps `T150000Z`.
- [x] Location and Notes round-trip through the form and show in the Day panel.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-calendar -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; an earlier session's uncommitted `app-calendar` work
  (viewer conversion, LOCATION/DESCRIPTION setters) was carried onto current `main` and
  merged with M29-001's EXDATE shift and overnight end.
- 2026-12-14: `EventZone::to_viewer`/`from_viewer`, `EventTime`/`EventEnd::to_viewer`;
  `update_event` takes the viewer zone and keeps a stored time the user did not change
  (D-0055). `calendar_view::collect` shows starts, ends and series occurrences on the
  system clock and keeps the stored occurrence for "Skip this one". The form shows the
  converted time and has Location (one line) and Notes (multi-line `Textarea`; Enter
  breaks the line, Ctrl+Enter saves); the Day row shows the location before the
  categories.
- 2026-12-14: tests: `utc_times_edit_on_the_viewers_clock_and_survive_untouched`,
  `location_and_notes_round_trip_and_clear` (app-calendar);
  `utc_events_show_local_and_location_and_notes_round_trip` (app-ui). The app-ui and
  app-calendar suites also pass with `TZ=Asia/Tokyo`, where the event crosses midnight.
  No Xephyr walk (skipped; covered by the UI test).

## Result

Done. Imported UTC and `TZID` events show and edit at the local wall time and an
untouched save keeps them byte-identical; events carry a location and notes that the
form edits and the Day panel shows. D-0055 records the rule. Follow-ups: none filed
(a zone picker is out of scope).
