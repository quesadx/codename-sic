---
id: M42-002
title: One precompiled shader module
phase: M42
status: done
depends_on: [M42-001]
branch: task/M42-002-one-shader-module
---

## Goal

Cut the naga work that is left at start (D-0067): compile the shaders once, ahead of time.

## Scope

In: `vendor/gpui-pre-wgpu` (one module, `build.rs` SPIR-V, passthrough load), measurements.
Out: other shader variants (GL, no dual-source), pipeline caches.

## Acceptance

- [x] Start 77 → 65 ms, `RssAnon` 15.5 → 13.4 MB (5 runs each).
- [x] First frame identical (screenshot), WGSL fallback kept.
- [x] `scripts/check.sh` green (the M39-002 flake aside).

## Log

- 2026-12-16: one module (-2 ms, -1.1 MB); build-time SPIR-V (-10 ms, -1 MB).

## Result

Start 137 → 65 ms and idle `RssAnon` 16.8 → 13.4 MB across M42-001 and M42-002
(PERFORMANCE.md Run 7). Follow-ups not taken: GPUI's font scan, `jiff` zoneinfo walk,
precompiling the GL/WebGL variants.
