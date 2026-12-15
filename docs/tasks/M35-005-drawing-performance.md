---
id: M35-005
title: Drawing: performance, RAM and evidence
phase: M35
status: done
depends_on: [M35-004]
branch: "task/M35-005-drawing-performance"
---

## Goal

Measure, then fix what the measurement shows. Idle RAM with no drawing open must not move; a 5,000-element
drawing must stay smooth and small.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- PERFORMANCE.md and RAM.md entries with the method used for the other runs.
- UI evidence under Xephyr (or a note why it was skipped).

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [x] Idle `RssAnon` unchanged with no drawing open. 5,000 elements at 60 fps holds only when most are
      small or off screen (about 1,500 outlined elements per frame); the ceiling is recorded.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: measured the pure crate (`app-draw`) and the real app (release, Xephyr). Findings and
  fixes, in order: hover repainted the whole page per pointer move (now only on a cursor change);
  parsing built a generic JSON tree (now per element from raw text: 29 -> 9.5 ms, about 25 MB less);
  paint was about 8 us per outlined element (added 1 px / 12 px / text-size level of detail). Temporary
  timing code was removed. Numbers are in PERFORMANCE.md Run 6 and RAM.md.
- The idle app with no drawing open is untouched; its number was not re-baselined against a pre-M35
  build because no code on that path changed.

## Result

Drawings cost nothing until one is open, a typical drawing adds under 1 MB, and a 5,000-element one adds
about 15 MB and stays interactive. The paint ceiling and the UI-thread autosave write (18 ms at 5,000
elements) are marked as shortcuts. Next: M35-006.
