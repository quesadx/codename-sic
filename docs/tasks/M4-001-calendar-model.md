---
id: M4-001
title: Calendar event model and iCalendar round-trip
phase: M4
status: done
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

- [x] `app-calendar` parses a VCALENDAR containing UTC, TZID, floating and all-day VEVENTs
      into typed events with the expected jiff dates, wall times and zones.
- [x] DTEND, DURATION and an absent end are distinguished; RRULE presence and
      RECURRENCE-ID are exposed.
- [x] Parsing then serializing keeps components and properties the model does not decode
      (VALARM, RRULE, EXDATE, VTIMEZONE, X- properties) and the second parse is stable.
- [x] One malformed VEVENT yields an event error while its valid siblings still parse.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-25 agent: added the `app-calendar` crate. `CalendarFile` keeps the parsed
  `calcard` structure and only decodes read-only `CalendarEvent` views, so RRULE, EXDATE,
  VALARM, VTIMEZONE and X- properties are serialized untouched. Events expose UID,
  summary, description, location, status, DTSTART as a `jiff` date or civil date-time with
  UTC/TZID/floating zone, DTEND or DURATION or no end, RECURRENCE-ID and RRULE presence.
  `EventTime::to_zoned` resolves UTC and named zones and returns `None` for all-day and
  floating times. D-0018 records the boundary and the exact `calcard =0.3.14` pin.
- 2026-11-25 agent: `cargo test -p app-calendar` passes 8/8: UTC/Costa Rica/floating/all-day
  parsing and zone resolution, DTEND vs DURATION vs absent end, recurrence and exception
  fields, malformed-event isolation, unknown-zone error on resolution, VTIMEZONE/VALARM/
  RRULE/EXDATE/X- round-trip with a stable second write, and a 64-case proptest for TEXT
  escaping. `cargo clippy -p app-calendar --all-targets --all-features -- -D warnings`
  passes; `cargo fmt --all` applied.
- 2026-11-25 agent: `nix develop -c cargo nextest run --workspace` passes 143 tests
  (1 skipped). `nix develop -c ./scripts/check.sh` passes fmt, clippy, nextest, doctests,
  machete, deny, audit, task board and dependency policy. Audit now reports ten allowed
  unmaintained-crate warnings instead of nine: `chrono-tz` 0.10.4 is the new one, named as
  risk 19 in stack §6 and allowed by D-0002. No new vulnerabilities.

## Result

`app-calendar` is the read-only iCalendar boundary for M4. It parses a VCALENDAR into
typed `jiff`-based events and writes the original parsed components back, so unmodelled
data cannot be lost on a save. Event errors are isolated per VEVENT and only affect that
event; stream errors carry the calcard reason. Chrono types stay inside the crate and out
of the public API.

Follow-ups: VTODO mapping (the M3 leftover) and the vdir store are the next M4 task files;
their files are not cut yet. Occurrence expansion, editor mutation methods, reminders, ICS
import/export and CalDAV remain out of scope (D-0018). Exact-pin `calcard` until an upgrade
task revalidates its structs.
