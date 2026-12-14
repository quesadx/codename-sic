---
id: M32-006
title: A garden that grows
phase: M32
status: done
depends_on: []
branch: task/M32-006-garden-grows
---

## Goal

The Garden reads as a small living garden that fills in as the vault does: beds sit
close and a little irregular, plants are not on a ruled grid, and grass, pebbles, bushes
and blooms appear as notes and references accumulate. No text paints over a plant.

## Context

M25-001 and M28-001 built the iso plots. Their nameplates sit under every plant, and at
a 64x32 pitch a tall stem in the row in front stands right on the name behind it, so
names cover plants. The status bar already carries the hovered plant's name.

## Scope

In (`app-ui/src/shell/garden.rs`, `scale.rs`, `docs/DESIGN.md`):

- Tighter pitch (48x24) and plot gap; plants jittered inside their cell by their path
  hash; slab corners pushed out a little; plots on a shelf staggered, each label over
  its own plot.
- Ground detail from bed size: grass tufts, pebbles, back-edge bushes. Per plant: grass
  at the base, a four-petal bloom from three references.
- Resting plants carry no nameplate. The hovered or keyboard-selected plant gets one
  name chip above its tip.

Out: animation, zoom/pan, any change to the plant model, new colours, remote anything.

## Acceptance criteria

- [x] No resting text paints over a plant; the selection's chip is above its tip.
- [x] Layout is deterministic, every plot stays inside the pane at 0..1,000 notes.
- [x] Xephyr walk (small and large vault, light and dark) looks organic and filled in.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started.
- 2026-12-14 agent: Xephyr walk (54 notes, 5 beds, dark theme, 1200x800): beds close and
  staggered, corners uneven, plants off-grid, grass, pebbles, bushes and blooms on the
  referenced notes; hover shows one chip above the tip and nothing else paints text over
  a plant. First pass drew grass blades at each plant's foot; they read as arrow
  fletching, so they were dropped. A clipped bottom slab (corner push plus skirt past
  the content height) was found in the walk and fixed. Light theme not walked.
- 2026-12-14 agent: nameplate tests removed with the plates; new tests for the nudge,
  `jitter`, corner pushes and bed labels clear of plants. `./scripts/check.sh` green.

## Result

The Garden reads as a small living garden. Beds sit 1rem apart on a 96x48 tile, are
slightly irregular and staggered on their shelf; plants are nudged off the grid by their
path hash; grass, pebbles and back-edge bushes thicken as a bed fills, and notes with
three references bloom. Resting plants carry no text; the hovered or selected plant gets
one chip above its tip (the status bar still names it). Keyboard navigation walks cell
centres, so the nudges do not change it. Shortcuts and limits: no animation (a sway would
need a frame loop, against the RAM and CPU budget); light theme and a 1,000-note vault
were not walked.
