---
id: M61-011
title: Web build size and load, then budgets and the regression gate
phase: M61
status: todo
depends_on: [M59-001, M61-001, M61-002, M61-005, M61-006, M61-009]
branch: ""
---

## Goal

The web bundle, then lock every number won so far behind a budget and a script that fails on regression. Runs last. ULTRA, not tuning (see AGENTS.md "Main focus"): each part below is measured before
and after and held to a budget.

## How to run this task

One session, parts in the order below. Each part is finished (measured, optimised or
ruled out with its numbers) before the next starts. A part that runs long is not a reason
to hold the merge: record where it stopped and file the rest as a new `todo` task. If a
budget cannot be met in the current stack, measure a prototype and write a `proposed` ADR
for the user's sign-off instead of closing it.

## Parts

### 1. Web build: bundle size and first load (was M61-011)

Download size, time to first frame in a browser, memory and frame time of the wasm build (the release bundle is 36 MB today).

**Context.** M34-004, M34-008, `scripts/build-web.sh`, D-0058 (seam and entry only; D-0072 withdrew Nextcloud). Measure on a cold cache and a warm one.

**Work.**

- Break the bundle down by crate and asset (wasm, fonts, theme data, sample vault); try `wasm-opt`, size profiles, splitting and compression; measure in Chromium and Firefox. No toolchain or pin change without an ADR.

### 2. Performance budgets and a regression gate (was M61-012)

The numbers won in M61 stay won: each headline metric has a written budget, and a script
fails when a change breaks it.

**Context.** `scripts/perf.sh`, `scripts/check.sh`, `docs/PERFORMANCE.md`, the budgets set in the other M61 tasks.

**Work.**

- `docs/PERFORMANCE.md` gains a Budgets table: metric, budget, how measured, current value.
- A script that runs the cheap, stable probes (headless frame and keystroke times, data
  benchmarks, wasm bundle size) and fails over budget with a margin for noise; wired into
  `check.sh` only for checks that are stable on a shared runner, the rest documented as a
  manual pre-release step.
- The release task template asks for the budgets to be re-measured.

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
