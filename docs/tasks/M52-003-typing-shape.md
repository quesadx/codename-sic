---
id: M52-003
title: Cheaper keystrokes in a large note, every provider replayed
phase: M52
status: done
depends_on: [M52-002]
branch: task/M52-003-typing-shape
---

## Goal

Cut the work a keystroke does in a large note, and let the shaping cache cover every provider.

## Scope

In: `vendor/zorite-editor` scan, line table, hasher; `app-ui` word count; chip, embed,
mermaid and highlight probes; a `typing_frame_cost` probe; docs.
Out: row-level reuse of the shaping loop across edits.

## Acceptance

- [x] Keystroke cost measured before and after with the same ignored probe (1 MB 47.2 -> 35.1 ms).
- [x] Phase split measured (scan 8.3, shape 23.6, pack 1.7, rest about 12 ms at 1 MB).
- [x] All five providers replayed; test for chip and highlight.
- [x] Word count equals `split_whitespace().count()` (unit test); `app-ui` suite green.
- [x] `vendor/zorite-editor/PATCH.md` updated; `scripts/check.sh` green.

## Log

- 2026-12-17: the probe first timed only the frame; the word count runs in the edit's events, so
  it now times the whole keystroke.
- 2026-12-17: row-level reuse across edits rejected: a row depends on fence, list, table and
  alert context.

## Result

See PERFORMANCE.md Run 13. Follow-up: skip code and list rows in the band skip, and reuse rows
across single-line edits with an exact context check.
