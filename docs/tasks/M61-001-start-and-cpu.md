---
id: M61-001
title: Start time and CPU, idle and in use
phase: M61
status: done
depends_on: [M59-001]
branch: task/M61-001-start-and-cpu
---

## Goal

The first two headline claims: the fastest to open and the lightest on CPU. ULTRA, not tuning (see AGENTS.md "Main focus"): each part below is measured before
and after and held to a budget.

## How to run this task

One session, parts in the order below. Each part is finished (measured, optimised or
ruled out with its numbers) before the next starts. A part that runs long is not a reason
to hold the merge: record where it stopped and file the rest as a new `todo` task. If a
budget cannot be met in the current stack, measure a prototype and write a `proposed` ADR
for the user's sign-off instead of closing it.

## Parts

### 1. Cold start and idle: first frame, wake-ups, install size (was M61-001)

Launch to first frame, idle wake-ups and CPU, binary and install size (Nix closure, Flatpak). Idle and in-use memory belong to [M61-009](M61-009-memory-and-gpu.md), which owns the RAM goal; this task must not raise it.

**Context.** Headline task: one of the three claims (fastest to open, lightest on RAM, lightest on CPU).
The README states the measured numbers and makes no comparative claim (M59-001).

Runs 14, 20 and 22, `docs/RAM.md`, D-0050, D-0066, D-0067, D-0069 to D-0071, `app-ui/build.rs`, `vulkan_pin.rs`, `wake.rs`. Start from today's 60 ms, 9.8 MB, 6 wake-ups a second; most easy wins are taken, so profile before touching anything.

**Work.**

- A profile of startup (time per phase from process start to first frame, page faults, file-backed pages touched) and of idle (every wake-up source). Remove or defer the largest remaining items; try smaller binary and fewer touched pages first.

### 2. CPU: the lightest app while you use it (was M61-013)

ksic uses the least CPU of its class, idle and in use: CPU time (not only frame time) for
typing, scrolling, switching tabs, searching, indexing a changed file, Garden wind, the
reminder timer and the file watcher, and the wake-ups they cause.

**Context.** M61-001 covers idle and start. This task covers everything after start. Idle today is
under 0.1% of a core with 6 wake-ups a second (README Performance table, Run 14, Run 22);
M53-001 and M37-011 (1.9% of a core on a windy Garden day, now in M61-006) are the
reference. Battery use follows CPU time and wake-ups, so both are reported.

**Work.**

- Fixed scripted scenarios (type 1,000 characters, scroll a long note, switch 20 tabs,
  search, save a note with the watcher on, 10 minutes with the Garden open) and the
  harness from [M59-001](M59-001-head-to-head-performance.md) measuring CPU time per
  scenario with `/proc/<pid>/stat` ticks and wake-ups, ksic only.
- Remove the largest costs found: repaints that do not change pixels, work done per
  frame that could be cached, timers that could be events, background threads that spin.
- A PERFORMANCE.md run with the scenario table; the README table gains the CPU rows that
  were measured.

## Common scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget per metric: beat today's number by a stated margin, or give the reason it cannot be (no competitor benchmarks, M59-001).
- Optimise one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run per part (and the README table if a headline moves).

Out: Features, behaviour, data formats and the non-negotiables do not change: no `unsafe`, atomic writes, `app_core::fs` only, wasm-safe paths, no new dependency without a reason, no pin or vendored-crate change without its decision record and `PATCH.md`.

## Acceptance criteria

- [x] For every part: before and after numbers in a PERFORMANCE.md run (host, versions, median of 5). Part 1: Run 24. Part 2 was not started and moved to M61-016.
- [x] Every metric meets its budget, or the log says what was tried and why no more is possible (or points at the `proposed` ADR). Start 59 -> 37 ms; the rest of the start path and the wake-up sources are measured and filed (M61-015, M61-016).
- [x] No other surface regresses beyond noise; start, idle `RssAnon`, idle CPU and wake-ups are re-checked (9.3 MB, 6 /s, CPU 50 ms in the first 6 s).
- [x] Unfinished or newly found slow cases each have their own `todo` task: [M61-015](M61-015-start-vulkan-overlap.md), [M61-016](M61-016-cpu-in-use.md).
- [x] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-19 M59-001: `scripts/compare.sh 5` (ksic only) is the scenario harness for part 2; Run 23 in PERFORMANCE.md is its first baseline (type 1,000 chars in a 200 KB note: 4,040 ms CPU; caret down 300 lines: 1,610 ms; search 5,000 notes: 80 ms CPU). Open a 1 MB note kept repainting for the whole 3 s watch: find out what repaints.

- 2026-12-19 Baseline `scripts/perf.sh 5` on `main` cacfe74: 59 ms, 9.8 MB, 6 /s, 80 ms CPU. Probes (`eprintln!` timing in the vendored crate, `strace --seccomp-bpf`, `perf record` via `nix shell nixpkgs#perf`): `FontSystem::new` is 20 ms of the 59 (614 faces, main thread, before the window). Setting the `vulkan_pin` environment by hand shows the re-exec costs 2 ms.
- 2026-12-19 Prototype with no scan at all: 63 -> 40 ms (non-LTO); it panics in GPUI's text system unless the bundled fonts are added before `gpui_kit::init` (the kit's monospace probe resolves a family first). Reordered in `app-ui`.
- 2026-12-19 D-0073 proposed and approved by the user: scan on the first uncovered glyph, `all_font_names`, or `KSIC_SYSTEM_FONTS=1`. Checked live: Japanese and emoji note names render, one scan logged; a Latin vault logs none.
- 2026-12-19 Fat LTO, 5 runs, same binary toggling `KSIC_SYSTEM_FONTS=1`: 59 -> 37 ms, `RssAnon` 9.8 -> 9.3 MB, `RssFile` 74.2 -> 68.3 MB, CPU 80 -> 50 ms, wake-ups 6 -> 6.
- 2026-12-19 Wake-ups per thread: two `blocking` threads 2 /s each, notify debouncer 2 /s. `BLOCKING_MAX_THREADS=1` rejected (the pool carries D-Bus tasks).
- 2026-12-19 `nix develop -c ./scripts/check.sh` passes.

## Result

Part 1 done: the launch to first frame is 37 ms (was 59), idle `RssAnon` 9.3 MB (was 9.8), total
resident 77.6 MB (was 84.0), CPU in the first 6 s 50 ms (was 80). One change, one measurement
each way (PERFORMANCE.md Run 24, RAM.md Run 16, D-0073): the system font scan no longer runs
before the first frame. README numbers updated.

Not done: part 2 (CPU in use) was not started and is [M61-016](M61-016-cpu-in-use.md); the
remaining start path (21 ms Vulkan init, 2 ms re-exec) is [M61-015](M61-015-start-vulkan-overlap.md).
Limits: the first note that shows CJK or emoji pays one 20 ms scan on the UI thread; a font
family that exists only on the system and is named explicitly does not resolve until that scan
(ksic names none). Next: M61-009.
