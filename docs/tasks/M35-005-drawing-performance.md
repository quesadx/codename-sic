---
id: M35-005
title: Drawing: performance, RAM and evidence
phase: M35
status: doing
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

- [ ] Idle `RssAnon` unchanged within the spread; 5,000 elements pan at the display rate.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
