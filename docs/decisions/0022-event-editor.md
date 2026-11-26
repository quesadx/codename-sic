# D-0022: Calendar event editor

- Status: accepted
- Date: 2026-11-26
- Task: M4-005

## Context

D-0021 shipped read-only month/week views over `<vault>/calendar`. M4 needs to create and
change local events, and D-0018 requires an edit to mutate the parsed component instead of
rebuilding the file, so RRULE, EXDATE, VALARM, VTIMEZONE and vendor properties survive.
D-0020 already provides `create_calendar`, `update_calendar` and `delete_calendar` with
atomic writes and a hash check.

## Decision

- The editor shape is `EventFields { summary, date, time }`; an absent time means an
  all-day event. End times, durations, recurrence, alarms, locations and descriptions are
  not editable in this task.
- `CalendarFile::from_event` creates a one-VEVENT calendar for a new event. The caller owns
  the UID; `app-ui` derives `<nanoseconds>-<pid>@sic` and uses `<uid>.ics` as the resource
  name. `CalendarStore::create` creates `<vault>/calendar` on the first successful save;
  merely viewing still never creates it.
- `CalendarFile::update_event` finds the VEVENT by UID and replaces SUMMARY and DTSTART,
  refreshes DTSTAMP and increments SEQUENCE when present. Unknown properties and nested
  components stay untouched. A same-kind start move shifts DTEND by the same delta; a
  DURATION needs no rewrite because it follows the start. A change between all-day and
  timed drops DTEND and DURATION. Timed edits keep the event's zone; a date-to-timed edit
  and new timed events are floating. An unknown UID or empty UID is an error.
- The editor is a modal overlay in `app-ui`: title, date (`YYYY-MM-DD`) and time (`HH:MM`,
  empty for all-day), with Save, Delete (existing events only) and Cancel. Enter saves and
  Escape cancels; validation and store errors stay in the overlay and write nothing.
  Delete uses the hash from the read that opened the editor, so a stale file is refused.
- Keyboard: `n` starts an event on the selected day, `enter` edits the first event on that
  day, and clicking an event pill edits that event. Opening the editor does not touch the
  note buffer.

## Consequences

Events are real vdir files and remain editable by other tools; editing one property never
rewrites rules or alarms. The store's one-writer assumption carries over, and a conflicting
save surfaces as an error rather than a second file. End times, duration fields, recurrence
editing, attendees, reminders, multi-calendar choice and CalDAV remain later tasks; the
fixed collection and the floating new-event times are the smallest shape that works.
Moving an event's start is refused when the resource carries EXDATE/RDATE or more than one
VEVENT shares the UID, so a recurrence exception cannot silently become an orphan.
