---
id: M61-017
title: Large notes: stop building 14 MB of per-row vectors every frame
phase: M61
status: todo
depends_on: [M61-009]
branch: ""
---

## Goal

Make the editor's per-frame, per-row bookkeeping proportional to what changed, not to the row count.
Today a frame of a 1 MB note (66,000 rows) builds a dense `ShapedDoc` of about 210 bytes a row (14 MB:
`wrapped` 48, `backgrounds` 24, `marks` about 48, `inline_maths` 24, `rtl_rows` 32, `heights`, `wrap_rows`,
`widgets`, `tables`, `maps`): `PackedDoc::unpack` rebuilds it on every reuse frame and `shape_with` on every
edit. It is the next cost in the large-note rows of [M61-009](M61-009-memory-and-gpu.md) (memory) and
[M61-002](M61-002-daily-use-paths.md) (speed), and the reason static glibc thresholds cost 65% on a keystroke.

## Context

RAM.md Run 17 and PERFORMANCE.md Run 25. `vendor/zorite-editor/src/lib.rs` `ShapedDoc`, `PackedDoc`,
`shape_for`; `src/element.rs` `prepaint` destructures the doc into `PrepaintState` and then into the
editor's fields. The first-frame work of M61-009 (`Lines`, the provisional band) is the model.

## Scope

In:

- Share the dense doc between frames (`Rc`), or store the rarely occupied channels sparsely, so a reuse
  frame allocates nothing per row and an edit rebuilds only what its rows touched.
- Re-measure `open_note_memory` (both fixtures), `typing_frame_cost`, `open_note_cost`; then retry the
  static glibc thresholds of RAM.md Run 17 (they were -8 MB at 1 MB open and -7 MB after close).
- Update `vendor/zorite-editor/PATCH.md`.

Out: shaping behaviour, painting, any visible change.

## Acceptance criteria

- [ ] A reuse frame of a 1 MB note makes no allocation proportional to the row count (heaptrack).
- [ ] 1 MB keystroke and steady frame no slower than Run 25; the memory rows move (record both fixtures).
- [ ] The static-threshold experiment is repeated and its result recorded.
- [ ] `./scripts/check.sh` passes.

## Log

## Result
