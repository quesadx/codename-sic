---
id: M61-009
title: Memory and GPU: what each surface costs
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

Reach, or get as near as the numbers allow, this RAM goal (set by the user on 2026-12-19;
a target to try for, not a claim): **idle `RssAnon` of 7.0 MB, stretch 6.0 MB**, from 9.8 MB
today (-29%, stretch -39%), and a large note that costs far less to open. Measured with the
`scripts/perf.sh` method: 5-note vault, release fat-LTO build, private headless Wayland session
on this AMD/Vulkan host, median of 5.

| Metric (same method) | Today | Goal | Stretch |
|---|---:|---:|---:|
| Idle `RssAnon`, 5-note vault | 9.8 MB | **7.0 MB** | 6.0 MB |
| Open a 200 KB note, extra `RssAnon` | +10.6 MB | +6 MB | +4 MB |
| Open a 1 MB note, extra `RssAnon` | +51 MB | +30 MB | +20 MB |
| Memory returned after closing any surface | not tracked | back to within 0.3 MB of idle | same |

Total resident (private plus file-backed, about 83 MB) is reported for each run but is not a
goal: about 23 MB of it is the Mesa driver's own `libLLVM`, clean pages we do not control.

## Why this is realistic

`docs/RAM.md` says where the 9.8 MB is (idle, LTO build, rounded): heap about 4.4 MB (the
first frame's scene and layout vectors grown by doubling 1.5 MB, fonts 0.5, RADV 0.7, SQLite
0.35, loader and `dlopen` 0.35), GPUI's element arena 0.8 MB touched, thread stacks 1.4 MB,
and driver relocations 2.5 MB (`libLLVM` 2.1, `libvulkan_radeon` 0.44). About 7.3 MB is ours or
shared code we can change; the 2.5 MB of driver relocations only a driver change removes.
Candidate savings, each an estimate until measured: presize the first-frame vectors and drop
the doubling slack (up to 1 MB), shrink the arena's touched part (0.3 to 0.4 MB), start
threads and SQLite after the first frame or on first use (0.3 to 0.6 MB), smaller thread stacks
(0.3 to 0.5 MB), fonts and loader (0.2 to 0.4 MB). That reaches about 7 MB; 6 MB needs the
driver relocations gone, so the stretch tests whether another Mesa (the Flatpak runtime's, or
one without `libLLVM` in the path) lowers it, and records a per-driver table (RADV, Intel,
NVIDIA) rather than assuming one host.

## Context

Headline task: one of the three claims (fastest to open, lightest on RAM, lightest on CPU).
The claim goes in the README only if M59-001 shows a win over every competitor measured.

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
