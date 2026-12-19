---
id: M61-009
title: Memory and GPU: what each surface costs
phase: M61
status: done
depends_on: [M59-001]
branch: task/M61-009-memory-and-gpu
---

## Goal

ULTRA, not tuning (the user, 2026-12-19). Reach, or get as near as the numbers allow, these
RAM goals. They are targets to try for, not claims. Measured with the `scripts/perf.sh`
method: 5-note vault, release fat-LTO build, private headless Wayland session on this
AMD/Vulkan host, median of 5.

| Metric (same method) | Today | Goal | Stretch |
|---|---:|---:|---:|
| Idle `RssAnon`, 5-note vault | 9.8 MB | **6.0 MB** (-39%) | **4.0 MB** (-59%) |
| Idle total resident (`RssAnon` + `RssFile`) | about 83 MB | 60 MB | 40 MB |
| Open a 200 KB note, extra `RssAnon` | +10.6 MB | +4 MB | +2.5 MB |
| Open a 1 MB note, extra `RssAnon` | +51 MB | +20 MB | +12 MB |
| Memory returned after closing any surface | not tracked | within 0.3 MB of idle | same |

## Why each tier is reachable, and what it costs

`docs/RAM.md` says where the 9.8 MB is (idle, LTO build, rounded): heap about 4.4 MB (the
first frame's scene and layout vectors grown by doubling 1.5 MB, fonts 0.5, RADV 0.7, SQLite
0.35, loader and `dlopen` 0.35), GPUI's element arena 0.8 MB touched, thread stacks 1.4 MB,
and driver relocations 2.5 MB (`libLLVM` 2.1, `libvulkan_radeon` 0.44). The idle total is
about 83 MB because `libLLVM` alone is about 23 MB of clean file pages loaded by the driver.

1. **Our code, about 7.0 MB.** Presize the first-frame vectors and drop the doubling slack
   (up to 1 MB), shrink the arena's touched part (0.3 to 0.4 MB), start threads and SQLite
   after the first frame or on first use (0.3 to 0.6 MB), smaller thread stacks (0.3 to 0.5
   MB), fonts and loader (0.2 to 0.4 MB). All estimates until measured. No decision needed.
2. **The 6.0 MB and 60 MB goals need the driver's cost gone.** Find out whether another
   Mesa (the Flatpak runtime's, or a build without `libLLVM` in the path) or a driver option
   avoids loading it, and whether ksic can select that path itself on Linux (as D-0066 does for
   the GPU vendor). Record a per-driver idle table (RADV, Intel, NVIDIA), not one host.
3. **The 4.0 MB and 40 MB stretch is a different renderer path.** If a GPU driver is the floor,
   the only way under it is rendering without loading one: a lean CPU raster path for the
   idle and light cases, with the GPU path loaded on demand. That changes the stack, so it is
   a prototype with measurements and a `proposed` decision record for the user's sign-off,
   not a change made in this task. If the prototype does not beat the GPU path's idle
   cost, record that and stop.
4. **The editor's per-byte cost** (about 22 B per source byte in the vendored
   `zorite-editor`) is the large-note rows. Attack it first; update its `PATCH.md`.

## Context

Headline task: one of the three claims (fastest to open, lightest on RAM, lightest on CPU).
The README states the measured numbers and makes no comparative claim (M59-001).

`docs/RAM.md` (Runs 1 to 14, "What is left"), D-0056, D-0069 to D-0071,
`vendor/gpui-pre-wgpu/PATCH.md`, `vendor/wgpu-hal/PATCH.md`. The editor's cost is about 22 B
per source byte in the vendored `zorite-editor` (largest unbounded cost; update its `PATCH.md`
on any change). Features stay: AccessKit, the power-mode listener and screen-reader support
were already rejected as savings (RAM.md Run 14).

## Scope

In:

- Measure each surface's memory open and closed (note, calendar, Garden, drawing, PDF,
  themes, math) with `smaps` attribution, and fix anything that never shrinks.
- Work down the candidate list above, one change at a time, re-measuring; keep what the
  numbers support and record what was rejected, as RAM.md does.
- The large-note rows: attack the per-byte editor cost first.
- A RAM.md section and the README Performance table updated with measured values only.

Out: features, behaviour and data formats; the non-negotiables (no `unsafe`, atomic writes,
`app_core::fs` only, wasm-safe paths, no new dependency without a reason, vendored crates
re-patched from their `PATCH.md`). Idle start time must not regress beyond noise.

## Acceptance criteria

