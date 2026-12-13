---
id: M18-004
title: Skip this occurrence of a series
phase: M18
status: done
depends_on: [M18-001]
branch: task/M18-004-skip-occurrence
---

## Goal

A student can cancel one lecture (a holiday) without editing the `.ics` by hand.

## Scope

In: an EXDATE writer in `app-calendar` (byte-preserving like the other edits) and a
"Skip this one" action on a recurring item in the Day list. Out: moving one instance.

## Acceptance criteria

- [x] Skipping writes one EXDATE and the day disappears; the rest of the series stays.
- [x] Round-trips through `calcard` unchanged otherwise.

## Log

- 2026-12-13 agent: split from M18-001 so recurrence display ships first.
- 2026-12-13 agent: `CalendarFile::skip_occurrence(uid, start)` appends one EXDATE in
  DTSTART's own value type and zone; it errors unless `start` is a current occurrence, so
  a repeated skip cannot stack duplicates. The Day list's row menu gains "Skip this one"
  on recurring items.

## Result

Done. Tests: `skipping_one_occurrence_writes_one_exdate_and_nothing_else` (floating-zone,
UTC and all-day series; one added line, occurrence gone, repeat refused) and
`skipping_one_occurrence_removes_that_day_and_keeps_the_series` (UI). No proptest: the
three fixed shapes cover the value types, and nothing else in the file is touched. No
Xephyr walk this round.
