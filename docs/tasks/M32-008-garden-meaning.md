---
id: M32-008
title: A calmer garden where every mark means something
phase: M32
status: doing
depends_on: [M32-007]
branch: task/M32-008-garden-meaning
---

## Goal

The Garden is calm: nothing on screen is decoration for its own sake. Every mark maps to
a fact about the vault and the key names it.

## Context

M32-007 filled the world with a random wood. User feedback, 2026-12-15: too many trees;
make everything have a reason, keep the isometric style, keep it simple.

## Scope

In (`app-ui/src/shell/garden.rs`, `docs/DESIGN.md`):

- Trees belong to a bed: one per six notes, in a row just behind its two back edges,
  outer corners first. Pine = the folder rested 30 days; round = in use. One size.
- Grass on a bed: one tuft per note.
- Drop floor grass, pebbles, bushes and random tree sizes and kinds.
- The key lists exactly what is drawn.

Out: new marks, animation, layout changes.

## Acceptance criteria

- [ ] No random scenery: each tree, tuft and plant maps to a note or folder fact.
- [ ] The key matches what is drawn.
- [ ] Xephyr walk looks calm, dark and light.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started.

## Result
