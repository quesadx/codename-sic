---
id: M29-002
title: Calendar time zones, location and notes
phase: M29
status: todo
depends_on: []
branch: ""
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

- [ ] `DTSTART:20261214T150000Z` shows at the local wall time in the grid and form, and
      saving the untouched form keeps `T150000Z`.
- [ ] Location and Notes round-trip through the form and show in the Day panel.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-calendar -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

## Result
