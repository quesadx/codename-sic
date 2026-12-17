---
id: M52-001
title: GPU blocks and the note's second copy
phase: M52
status: done
depends_on: [M51-002]
branch: task/M52-001-ultra-memory
---

## Goal

Cut idle GPU memory and the per-tab copy of a note's text; check the claim that the shaping
loop is what is left of a large note's frame.

## Scope

In: `app-ui` note tabs (`SavedText`), `vendor/wgpu-hal` block sizes, `vendor/gpui-pre-wgpu`
atlas and instance-buffer start sizes, RAM.md, PERFORMANCE.md, D-0069.
Out: the shaping loop (measured, filed below), `malloc_trim`.

## Acceptance

- [x] Before/after measured: VRAM 44.6 -> 40.5 MB; 1 MB note open -3.0 MiB.
- [x] Dirty tracking tests: `saved_text_tests`, and the existing `app-ui` suite (495 pass).
- [x] D-0069 written as `proposed`; vendor `PATCH.md` files updated.
- [ ] `scripts/check.sh` green, merge: waits for the user's sign-off on D-0069.

## Log

- 2026-12-17: both agent claims checked. `saved: String` is real (replaced by length + hash).
  The shaping loop is flat in callgrind (no cost over 13%); not changed.
- 2026-12-17: GPU: block size and atlas size only pay together (see RAM.md).

## Result

See RAM.md and PERFORMANCE.md Run 11. Follow-up: cache the shaped document across frames
(blink frames reshape it today), to be filed with the editor's tests.
