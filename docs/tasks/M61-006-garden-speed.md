---
id: M61-006
title: Garden: layout, repaint, wind and arrange
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

Make this part of ksic as fast as it can be, measured, not guessed: Garden open, layout, pan and zoom frame time, wind repaint cost, and Arrange, at 5,000 and 50,000 notes.

## Context

M32-003, M37-012 and `docs/PERFORMANCE.md` Run 18; this task takes over [M37-011](M37-011-garden-canvas-view.md) and [M37-013](M37-013-garden-arrange-relayout.md) (close or fold them in when done).

## Scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget: at least as good as the best competitor measured in M59-001 for that metric, or a stated reason it cannot be.
- Optimise, one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run (and the README table if a headline moves).
- Measure first; M37-011 may close on the 1.9% of a core already measured. Target the shell repaint on windy days, the layout step in Arrange, and the memory of the world.

Out: Features, behaviour, data formats and the non-negotiables do not change: no `unsafe`, atomic writes, `app_core::fs` only, wasm-safe paths, no new dependency without a reason, no pin or vendored-crate change without its decision record and `PATCH.md`.

## Acceptance criteria

- [ ] Before and after numbers for every metric above, in a PERFORMANCE.md run with the host, versions and method.
- [ ] Each metric meets its budget, or the log says what was tried and why no more is possible.
- [ ] No other surface regresses beyond noise (the idle and start numbers are re-checked).
- [ ] New slow cases found on the way have their own `todo` task.
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

Plus the probes this task adds, kept in the tree only if they are cheap and stable.

## Log

## Result
