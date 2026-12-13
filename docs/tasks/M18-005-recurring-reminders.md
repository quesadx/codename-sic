---
id: M18-005
title: Reminders for every occurrence
phase: M18
status: done
depends_on: [M18-001]
branch: task/M18-005-recurring-reminders
---

## Goal

An alarm on a weekly lecture fires every week, not only for the stored first occurrence.

## Context

`app-ui/src/reminders.rs` reads stored events; M18-001 left it untouched.

## Acceptance criteria

- [x] Reminders use `CalendarFile::occurrences` for recurring events.
- [x] Dedup keys separate occurrences (see Log).

## Log

- 2026-12-13 agent: filed from M18-001.
- 2026-12-13 agent: `reminders::scan` expands recurring events with
  `CalendarFile::occurrences` and calls `collect` once per occurrence. The key stays
  `resource|uid|deadline`: a relative alarm's deadline already differs per occurrence, and
  adding the start would make an absolute trigger repeat at the same instant for every
  occurrence.

## Result

Done. Test: `a_weekly_event_fires_each_week_once_and_not_for_a_skipped_one` (week 1 and 2
fire once, the EXDATE week is silent, the next week fires). The old "recurring is
skipped" assertion was dropped from `absolute_triggers_fire_and_unsupported_events_are_skipped`.
