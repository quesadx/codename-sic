# D-0054: Repeat and reminder in the event form

- Status: accepted
- Date: 2026-12-14
- Task: M27-001

## Context

D-0022 kept recurrence and alarms out of the event form. The views now expand series
and the reminder thread fires display alarms for timed and recurring events (D-0023,
M18-005), but only the capture prompt could start a (weekly) series and nothing in the
UI could create a reminder.

## Decision

- The form gains two menus. Repeat writes a plain `RRULE:FREQ=DAILY|WEEKLY|MONTHLY|YEARLY`
  or removes the rule. Reminder writes one `VALARM` (`ACTION:DISPLAY`, a negative
  start-relative `TRIGGER`, the summary as `DESCRIPTION`) or removes the event's alarms.
- A menu the user did not touch writes nothing, so a series with `INTERVAL`/`BYDAY` and
  alarms from other apps survive any edit byte-for-byte. The menus show such values as
  `Every week` (its `FREQ`) or `Custom`. Picking a value replaces the whole rule or every
  alarm of that event.
- Changing the rule keeps `EXDATE`s; they only ever remove occurrences.
- A new reminder on an all-day event is refused, since all-day alarms do not fire yet.
- Time and End accept `14:00`, `9:30`, `9`, `2pm` and `2:30 pm` (`app_core::capture::parse_clock`).
- Clearing an End the form showed removes `DTEND`; an end the form could not show
  (multi-day, `DURATION`) is still kept when End is empty.

## Consequences

Students can make a repeating class with a reminder without the capture syntax. Repeat
intervals, weekday sets, end dates and editing one occurrence remain capture-only or
out of scope, and are named in M27-001.
