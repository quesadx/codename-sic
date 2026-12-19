---
id: M61-006
title: The heavy visual surfaces: Garden, drawings and the PDF viewer
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

The three surfaces that draw the most: the Garden, big drawings and large PDFs. ULTRA, not tuning (see AGENTS.md "Main focus"): each part below is measured before
and after and held to a budget.

## How to run this task

One session, parts in the order below. Each part is finished (measured, optimised or
ruled out with its numbers) before the next starts. A part that runs long is not a reason
to hold the merge: record where it stopped and file the rest as a new `todo` task. If a
budget cannot be met in the current stack, measure a prototype and write a `proposed` ADR
for the user's sign-off instead of closing it.

## Parts

### 1. Garden: layout, repaint, wind and arrange (was M61-006)

Garden open, layout, pan and zoom frame time, wind repaint cost, and Arrange, at 5,000 and 50,000 notes.

**Context.** M32-003, M37-012 and `docs/PERFORMANCE.md` Run 18; this task takes over [M37-011](M37-011-garden-canvas-view.md) and [M37-013](M37-013-garden-arrange-relayout.md) (close or fold them in when done).

**Work.**

- Measure first; M37-011 may close on the 1.9% of a core already measured. Target the shell repaint on windy days, the layout step in Arrange, and the memory of the world.

### 2. Drawings: big boards, editing and export (was M61-007)

Opening and panning a drawing with thousands of shapes, dragging and resizing a selection, undo, and PNG and SVG export.

**Context.** M35-005, M35-009, `app-draw` (spatial index, raster tiles), `drawing.rs`, `drawing_tiles.rs`.

**Work.**

- Fixtures of 1,000, 10,000 and 50,000 shapes; measure open, pan, drag and export; fix the worst. The SVG with the embedded scene format does not change.

### 3. PDF viewer: open, scroll, zoom and memory (was M61-008)

Opening large PDFs (hundreds of pages, image-heavy), scroll and zoom frame time, first visible page latency and cache memory.

**Context.** M47-001, M49-001, D-0068 (`hayro`). If `hayro` is the bottleneck, the options and their cost go in a decision record; no new PDF library without one.

**Work.**

- Fixtures of a 500-page text PDF and an image-heavy PDF; measure time to first page, scroll, zoom and RSS; tune rasterisation order, scale steps and cache bounds.

## Common scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget per metric: beat today's number by a stated margin, or give the reason it cannot be (no competitor benchmarks, M59-001).
- Optimise one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run per part (and the README table if a headline moves).

Out: Features, behaviour, data formats and the non-negotiables do not change: no `unsafe`, atomic writes, `app_core::fs` only, wasm-safe paths, no new dependency without a reason, no pin or vendored-crate change without its decision record and `PATCH.md`.

## Acceptance criteria

- [ ] For every part: before and after numbers in a PERFORMANCE.md run (host, versions, median of 5).
- [ ] Every metric meets its budget, or the log says what was tried and why no more is possible (or points at the `proposed` ADR).
- [ ] No other surface regresses beyond noise; start, idle `RssAnon`, idle CPU and wake-ups are re-checked.
- [ ] Unfinished or newly found slow cases each have their own `todo` task.
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

## Log

## Result
