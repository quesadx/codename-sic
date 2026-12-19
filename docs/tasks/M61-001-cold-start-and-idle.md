---
id: M61-001
title: Cold start and idle: first frame, wake-ups, install size
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

Make this part of ksic as fast as it can be, measured, not guessed: Launch to first frame, idle wake-ups and CPU, binary and install size (Nix closure, Flatpak). Idle and in-use memory belong to [M61-009](M61-009-memory-and-gpu.md), which owns the RAM goal; this task must not raise it.

## Context

Headline task: one of the three claims (fastest to open, lightest on RAM, lightest on CPU).
The claim goes in the README only if M59-001 shows a win over every competitor measured.

Runs 14, 20 and 22, `docs/RAM.md`, D-0050, D-0066, D-0067, D-0069 to D-0071, `app-ui/build.rs`, `vulkan_pin.rs`, `wake.rs`. Start from today's 60 ms, 9.8 MB, 6 wake-ups a second; most easy wins are taken, so profile before touching anything.

## Scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget: at least as good as the best competitor measured in M59-001 for that metric, or a stated reason it cannot be.
- Optimise, one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run (and the README table if a headline moves).
- A profile of startup (time per phase from process start to first frame, page faults, file-backed pages touched) and of idle (every wake-up source). Remove or defer the largest remaining items; try smaller binary and fewer touched pages first.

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
