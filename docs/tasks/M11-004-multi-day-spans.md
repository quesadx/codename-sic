---
id: M11-004
title: Multi-day event spans
phase: M11
status: done
depends_on: [M11-003]
branch: task/M11-004-multi-day-spans
---

## Goal

Render an event on every day it covers. `CalendarItem` stores the start and the last
covered date; `events_on(date)` becomes a range check. All-day `DTEND` is exclusive,
timed events exclude an end exactly at midnight, `EventEnd::Duration` resolves from the
start, and an event with no end covers one day.

## Context

- The plan is [plans/markdown-first.md](../archive/plans/markdown-first.md), step 4; D-0039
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

- [x] `CalendarItem` stores `start` and `last`; `events_on(date)` includes every covered
      day and nothing outside it.
- [x] All-day `DTSTART=25` / `DTEND=27` covers 25–26.
- [x] A timed event through the next day covers both dates; an end exactly at midnight
      does not cover the end date.
- [x] An open-ended event covers one day; a `DURATION` across days covers every day.
- [x] A recurring multi-day event shows its stored span with `↻` on the start day only.
- [x] Month, week and Day list agree on the covered days; continuation days read
      `↳ title` (muted in the grids).
- [x] Tests cover every boundary above; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M11-004-multi-day-spans`. `CalendarItem` now carries
  `start` and `last`; `events_on` is an inclusive range check and the sort uses `start`.
- 2026-12-10 agent: `last_day` treats all-day `DTEND` as exclusive, subtracts a timed end
  exactly at midnight, resolves `DURATION` from the start and clamps to the start when an
  end is empty or before it.
- 2026-12-10 agent: grid labels use `text_on` (start: time + `↻` + title, later days:
  `↳ title` muted); the Day list uses `day_text_on` (full title on every covered day,
  time only on the start day).
- 2026-12-10 agent: unit tests cover the exclusive all-day end, a timed cross-day span,
  the midnight end, no end, timed and all-day durations, and a recurring stored span.
  The UI test checks the month grid, the Day list on both days, the exclusive end day and
  the week grid. app-ui has 225 tests.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. A multi-day event renders on every day its stored occurrence covers. `CalendarItem`
keeps the start and last day, so the range check is one comparison, and the boundaries are
explicit: all-day `DTEND` exclusive, a timed end at midnight excluded, durations resolved
from the start, no end meaning one day. The start day keeps the time and `↻`; continuation
days read `↳ title` in the grids and the full title in the Day list. Recurrence is still
marked, never expanded. Verification: 225 app-ui tests and the full check pass.
