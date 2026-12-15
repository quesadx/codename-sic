---
id: M35-008
title: Drawings in notes, PNG export
phase: M35
status: doing
depends_on: [M35-004]
branch: "task/M35-008-notes-png"
---

## Goal

A drawing shows inside a note (`![[drawing.svg]]` and `![](drawing.svg)`) and exports to PNG, so a drawing can be
shared where SVG is not accepted.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- Render `.svg` image targets in the editor's image provider through the rasteriser already in the tree.
- `Export as PNG…` command writing next to the drawing.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [ ] No new dependency; idle RAM unchanged.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
