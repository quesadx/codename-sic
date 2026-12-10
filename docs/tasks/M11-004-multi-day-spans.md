---
id: M11-004
title: Multi-day event spans
phase: M11
status: todo
depends_on: [M11-003]
branch:
---

## Goal

Render an event on every day it covers. `CalendarItem` stores the start and the last
covered date; `events_on(date)` becomes a range check. All-day `DTEND` is exclusive,
timed events exclude an end exactly at midnight, `EventEnd::Duration` resolves from the
start, and an event with no end covers one day.

## Context

- The plan is [plans/markdown-first.md](../plans/markdown-first.md), step 4; D-0039
  amends D-0021.
- The off-by-one on the all-day exclusive end is the main risk.
- A recurring multi-day event renders its stored occurrence's span with `↻` on the start
  day; no occurrence is generated.

## Scope

In: `app-ui/src/calendar_view.rs`, `app-ui/src/shell/{calendar,rows,tests}.rs`, this task
file.

Out: recurrence expansion (`RRULE` + `EXDATE`), weekly recurring series, event
categories.

## Acceptance criteria

- [ ] `CalendarItem` stores `start` and `last`; `events_on(date)` includes every covered
      day and nothing outside it.
- [ ] All-day `DTSTART=25` / `DTEND=27` covers 25–26.
- [ ] A timed event through the next day covers both dates; an end exactly at midnight
      does not cover the end date.
- [ ] An open-ended event covers one day; a `DURATION` across days covers every day.
- [ ] A recurring multi-day event shows its stored span with `↻` on the start day only.
- [ ] Month, week and Day list agree on the covered days; continuation days read
      `↳ title` (muted in the grids).
- [ ] Tests cover every boundary above; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

## Result
