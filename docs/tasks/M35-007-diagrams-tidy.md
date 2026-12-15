---
id: M35-007
title: Diagrams: snapping, alignment, groups, stencils
phase: M35
status: doing
depends_on: [M35-006]
branch: "task/M35-007-diagrams-tidy"
---

## Goal

Make diagrams tidy: snap to other elements and a grid, align and distribute, group, and a small stencil menu
(flowchart start/step/decision, UML class box and actor) built from the existing elements.

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- Snapping with guide lines; align and distribute commands.
- Groups (a `group` id on elements) that select, move and delete together.
- Stencil menu; no new element kinds.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [ ] The file format does not change except for optional fields.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
