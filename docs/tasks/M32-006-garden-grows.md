---
id: M32-006
title: A garden that grows
phase: M32
status: doing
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

- [ ] No resting text paints over a plant; the selection's chip is above its tip.
- [ ] Layout is deterministic, every plot stays inside the pane at 0..1,000 notes.
- [ ] Xephyr walk (small and large vault, light and dark) looks organic and filled in.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started.

## Result
