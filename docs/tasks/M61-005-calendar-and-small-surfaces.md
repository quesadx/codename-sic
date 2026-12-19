---
id: M61-005
title: Calendar, reminders and every remaining small surface
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

The calendar and reminders, then Home, the math form, dialogs, settings and the theme picker. ULTRA, not tuning (see AGENTS.md "Main focus"): each part below is measured before
and after and held to a budget.

## How to run this task

One session, parts in the order below. Each part is finished (measured, optimised or
ruled out with its numbers) before the next starts. A part that runs long is not a reason
to hold the merge: record where it stopped and file the rest as a new `todo` task. If a
budget cannot be met in the current stack, measure a prototype and write a `proposed` ADR
for the user's sign-off instead of closing it.

## Parts

### 1. Calendar: grids, recurrence, ICS import and reminders (was M61-005)

Month and week grids with many events, expansion of recurring events (up to 1,000 occurrences a file), loading and importing large `.ics` collections, and the reminder timer.

**Context.** `app-calendar`, `calendar_view.rs`, `shell/calendar.rs`, `reminders.rs`; M18-001, M18-005. Recurrence needs `proptest` kept green.

**Work.**

- Build a fixture of thousands of events and many recurring series; measure load, expand and frame time; cache expansions per visible range. Keep every iCalendar property preserved.

### 2. Remaining surfaces: Home, math, dialogs, settings and themes (was M61-010)

Every surface not covered above: Home, the math form and gallery (`ratex`), dialogs and the date picker, the welcome guide, settings and keymap load, and the theme picker.

**Context.** M33, M36, M55-001, M56-001, `docs/DESIGN.md` state table. Each has to open without a visible frame drop.

**Work.**

- A one-line measurement per surface (open and first interaction) in a table; fix any over a frame (16.7 ms at 60 Hz) and record the rest as within budget.

## Common scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget per metric: beat today's number by a stated margin, or give the reason it cannot be (no competitor benchmarks, M59-001).
- Optimise one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run per part (and the README table if a headline moves).

Out: Features, behaviour, data formats and the non-negotiables do not change: no `unsafe`, atomic writes, `app_core::fs` only, wasm-safe paths, no new dependency without a reason, no pin or vendored-crate change without its decision record and `PATCH.md`.

## Acceptance criteria

- [ ] For every part: before and after numbers in a PERFORMANCE.md run (host, versions, median of 5).
- [ ] Every metric meets its budget, or the log says what was tried and why no more is possible (or points at the `proposed` ADR).
- [ ] No other surface regresses beyond noise; start, idle `RssAnon`, idle CPU and wake-ups are re-checked.
- [ ] Unfinished or newly found slow cases each have their own `todo` task.
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

## Log

## Result
