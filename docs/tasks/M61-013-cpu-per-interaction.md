---
id: M61-013
title: CPU: the lightest app while you use it
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

ksic uses the least CPU of its class, idle and in use: CPU time (not only frame time) for
typing, scrolling, switching tabs, searching, indexing a changed file, Garden wind, the
reminder timer and the file watcher, and the wake-ups they cause.

## Context

M61-001 covers idle and start. This task covers everything after start. Idle today is
under 0.1% of a core with 6 wake-ups a second (README Performance table, Run 14, Run 22);
M53-001 and M37-011 (1.9% of a core on a windy Garden day, now in M61-006) are the
reference. Battery use follows CPU time and wake-ups, so both are reported.

## Scope

In:

- Fixed scripted scenarios (type 1,000 characters, scroll a long note, switch 20 tabs,
  search, save a note with the watcher on, 10 minutes with the Garden open) and the
  harness from [M59-001](M59-001-head-to-head-performance.md) measuring CPU time per
  scenario with `/proc/<pid>/stat` ticks and wake-ups, ksic and the competitors.
- Remove the largest costs found: repaints that do not change pixels, work done per
  frame that could be cached, timers that could be events, background threads that spin.
- A PERFORMANCE.md run with the scenario table; the README table gains the CPU rows that
  were measured.

Out: features, behaviour and data formats; the non-negotiables (no `unsafe`, atomic writes,
`app_core::fs` only, wasm-safe paths, no new dependency or pin change without a reason and its record).

## Acceptance criteria

- [ ] A CPU-time table per scenario, ksic and each competitor measured in M59-001.
- [ ] Every scenario meets its budget (at least as low as the best competitor) or the log says why not.
- [ ] Idle CPU and wake-ups do not regress.
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

## Log

## Result
