---
id: M4-001
title: Calendar event model and iCalendar round-trip
phase: M4
status: doing
depends_on: [M3-005]
branch: task/M4-001-calendar-model
---

## Goal

Introduce `app-calendar`, the boundary between iCalendar and the rest of the app: parse
`.ics` text into typed events with `jiff` times, expose the fields calendar views and the
event editor need, and serialize the parsed calendar without dropping recurrence rules,
exceptions, alarms, timezone definitions or unknown properties. No UI, vdir store or sync
yet; this is the model M4-002…M4-008 build on.

## Context

- Stack §6: `calcard` for iCalendar parse/generate, recurrence and timezones; `jiff`
  app-wide with `chrono` only inside `app-calendar`; vdir stores one `.ics` per event.
- Stack §13: workspace layout; new crates use `app-*` names.
- D-0002 (advisory policy), D-0014 (jiff civil dates), D-0017 (agenda dates).
- M3-005 left VTODO mapping as a follow-up; this crate makes the mapping possible, but
  VTODO is out of scope here.

## Scope

In:

- New workspace crate `app-calendar` with `calcard =0.3.14` (`default-features = false`,
  no `jmap`) and `jiff`; no `chrono` types in its public API.
- `CalendarFile`: parse one VCALENDAR from `&str` and serialize it unchanged; non-calendar
  input returns a contextual error.
- `CalendarFile::events`: typed `CalendarEvent` views of VEVENT components with UID
  (required), summary, description, location, status, start (DATE; DATE-TIME in UTC, a
  named TZID or floating), end (DTEND, DURATION or absent), RECURRENCE-ID and whether an
  RRULE is present. A malformed event returns an error for that index and does not hide
  its valid siblings.
- jiff conversion: civil date/datetime construction and UTC/TZID date-times to
  `jiff::ZonedDateTime`; floating times and all-day dates report that they have no single
  instant, unknown zones are errors.
- Tests: UTC, named-zone, floating and all-day events; DTEND vs DURATION; recurring and
  exception fields; malformed-event isolation; round-trip preserves VALARM, RRULE,
  EXDATE, VTIMEZONE and X- properties; proptest for TEXT escaping through write/parse.
- D-0018 records the crate boundary, the exact `calcard` pin, preserved data and why typed
  views never regenerate the file.

Out:

- Recurrence expansion into occurrences, month/week views, editor writes and reminders.
- vdir discovery/store, ICS import/export, CalDAV, subscriptions and VTODO mapping.
- VCARD/JSCalendar parsing or multiple calendars per file.

## Acceptance criteria

- [ ] `app-calendar` parses a VCALENDAR containing UTC, TZID, floating and all-day VEVENTs
      into typed events with the expected jiff dates, wall times and zones.
- [ ] DTEND, DURATION and an absent end are distinguished; RRULE presence and
      RECURRENCE-ID are exposed.
- [ ] Parsing then serializing keeps components and properties the model does not decode
      (VALARM, RRULE, EXDATE, VTIMEZONE, X- properties) and the second parse is stable.
- [ ] One malformed VEVENT yields an event error while its valid siblings still parse.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c ./scripts/check.sh
```

Record the parsed fixture shapes, the round-trip properties checked and the proptest
result in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M4 order as the first calendar task; started on
  branch `task/M4-001-calendar-model`.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
