# D-0018: Calendar event model and iCalendar boundary

- Status: accepted
- Date: 2026-11-25
- Task: M4-001

## Context

M4 needs local vdir calendars, month/week views, an event editor, ICS import/export and
CalDAV sync. All of them need one parse/generate path for iCalendar, and none of them may
drop data the first version does not understand: RRULE, EXDATE, VALARM, VTIMEZONE and
vendor properties must survive a load and save untouched.

Stack §6 selects `calcard` for iCalendar and `jiff` app-wide, with `chrono` isolated to the
calendar boundary. `.ics` files are the source of truth, like Markdown notes; a save must
not be a re-serialization of a lossy model.

## Decision

Add `app-calendar` as a workspace crate with:

- `calcard =0.3.14`, `default-features = false` so the `jmap` feature does not pull
  JSCalendar/serde/uuid. The exact pin is deliberate: the crate is pre-1.0 and the model
  reads its parsed component structs directly.
- `jiff` 1 in the public API. `calcard`'s `chrono`/`chrono-tz` types stay behind this
  crate; no caller sees them. `chrono-tz` adds one unmaintained advisory warning, allowed
  by the D-0002 policy and already named as risk 19 in stack §6.
- `thiserror` 2 for errors.

`CalendarFile` owns the parsed `calcard::icalendar::ICalendar` and serializes that same
structure. `events()` decodes a read-only `CalendarEvent` view per VEVENT: UID, summary,
description, location, status, DTSTART, DTEND/DURATION or no end, RECURRENCE-ID and RRULE
presence. The typed view is derived on read and is never written back, so unmodelled
properties and nested components cannot be lost by a save. The event editor will add
targeted mutations to the parsed component instead of rebuilding the file.

Times are `jiff::civil::Date`, `jiff::civil::DateTime` plus `EventZone` (`Utc`, `Floating`
or a named IANA zone). `EventTime::to_zoned` resolves UTC and named zones; floating times
and all-day dates have no single instant and return `None`. Unknown zones error only when
resolved, so a file with a custom timezone stays readable. Numeric UTC offsets are not
valid in RFC 5545 DATE-TIME values and are rejected. DTEND must match DTSTART's value type;
a negative VEVENT DURATION is rejected.

A malformed event reports `Error::Event { index, reason }` while other events keep
parsing; a malformed stream fails `CalendarFile::parse` with the parser's reason.

## Consequences

The first calendar crate is read-only: no vdir paths, occurrence expansion, editor writes,
reminders or network. M4-002 and later consume this API and add mutation or expansion next
to it. Because typed fields are a view, a caller that needs to change an event must add a
method that edits the matching `ICalendarEntry`; a convenience constructor that rebuilds a
VEVENT would silently drop unknown properties and is not provided.

`calcard` is pinned exactly until an upgrade task revalidates the component structs,
`PartialDateTime` semantics and the constants used by the typed view. Recurrence expansion
and custom VTIMEZONE resolution are deferred with the month/week views; the raw
components are already preserved for them.
