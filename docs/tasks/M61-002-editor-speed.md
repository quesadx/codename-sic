---
id: M61-002
title: Editor: open, typing, scroll, Live Preview, find
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

Make this part of ksic as fast as it can be, measured, not guessed: Opening a note, one typed character, scrolling and Live Preview repaint in notes from 20 KB to several MB, and `ctrl-f` over a large note.

## Context

Runs 10 to 13, M51-001, M51-002, M52-001 to M52-003, `vendor/zorite-editor/PATCH.md`. Today a 1 MB note is 7.7 ms steady and 35 ms per keystroke.

## Scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget: at least as good as the best competitor measured in M59-001 for that metric, or a stated reason it cannot be.
- Optimise, one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run (and the README table if a headline moves).
- Profile the 1 MB and 10 MB cases (parse, shaping, layout, paint) and the Live Preview providers. Targets are keystroke and open time, then the memory per row. Any change to the vendored editor updates its `PATCH.md`.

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