- [x] The goal table is filled with before and after medians of 5, host and versions noted (idle: `perf.sh 5` medians; large-note rows: the deterministic `open_note_memory` probe, two runs agreeing to a few KiB; RAM.md Run 17).
- [ ] Each row meets its goal, or the log says what was tried and why no more is possible. **No row meets its goal.** The log says what was tried; what is left is filed (M61-017, M61-018, D-0074) under the ultra rule.
- [x] A per-driver idle table (this host, and the Flatpak runtime's Mesa; Intel and NVIDIA have no hardware here).
- [ ] Tier 3 ends in either a measured prototype with a `proposed` decision record, or a recorded measurement showing it does not pay. Measured **ceiling** only (a framebuffer exceeds the driver's private memory at 1080p, so it does not pay for `RssAnon`; it could pay up to 32 MB of `RssFile`); the prototype is [M61-019](M61-019-cpu-raster-prototype.md).
- [x] No other surface regresses beyond noise (idle 9.3 MB, 37 ms, 77.5 MB resident, 6 wake-ups a second re-measured on the fat-LTO build; a steady 1 MB frame is +5%, recorded).
- [x] New slow cases found on the way have their own `todo` task (M61-017, M61-018, M61-019).
- [x] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

Plus the probes this task adds, kept in the tree only if they are cheap and stable.

## Log

- 2026-12-19 M61-009: branch `task/M61-009-memory-and-gpu`. Baseline `perf.sh 5` (main 5337e08): 38 ms, `RssAnon` 9.3 MB (9,252-9,368 KiB), `RssFile` 68.3 MB, 21 threads, CPU 50 ms, 6 wake-ups/s. `open_note_memory`: 200 KB +12,132 KiB, 1 MB +42,424 KiB, +37,784 KiB after closing.
- 2026-12-19 M61-009: heaptrack (Nix store `heaptrack` 1.5.0) on the probe: the 1 MB open peaks at 62 MB, 29 MB of it in `shape_document` and 16 MB in `shape_text`; nothing is live at exit, so the retention is glibc's free lists. A fixture of repeated lines hides the per-line caches: added `KSIC_BENCH_UNIQUE=1` (1 MB opens at +97 MB, 2.3x). Tunable sweep (`GLIBC_TUNABLES`, bash; zsh eats `$T:g…`): static trim/pad thresholds halve the retention but make a 1 MB keystroke 22.5 -> 37 ms; rejected.
- 2026-12-19 M61-009: three editor changes, each re-measured (RAM.md Run 17): `Lines` (shared empty row), provisional band, measure-only short ASCII rows. 1 MB unique open +97.3 -> +46.2 MB. Test `the_first_frame_of_a_large_note_measures_every_row` checks every row top equals the later frames'.
- 2026-12-19 M61-009: idle attribution with `smaps` and heaptrack, the Flatpak runtime's Mesa run headless, and a patched `gpui-pre` in a throwaway worktree (arena 400 elements, 500 KB a frame); written in RAM.md Run 17. Fat-LTO `perf.sh 5` after: 37 ms, 9.3 MB, 77.5 MB, CPU 50-60 ms (tick noise, raw 5 and 6).
- 2026-12-19 M59-001: `scripts/compare.sh 5` on the 5,000-note vault (Run 23): idle `RssAnon` 14.1 MB, PSS 63.3 MB; after opening the 1 MB note `RssAnon` 79.4 MB (+65 MB, goal +20 MB), PSS 135 MB.

## Result

Shipped: the first frame of a large note no longer keeps every row (`vendor/zorite-editor`, `PATCH.md`
"First-frame memory"; `Lines`, a provisional band, a measure-only path for short ASCII rows). Nothing
changes in the product's look or data; idle is unchanged.

| Metric (same method) | Before | After | Goal | Stretch |
|---|---:|---:|---:|---:|
| Idle `RssAnon`, 5-note vault (`perf.sh 5`, fat LTO) | 9.3 MB | 9.3 MB | 6.0 | 4.0 |
| Idle total resident | 77.5 MB | 77.5 MB | 60 | 40 |
| Open a 200 KB note, extra `RssAnon` (repeated / unique lines) | +12.1 / +26.2 MB | **+8.1 / +12.2 MB** | +4 | +2.5 |
| Open a 1 MB note, extra `RssAnon` (repeated / unique lines) | +42.5 / +97.3 MB | **+32.1 / +46.2 MB** | +20 | +12 |
| After closing the 1 MB note (repeated / unique) | +37.8 / +85.8 MB | **+10.4 / +35.2 MB** | within 0.3 | same |
| 1 MB keystroke, first frame, load | 26.9, 31.4, 48.0 ms | **23.9, 27.4, 34.7 ms** | | |

Goals not met, and why: the idle 6.0 MB needs the driver's 4 MB gone (libLLVM relocations 2.1, driver heap
1.45, `libvulkan_radeon` 0.44; the Flatpak runtime's LLVM pays 1.07 instead of 2.12) and ksic's own
1.3 MB of element arena, 0.77 MB of SQLite and 0.62 MB of taffy are GPUI's sizes (RAM.md Run 17). The
large-note rows are bounded by the per-frame dense vectors (M61-017) and by glibc keeping freed blocks
(D-0074, `proposed`: one `unsafe` `malloc_trim`, the shim returned a closed 1 MB note to +0 MB).

Rejected with a number: static glibc thresholds (-8 MB at 1 MB open, 1 MB keystroke +65%); estimating
wrap rows below the band (a jump to a far row would land wrong); a page-cache cap (a 5-note index
touches about 100 pages). Not done: Intel/NVIDIA numbers (no hardware); the Tier 3 prototype
(M61-019, with the symbol-ordering route to the 32.5 MB of binary text tried first).

Needs the user: sign-off on D-0074 (one `unsafe` call in a new crate).

Follow-ups: [M61-017](M61-017-large-note-dense-channels.md), [M61-018](M61-018-first-frame-elements.md),
[M61-019](M61-019-cpu-raster-prototype.md). Next in PLAN: M61-002.
