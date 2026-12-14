---
id: M18-001
title: Expand recurring events for display
phase: M18
status: done
depends_on: []
branch: task/M18-001-expand-recurrence
---

## Goal

A weekly lecture shows on every week in the month, week and Day views, not once.

## Context

`docs/archive/plans/student-fit.md` gap 1. `calcard` 0.3.14 already expands RRULE, EXDATE and
RECURRENCE-ID overrides (`ICalendar::expand_dates`), so no `rrule` crate is added.

## Scope

In: `CalendarFile::occurrences` in `app-calendar`; the UI loader emits one item per
occurrence of a recurring event. Edits still open the whole series.
Out: "skip this one" (EXDATE writer and its UI) is split to M18-004; per-instance
overrides; range-bounded expansion.

## Acceptance criteria

- [x] A weekly event appears on each matching day, with EXDATE days and moved instances
      handled once.
- [x] A series is capped at 1,000 occurrences per file; the cap is a commented shortcut.
- [x] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: `CalendarFile::occurrences` wraps `calcard`'s `expand_dates` (no new
  crate); the loader in `calendar_view.rs` emits one item per occurrence and keeps the
  stored span. The status bar counts stored events, not occurrences. The editor's series
  line now reads "edits apply to every occurrence". Tests: `occurrences_expand_weekly_series...`,
  the month-grid test and the multi-day series test. `./scripts/check.sh` green. No live
  UI run.

## Result

Weekly lectures show on every week in month, week and Day views. Shortcut (commented in
`app-calendar/src/lib.rs`): 1,000 occurrences per file counted from DTSTART, upgrade to
range-bounded expansion when a longer series is real. Reminders still fire for the stored
occurrence only. Follow-ups: M18-004 (skip this one), M18-005 (reminders per occurrence).
