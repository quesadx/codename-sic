---
id: M52-002
title: Reuse a note's shaping across frames
phase: M52
status: done
depends_on: [M52-001]
branch: task/M52-002-shape-cache
---

## Goal

Stop reshaping an unchanged document on every repaint (caret blink, scroll, hover): shaping
was 69% of a 1 MB note's steady frame.

## Scope

In: `vendor/zorite-editor` (`shape_for`, `DocKey`, `PackedDoc`), an `app-ui` test file, docs.
Out: the per-keystroke shaping, the run cache, providers other than image and math.

## Acceptance

- [x] Share of shaping in a frame measured before the change (21.5 of 31 ms at 1 MB).
- [x] Steady frame before/after on the Run 10 probe (1 MB 31.1 -> 7.7 ms).
- [x] Memory not above before (sparse copy; dense cost +9.4 MiB and was rejected).
- [x] Tests fail when the key or the provider replay is broken; `app-ui` suite green.
- [x] `vendor/zorite-editor/PATCH.md` lists the delta; `scripts/check.sh` green.

## Log

- 2026-12-17: `WrappedLine` and the bidi `Row` are not `Clone`, so the shaped lines are shared
  through `Rc` and right-to-left documents are not cached.
- 2026-12-17: dense cached copy +9.4 MiB at 1 MB; sparse copy 0.

## Result

See PERFORMANCE.md Run 12 and RAM.md "Cached shaping". Follow-up: typing still shapes the
whole document per keystroke.
