---
id: M61-009
title: Memory and GPU: what each surface costs
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

Make this part of ksic as fast as it can be, measured, not guessed: Private and file-backed memory and GPU memory after opening each surface (note, calendar, Garden, drawing, PDF, themes, math), and how much returns after closing it.

## Context

Headline task: one of the three claims (fastest to open, lightest on RAM, lightest on CPU).
The claim goes in the README only if M59-001 shows a win over every competitor measured.

`docs/RAM.md`, D-0069, `vendor/gpui-pre-wgpu/PATCH.md`, `vendor/wgpu-hal/PATCH.md`. Total resident is about 83 MB, mostly file-backed.

## Scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget: at least as good as the best competitor measured in M59-001 for that metric, or a stated reason it cannot be.
- Optimise, one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run (and the README table if a headline moves).
- A table of memory per surface, open and closed; fix leaks and caches that never shrink; look at glyph and image atlases, shader and font pages. Vendor patches re-applied from their `PATCH.md` on any bump.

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
