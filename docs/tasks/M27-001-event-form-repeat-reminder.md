---
id: M27-001
title: Event form repeat, reminder and forgiving times
phase: M27
status: done
depends_on: []
branch: "task/M27-001-event-form-repeat-reminder"
---

## Goal

Make the calendar's event form a complete event editor for release: an event can be
set to repeat and to remind from the form, times are typed the way people say them, and
a cleared end stays cleared.

## Context

D-0022 (event editor), D-0023 (reminders), M18-005 (recurring reminders), D-0051
(events stay `.ics`). The reminder thread already fires `VALARM` display alarms for timed
and recurring events, and the views expand `RRULE` series, but only the capture prompt
could create a series (weekly) and nothing in the UI could create an alarm. The
`EventFields.end` shortcut left a stored end impossible to clear.

## Scope

In:

- `app-calendar`: `Frequency`, `CalendarEvent.repeat`, `CalendarFile::set_repeat`,
  `set_reminder` and `clear_end`, all editing the parsed component (D-0018).
- Event form: a Repeat menu (Does not repeat, every day/week/month/year) and a Reminder
  menu (none, at start, 5/10/15/30 min, 1 hour, 1 day before). An unchanged choice
  leaves the file's rule and alarms untouched; alarms the menu cannot name show as
  `Custom`.
- Time and End accept `9`, `9:30`, `2pm`, `2:30 pm` as well as `14:00`.
- Clearing End on an event that had one removes it.

Out (named, not built): end dates for multi-day events in the form, location and
description fields, editing one occurrence of a series, intervals and weekday sets in
the Repeat menu (the capture prompt still writes weekday series).

## Acceptance

- [x] A new event saved with Repeat and Reminder writes `RRULE:FREQ=…` and one display
      `VALARM`; reopening the form shows both choices.
- [x] Changing Repeat to "Does not repeat" removes the rule; Reminder "None" removes the
      alarms; an untouched form keeps foreign alarms and rules byte-for-byte.
- [x] A reminder on an all-day event is refused with a message (all-day alarms do not
      fire, D-0023).
- [x] `2pm` and `9:30` save as 14:00 and 09:30.
- [x] Clearing End and saving removes DTEND.
- [x] `nix develop -c ./scripts/check.sh` green.

## Verification

`nix develop -c cargo test -p app-calendar -p app-core -p app-ui calendar`,
`nix develop -c ./scripts/check.sh`.

## Log

- 2026-12-14: started.
- 2026-12-14: `app-calendar` `Frequency`, `set_repeat`, `set_reminder`, `clear_end`;
  `app_core::capture::parse_clock`; form menus via `FormChoice` (untouched writes
  nothing). Tests: `repeat_reminder_and_end_round_trip_and_clear`,
  `form_clocks_read_the_ways_people_type_them`,
  `calendar_editor_sets_and_clears_repeat_reminder_and_end`,
  `an_untouched_form_keeps_foreign_alarms_and_rules`.
- 2026-12-14: Xephyr walk (1440x900): New event shows Repeat and Reminder beside each
  other under Date/Time; both menus open over the form with the current choice
  checked. Typed `Study group`, `2pm`, picked Every week and 15 min before, Save: the
  file holds `DTSTART:…T140000`, `RRULE:FREQ=WEEKLY` and a `TRIGGER:-PT15M` display
  alarm; the month grid shows `14:00 ↻ Study group` on every Monday. Desktop
  notification delivery was not observed (Xephyr has no notification daemon).
- 2026-12-14: `nix develop -c ./scripts/check.sh` green.

## Result

Done. The event form sets a repeat (daily to yearly) and a reminder (at start to 1 day
before), reads `9`, `9:30`, `2pm`, `2:30 pm`, and clearing a shown End removes it.
Untouched menus never rewrite a file's rule or alarms (D-0054). Follow-ups, not filed:
multi-day end dates and location/description fields in the form, editing one occurrence
of a series, intervals and weekday sets in the Repeat menu.
