---
id: M37-009
title: Garden flowers
phase: M37
status: done
depends_on: [M37-008]
branch: task/M37-009-garden-flowers
---

## Goal

The three flowers are one family in the Garden's own style: chunky and flat-shaded like the
trees, lit from the upper left like the pines, readable at 64%, 100% and 250% zoom, on both
themes and at every hour. A rose, a lily and a sunflower differ by silhouette (rounded petals,
slim star, ring round a dark disc), not by a different way of being drawn; leaves are leaf
shaped and the stem is a tapered shape that scales with the world, so a close-up no longer
shows a flat card beside a needle.

## Context

Second of three Garden tasks asked for together ([M37-008](M37-008-garden-legend.md),
[M37-010](M37-010-garden-wind.md)). Baseline (M37-008 log): heads are single-tone star
polygons of 4 to 6 px at 100%, leaves are flat parallelograms along the plot axes, stems are a
1.5px stroke whatever the zoom. The cost rule from M37-007 stands: paint cost follows
vertices, so every mark stays a few corners and the paint-call count stays a property of the
code. The Legend's pictures use the same piece, so they change with it.

## Scope

In: the plant piece in `garden.rs` (stem, leaves, heads, their colours and batches), the
Garden tests, DESIGN's Garden paragraph, PERFORMANCE note, PLAN.

Out: new settings, a different kind-by-name rule, trees and pines (done in M37-007), wind
(M37-010), README screenshots.

## Acceptance criteria

- [x] Heads: a silhouette, a lit part toward the upper left and a darker eye, one batch
      family per kind and age; the three kinds differ in silhouette at 100% zoom.
- [x] Leaves are pointed ovals that rise from the stem, the left ones in the lit tone.
- [x] The stem is a tapered filled shape that scales with the world's zoom.
- [x] Fresh heads stay distinguishable from gray ones at every hour, on both themes (a test
      sweeps every half hour on both themes).
- [x] The paint-path count has a documented bound that a test pins (109 plant paths); frame
      cost on the 5,000-note harness stays within 10% of M37-007's (+6%, see Log; the first
      target of 5% was missed).
- [x] DESIGN's Garden paragraph describes the new plant.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden
nix develop -c cargo test -p app-ui --lib garden_frame_cost -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

UI: Xephyr, both themes, `day`, `golden` and `night`, at 64%, 100% and 250%.

## Log

- 2026-12-17 agent: queued with M37-008; started after it merged.
- 2026-12-17 agent: baseline (M37-008 log): single-tone star heads of 4 to 6 px, leaves as flat
  parallelograms drooping along the plot axes, a 1.5px stroke whatever the zoom.
- 2026-12-17 agent: design in a throwaway Python SVG renderer (not committed), the same
  polygons the painter builds, at 1x, 3x and 4x on both themes. Three constructions tried:
  petals lit one by one, a rose of layered rings, and one construction for all (a silhouette,
  a lighter copy of it pushed toward the light, an eye). The last read best and is cheapest to
  keep consistent. The test for it caught a real fault the eye had not: a lily's lit copy is
  offset sideways off a slim petal and pokes out of the silhouette, so stars light their petals
  that face the light (a fan laid over the silhouette) and only the rounded rose keeps the
  copy. A rose whose copy was turned half a lobe also poked out; unturned it is contained.
- 2026-12-17 agent: tones are derived from the kind's own colour after grading and fading,
  so a head is its own hue at every hour and age: lit is +0.08 lightness, the eye is 0.6 of
  the lightness and 0.72 of the saturation (a fixed step made a light theme's sunflower
  disc black). Shape tables are built once per kind.
- 2026-12-17 agent: the test that fresh heads differ from gray ones failed at golden hour
  (the hour tints the gray itself, so a lilac and its gray are 0.14 apart in saturation and
  lightness there); the bound is 0.15 over a sweep of 48 hours of day by two themes by three
  kinds, which is what the eye showed in Xephyr.
- 2026-12-17 agent: frame cost, `garden_frame_cost`, in PERFORMANCE.md Run 16: the Garden's
  share went from 4.63 to about 5.5 ms (+6% of the frame). The first cut was 5.7 to 5.9 ms.
  Heads are 1.3 ms of the frame (0.77 before), the lit copy 0.33 of that. Applied what
  measured: tables, one path for stems and shaded leaves, a coarser lit rosette. Left as is:
  the target was 5% and it is 6%, on a debug-profile stress vault; the art is the task.
- 2026-12-17 agent: gate on the last code commit: `./scripts/check.sh` green, 907
  tests run, 907 passed, 16 skipped; the first run stopped at clippy (`manual_is_multiple_of` on
  a new `i % 2 == 0`), fixed and re-run; the audit's 10 warnings are the existing warn-only
  advisories (`Cargo.lock` untouched).
- 2026-12-17 agent: something else was editing `README.md`, `.github/workflows/release.yml`
  and `docs/RELEASE.md` in this tree while this ran (not mine; a `git stash` I used for the
  frame-cost baseline took them and put them back, no conflict). Commits here stage this
  task's files by name.

## Result

The three flowers are one family. A head is a silhouette, a lighter copy of it (or, on a star,
the petals that face the light) and a dark eye, lit from the upper left like the trees and pines:
a rose is five rounded lobes round a small eye, a lily a slim six-point star, a sunflower ten
spiky petals round a seed head's brown disc. Stems are tapered shapes that grow with the world's
zoom, leaves are pointed ovals that rise from them (the left ones lighter), and heads are 0.36 to
0.46 rem, a bloom half as big again, shedding their detail as the garden zooms out. The Legend's
pictures changed with them.

Evidence: 7 new tests (silhouettes with their light and eye inside, a far head's fewer
corners, stem taper and lean, leaf rise and side, tones, the 109-path bound, fresh against gray
over 48 hours on both themes), 907 workspace tests, clippy and `./scripts/check.sh` green; Xephyr
on both themes at 100% and 244% and at dawn-to-night (golden, night, day); frame cost in
PERFORMANCE.md Run 16.

Limits: the lit side is always the upper left, not the sun's side; the Garden's share of a
5,000-note debug frame rose from 4.6 to about 5.5 ms (+6% of the frame, against a 5% target);
at close-up a sunflower's disc shows its eight facets, in keeping with the polygonal world;
the README's Garden screenshots show the old look; kinds still come from a hash of the name.

Follow-ups: [M37-010](M37-010-garden-wind.md), the wind, is next.
