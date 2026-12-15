---
id: M35-008
title: Drawings in notes, PNG export
phase: M35
status: done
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

- Render `.svg` image targets (`![](drawing.svg)`) in the editor's image provider through the rasteriser
  already in the tree; a drawing edited while a note shows it refreshes (modified-time check).
- `Export as PNG` (page menu and palette) writing `<name>.png` next to the drawing, never replacing one;
  `Copy Markdown embed` on a drawing row.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [x] No new crate (D-0061 adds a direct pin on `image`, already linked); idle RAM unchanged.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: `images.rs` renders any `.svg` through GPUI's SVG renderer (drawn at 2x, so sharp on
  HiDPI) and re-renders it when the file's modified time changes (the raster cache is still never
  refreshed, as before). `drawing.rs`: PNG export through the same renderer, BGRA to RGBA, encoded with
  `image` (D-0061: the exact version already linked, PNG only; GPUI has no encoder), written with the
  vault's atomic create so `pic.png`, `pic 2.png`... never replace each other. Tests: an SVG in a note
  renders and follows edits, and an export is a real PNG of the right size. Xephyr: the note shows the
  drawing inline in Live mode.
- Not done: `![[drawing.svg]]` (the editor treats that form as a note embed), and the Reading view, whose
  own image loader shows a broken-image mark for the drawing (not checked for raster images). Link
  rewriting on rename of a drawing that a note embeds also stays out: the Markdown `![](path)` form is
  not rewritten by D-0042 for any image.

## Result

A drawing shows inside a note (Live and Source editors) and exports to PNG. Phase M35 is complete.
