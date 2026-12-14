---
id: M25-001
title: Garden isometric (2.5D) rework
phase: M25
status: done
depends_on: []
branch: ""
---

## Goal

Rework the Garden tab (M14-001) from flat folder beds to isometric soil plots:
a 2:1 dimetric projection of the existing grid, with slab faces, diamond leaves
and batched painting. Model, encodings and interactions are unchanged.
Plan: [plans/garden-isometric.md](../archive/plans/garden-isometric.md).

## Context

Visual-only; no ADR (DESIGN updated here). The plan's three slices
(M25-001 layout, M25-002 paint, M25-003 docs) landed as one change because they
touch the same file and the working tree already carried unrelated in-progress
edits to `garden.rs`/`scale.rs`/`DESIGN.md`, so separate branches cannot be cut
or merged cleanly until that work lands. This stays uncommitted on top of it.

## Scope

In:

- `Layout::compute`/`Spot`/`step`/`hit` in `app-ui/src/shell/garden.rs`: folder
  beds become centred rhombus plots (`cols = ceil(sqrt(n))`, width budget on
  `cols + rows`, stacked chunks for huge beds), spots in painter order.
- Painting: slab top/front faces in border opacity steps, diamond leaves,
  age-bucketed batched paths (8 steps x dimmed, selected accent last), roots
  along plot axes, selected tile outlined as a 1px accent diamond. No tile
  edges inside a plot (plan fallback: outline alone).
- `ISO_DX`/`ISO_DY` in `scale.rs`; Garden bullet in `docs/DESIGN.md`.
- Layout/step/hit tests rewritten; reference-count, status-cap and hue tests kept.

Out:

- Zoom/pan/rotate, sprites, animation, settings, persistence (plan).

## Acceptance criteria

- [x] Every plant has a nameplate; plates cannot overlap neighbours at the
      4rem pitch (plot-fit test over 0/1/12/100/1,000 notes at 640px/1200px/zoomed rem).
- [x] Encodings unchanged: height = length (now capped at `X16`), leaves =
      references, colour = 30-day fade, folder = plot, links = roots.
- [x] Keyboard round trip: arrows move to the nearest plant on screen; the
      existing `garden_tab` UI tests pass.
- [x] Painter order is back rows first; diamond hit picks the front plant.
- [x] Screenshot gate (12 and 100 notes, light + dark, selection with roots and
      dimming): verified under Xephyr with `KSIC_WGPU_GL=1` (Xephyr has no DRI3, so
      Vulkan cannot present). Slab opacity steps raised to 0.25/0.45/0.65 after the
      first dark shot showed faint faces. 1 and 1,000 notes: covered by the plot-fit
      tests only, not screenshotted.
- [x] `./scripts/check.sh` passes (via `nix develop -c`), 2026-12-13.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-13 agent: implemented on the dirty `main` tree (unrelated reading-measure
  and garden-polish edits preserved); slice split collapsed per Scope above.
- 2026-12-13 agent: `cargo test -p app-ui garden` green (13 tests) after fixing
  two step expectations (screen-down from the corner is the (1,1) diagonal;
  nothing is below the right corner) and merging the now-dead `plant_color`
  into `fade()`, which the hue test calls directly.
- 2026-12-13 agent: `nix develop -c ./scripts/check.sh` green ("all checks
  passed"; audit shows the usual warn-only unmaintained advisories).
- 2026-12-13 agent: screenshot gate attempted twice under Xephyr per README;
  the app never created a window on the nested display, so UI evidence is
  skipped and the gate stays unticked above.

## Result

Isometric Garden done. 13 garden tests and `./scripts/check.sh` pass; dark and
light screenshots checked (nameplates clear, slab faces legible, selected diamond,
roots and dimming correct). Xephyr recipe: add `KSIC_WGPU_GL=1`. Left uncommitted
because the tree carries unrelated in-progress edits (garden polish, reading
measure); commit once those land.
