---
id: M61-016
title: CPU in use, typing, scrolling, a big note
phase: M61
status: todo
depends_on: [M61-001]
branch: ""
---

## Goal

Part 2 of [M61-001](M61-001-start-and-cpu.md), moved here: the lightest CPU while you use the
app. Budgets are against Run 23's baseline (`scripts/compare.sh 5`).

## Context

Run 23 measured, on a 5,000-note vault with a 200 KB and a 1 MB note: 1,000 typed characters in
the 200 KB note cost 4,040 ms of CPU (about 4 ms per character, 6,968 context switches); moving
the caret down 300 lines cost 1,610 ms; opening the 1 MB note kept repainting for the whole 3 s
watch (find out what repaints); a search of 5,000 notes cost 80 ms of CPU. Idle is under 0.1% of a
core with 6 wake-ups a second (the `blocking` pool threads, 4 of the 6, and the notify debouncer,
2; PERFORMANCE.md Run 24).

## Scope

In:

- Profile the typing path in a 200 KB note (CPU time, not frame time) and remove the largest
  cost; the headless `typing_frame_cost` test and `scripts/compare.sh` are the instruments.
- What keeps the screen changing after the 1 MB note opens.
- Caret movement, a tab switch, saving with the watcher on, ten minutes of the Garden open
  (shared with M61-006), the reminder timer.
- Wake-ups: the `blocking` threads' 500 ms re-wait is in the `blocking` crate (no change
  without a pin or patch decision); the debouncer tick is ours.
- A PERFORMANCE.md run with the scenario table; the README table gains the measured CPU rows.

Out: start time (M61-015), memory (M61-009).

## Acceptance criteria

- [ ] Per scenario, before and after CPU time and wake-ups (median of 5).
- [ ] Each budget is met or the log says what was tried and why not.
- [ ] `./scripts/check.sh` passes.

## Log

## Result
