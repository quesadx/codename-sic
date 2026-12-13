---
id: M18-002
title: Weekly timetable from the capture prompt
phase: M18
status: doing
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

- [ ] The example line writes one event with `RRULE:FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=...`
      starting on the first matching day.
- [ ] The preview says `Event` and names the weekdays and end date.
- [ ] Without a time the line is a task, tokens stay in the title.
- [ ] Proptest/unit tests for the tokens; `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
