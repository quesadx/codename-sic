---
id: M18-001
title: Expand recurring events for display
phase: M18
status: doing
depends_on: []
branch: task/M18-001-expand-recurrence
---

## Goal

A weekly lecture shows on every week in the month, week and Day views, not once.

## Context

`docs/plans/student-fit.md` gap 1. `calcard` 0.3.14 already expands RRULE, EXDATE and
RECURRENCE-ID overrides (`ICalendar::expand_dates`), so no `rrule` crate is added.

## Scope

In: `CalendarFile::occurrences` in `app-calendar`; the UI loader emits one item per
occurrence of a recurring event. Edits still open the whole series.
Out: "skip this one" (EXDATE writer and its UI) is split to M18-004; per-instance
overrides; range-bounded expansion.

## Acceptance criteria

- [ ] A weekly event appears on each matching day, with EXDATE days and moved instances
      handled once.
- [ ] A series is capped at 1,000 occurrences per file; the cap is a commented shortcut.
- [ ] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
