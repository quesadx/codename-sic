---
id: M37-011
title: The Garden as its own view, so the wind repaints the canvas and not the shell
phase: M37
status: todo
depends_on: [M37-010]
branch: ""
---

## Goal

A windy day repaints the Garden 20 times a second, and each repaint re-renders the whole shell
(tab strip, sidebar tree, status bar) because the Garden is built inside `Shell::render`. Make
the Garden surface its own view entity (cached, notified on its own), so the wind loop notifies
only it and a frame costs the canvas, not the window.

## Context

[M37-010](M37-010-garden-wind.md) measured it: in the test profile 9.7 of a 15.2 ms Garden frame
is the Home baseline (the shell), and a windy day in a debug build under software Vulkan burned
113% of a core against 1% on a still day (PERFORMANCE.md Run 17). Release on a real GPU is far
cheaper, but the shell's share of an ambient frame is pure waste. The Garden's state (`GardenView`,
the layout cache, hover, pan) lives on `Shell` and is read by the status bar, the keyboard and
the tab code, so the split needs a plan for what the new view owns and what it reads.

## Scope

In: a `GardenSurface` entity (or `AnyView::cached`) for the Garden tab's body; the wind loop
notifying it only; a frame-cost run showing the windy frame near the canvas's own cost.

Out: any change to what is painted, the wind model, the Legend.

## Acceptance criteria

- [ ] A wind frame re-renders the Garden surface and nothing else (a test counts renders of
      the shell during a run of wind frames).
- [ ] Hover, selection, pan, zoom, arrange and the status bar behave exactly as before.
- [ ] The windy `garden_frame_cost` frame is within 2 ms of the dead-air one in the test
      profile, and the real app's CPU on a windy day under Xephyr falls by at least half.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden
nix develop -c cargo test -p app-ui --lib garden_frame_cost -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-17 agent: filed by M37-010.
- 2026-12-17 agent (M37-012): measured in an optimised build, a Garden frame with 5,000 notes is
  1.6 ms and the shell is 0.95 ms of it (1.9% of a core at 20 frames a second; PERFORMANCE.md
  Run 18). `gpui-kit`'s `Root` holds `Shell` as an uncached child and GPUI renders an uncached
  view on every draw, so a Garden entity would skip only cached siblings' prepaint and paint,
  never `Shell::render`. The 113% of a core in Run 17 was a debug build on a software Vulkan
  device. Recommend closing this task unless a real-GPU run shows the wind costing more.

## Result

Filled when done.
