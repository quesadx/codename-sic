---
id: M61-019
title: A driver-free renderer for the idle and light cases: prototype
phase: M61
status: todo
depends_on: [M61-009]
branch: ""
---

## Goal

Tier 3 of [M61-009](M61-009-memory-and-gpu.md): measure whether rendering without loading a GPU
driver lowers total resident memory enough to justify a second renderer. This task builds the
prototype and measures it; a stack change then needs a `proposed` decision and the user's sign-off.

## Context

RAM.md Run 17 measured the ceiling: the driver stack is about 32 MB of the 77.5 MB resident
(`libLLVM` 25.3 MB, `libvulkan_radeon` 5.4, `libvulkan` 0.6) and about 4 MB of `RssAnon`; a CPU
framebuffer adds 3.7 MB at 1280x720, 8.3 MB at 1920x1080, 33 MB at 4K, two or three of them. So it
cannot lower `RssAnon` at 1080p and above, and could lower the total by up to 32 MB. The
`ksic` binary's own text is a further 32.5 MB of `RssFile` (a symbol-ordering or PGO pass is the other
way to that number; try it first, it needs no new renderer).

## Scope

In:

- First, the cheap route to the total: order the binary's functions by first use at start (a linker
  symbol-ordering file from a trace of the start) and measure `RssFile`.
- A throwaway CPU raster of the Home view (tiny-skia or `softbuffer`-style shm) outside the tree, idle
  `RssAnon` and `RssFile` against the GPU path at 1280x720 and 1920x1080.
- A `proposed` decision record with the numbers, or a recorded "does not pay".

Out: shipping a second renderer without the user's sign-off.

## Acceptance criteria

- [ ] `RssFile` before and after a symbol ordering, medians of 5.
- [ ] A prototype measurement or a reasoned "does not pay" with numbers.
- [ ] `./scripts/check.sh` passes.

## Log

## Result
