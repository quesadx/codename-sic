---
id: M37-009
title: Garden flowers
phase: M37
status: doing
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

- [ ] Heads: rounded petals, a lit patch to the upper left and a darker heart, in one batch
      family per kind and age; the three kinds differ in silhouette at 100% zoom.
- [ ] Leaves are pointed ovals on the stem, the left ones in the lit tone.
- [ ] The stem is a tapered filled shape that scales with the world's zoom.
- [ ] Fresh heads stay distinguishable from gray ones at every hour, on both themes.
- [ ] The paint-call count has a documented bound that a test pins; frame cost on the
      5,000-note harness stays within 5% of M37-007's.
- [ ] DESIGN's Garden paragraph describes the new plant.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden
nix develop -c cargo test -p app-ui --lib garden_frame_cost -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

UI: Xephyr, both themes, `day`, `golden` and `night`, at 64%, 100% and 250%.

## Log

- 2026-12-17 agent: queued with M37-008.

## Result

Filled when done.
