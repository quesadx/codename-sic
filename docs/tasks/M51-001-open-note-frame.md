---
id: M51-001
title: Open a note and repaint it faster
phase: M51
status: done
depends_on: []
branch: task/M51-001-open-note-frame
---

## Goal

Measure what opening and repainting a Markdown note costs, and remove the work that grows
with the note when it need not.

## Scope

In: `vendor/zorite-editor` (three patches), `app-ui` word/dirty settle, an ignored
measurement (`shell/tests/open_perf.rs`), PERFORMANCE.md Run 10.
Out: the per-line shaping loop itself, the editor's memory per byte, README headline
numbers (start 65 ms and idle 13.4 MB did not move).

## Acceptance

- [x] Baseline and after measured with the same ignored test, release, medians of 5, 3 invocations.
- [x] Instruction counts (callgrind) before and after on a 1 MB note.
- [x] The three changes are recorded in `vendor/zorite-editor/PATCH.md`.
- [x] A test proves an idle frame skips the buffer scans and an edit does not.
- [x] `scripts/check.sh` green.

## Log

- 2026-12-16: baseline 1 MB note: first frame 70 ms, steady frame 62 ms; 200 KB 13 / 11 ms.
- 2026-12-16: callgrind on a 1 MB open: link hitbox scan 17% of instructions, empty-line
  shaping for off-band rows 11%, whole-buffer word/dirty scan about 12%.
- 2026-12-16: after: 1 MB 49 / 48 ms, 200 KB 8.9 / 8.1 ms, 20 KB 1.8 → 1.5 ms steady.

## Result

See PERFORMANCE.md Run 10.
