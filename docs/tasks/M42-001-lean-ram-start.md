---
id: M42-001
title: Faster start, leaner idle memory
phase: M42
status: done
depends_on: []
branch: task/M42-001-lean-ram-start
---

## Goal

Measure start time and idle memory, then cut both without losing frame speed.
Stretch target: -50% each.

## Scope

In: GPU startup (`vendor/gpui-pre-wgpu`, `app-ui/src/vulkan_pin.rs`), a `first shell
render` log mark, measurements in PERFORMANCE.md Run 7, [D-0066](../decisions/0066-faster-gpu-start.md).
Out: GPUI's font scan, shader precompilation, NVIDIA pinning.

## Acceptance

- [x] Baseline measured: 137 ms, 16.8 MB (warm cache, real GPU).
- [x] Start 137 → 78 ms (-43%).
- [x] Idle `RssAnon` 16.8 → 13.4 MB (-20%) after M42-002; -50% is not reachable (driver state).
- [x] `scripts/check.sh` green; D-0066 approved.

## Log

- 2026-12-16: baseline, probe removal (-40 ms), loader pin (-19 ms), re-exec fallback.
