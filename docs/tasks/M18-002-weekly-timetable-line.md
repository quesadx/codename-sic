---
id: M18-002
title: Weekly timetable from the capture prompt
phase: M18
status: done
depends_on: [M18-001]
branch: task/M18-002-weekly-timetable-line
---

## Goal

`Algorithms mon,wed 10:00-11:30 until 2027-05-30` in the capture prompt writes one
recurring event linked like any other capture.

## Scope

In: a weekday list (`mon,wed`) and `until <YYYY-MM-DD>` tokens in `app-core::capture`; a
weekly RRULE writer in `app-calendar`; the preview line; D-0051 (events stay `.ics`).
A single day plus `until` repeats on that day. A repeat token without a time is not read
(the line stays a task). Out: other frequencies, categories, per-instance edits.

## Acceptance criteria

- [x] The example line writes one event with `RRULE:FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=...`
      starting on the first matching day.
- [x] The preview says `Event` and names the weekdays and end date.
- [x] Without a time the line is a task, tokens stay in the title.
- [x] Proptest/unit tests for the tokens; `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: `capture::parse` reads `mon,wed` and `until YYYY-MM-DD` into
  `Capture.repeat` (re-parsed with repeats off when there is no time, so a task keeps its
  words); `CalendarFile::from_weekly_event` writes the RRULE and moves DTSTART to the
  first listed weekday; the preview adds `weekly Mon, Wed until ...`. Anchoring and
  linking reuse the M15-010 path unchanged. Tests: capture unit tests, the writer test,
  `a_timetable_line_writes_one_weekly_event`. `./scripts/check.sh` green. No live UI run.

## Result

`Algorithms mon,wed 10:00-11:30 until 2027-05-30` writes one linked recurring event.
Shortcuts: weekly only; the RRULE is spliced into the serialized text and re-parsed
rather than built from calcard value types (upgrade if more rule shapes are needed).
