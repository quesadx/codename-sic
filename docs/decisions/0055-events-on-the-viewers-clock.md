# D-0055: Events show and edit on the viewer's clock

- Status: accepted
- Date: 2026-12-14
- Task: M29-002

## Context

D-0021 deferred time zones: the grid, week, Day panel and form showed UTC (`…Z`) and
`TZID` times as written, while the reminder thread resolved the real instant. An
imported event at `15:00Z` showed at 15:00 but rang at the local equivalent.

## Decision

- Views and the event form show UTC and `TZID` times converted to the system time zone
  (`jiff::tz::TimeZone::system()`). Floating times and all-day dates stay as written.
- Saving converts the form's times back into the event's own zone. A time the user left
  alone keeps the stored value, so an untouched UTC or `TZID` time stays byte-identical,
  including across a DST fold or gap.
- "Skip this one" writes the occurrence's start as stored in the file, not as shown.
- A `TZID` that jiff does not know (custom `VTIMEZONE`, Windows names) shows as written.
- No zone picker and no per-event zone editing: new events stay floating.

## Consequences

The grid and reminders agree for imported calendars. A traveller sees imported events
move with the system clock while floating events stay at their written wall time, which
matches how other calendar apps treat floating times.
