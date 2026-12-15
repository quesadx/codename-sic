---
id: M32-008
title: A calmer garden where every mark means something
phase: M32
status: done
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

In (`app-ui/src/shell/garden.rs`, `app-core/src/index.rs`, `docs/DESIGN.md`):

- Trees belong to a bed: one per four notes, scattered round it by the folder's hash.
  Pine = the folder rested 30 days; round = in use.
- Grass on a bed: one tuft per note.
- Drop floor grass, pebbles, bushes and random tree sizes and kinds.
- The key lists exactly what is drawn.
- Plants fade by last edit (user request): fix the two bugs that kept old notes green.

Out: new marks, animation, layout changes.

## Acceptance criteria

- [x] No random scenery: each tree, tuft and plant maps to a note or folder fact.
- [x] The key matches what is drawn.
- [x] Xephyr walk looks calm, dark and light.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started.
- 2026-12-15 agent: first pass, one tree per six notes in a row behind the back edges:
  Xephyr showed it too bare and a lone tree floated off a far corner. One per four,
  rows from each edge's middle, beds 0.6 tile apart: calm but ruled.
- 2026-12-15 agent: user asked for trees that scatter like a garden, not random and not
  always in the same place. Each tree now draws a rim spot, distance and size from its
  folder's hash, redrawn if it would land on or in front of a bed, on a label or under
  another canopy; beds 0.8 tile apart for the groves. Floor grass, pebbles and bushes
  dropped; one grass tuft per note. Key: Grass, Tree, Pine rows.
- 2026-12-15 agent: Xephyr walk (79 notes, dark and light, 140%): calm, empty floor,
  small folders bare, busy ones with their own scattered grove.
- 2026-12-15 agent: user asked that plants change colour with their date. Two bugs kept
  old notes green: (1) `age_bucket` did `% 8` on a clamped age, so a note older than 30
  days wrapped round to bucket 0, the freshest green; now it stays at 7 (gray). (2) The
  index kept a row's old `mtime_ns` when a file's stat changed but its text did not (a
  touch, checkout or sync), so the age was stale and each rescan reread the file; now
  the stat is updated in place. Tests for both. Xephyr re-walk with two folders
  backdated to October: their plants gray and their trees pines, the rest green.
  `./scripts/check.sh` green.

## Result

The Garden is calm and every mark means something: beds are folders, plants are notes,
grass is one tuft per note, trees are one per four notes scattered round their own
bed by the folder's hash (pines for folders resting 30 days), and the floor between
beds is empty. Plants fade from green to gray over 30 days without an edit, and an old
note now really shows gray (two fixes: the age bucket no longer wraps, and the index
keeps a touched file's mtime current). The key lists exactly these. Limit: a grove whose spots keep landing on
neighbours plants fewer trees than its count (12 draws a tree).
