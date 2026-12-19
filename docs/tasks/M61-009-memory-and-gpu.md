---
id: M61-009
title: Memory and GPU: what each surface costs
phase: M61
status: doing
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

- [ ] The goal table is filled with before and after medians of 5, host and versions noted.
- [ ] Each row meets its goal, or the log says what was tried and why no more is possible.
- [ ] A per-driver idle table (at least this host, and the Flatpak runtime if it can be run).
- [ ] Tier 3 ends in either a measured prototype with a `proposed` decision record, or a recorded measurement showing it does not pay.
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

- 2026-12-19 M59-001: `scripts/compare.sh 5` on the 5,000-note vault (Run 23): idle `RssAnon` 14.1 MB, PSS 63.3 MB; after opening the 1 MB note `RssAnon` 79.4 MB (+65 MB, goal +20 MB), PSS 135 MB.

## Result
