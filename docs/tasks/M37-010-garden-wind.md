---
id: M37-010
title: Garden wind
phase: M37
status: doing
depends_on: [M37-009]
branch: task/M37-010-garden-wind
---

## Goal

The Garden has weather: a wind that follows the date and the clock, so some days are still
and others windy, and the plants, trees, pines and grass sway with it in gusts that cross
the world. The same day gives the same wind on every launch, nothing moves on a still day,
and reduced motion or a View toggle turns it off.

## Context

Last of three Garden tasks asked for together ([M37-008](M37-008-garden-legend.md),
[M37-009](M37-009-garden-flowers.md)). It is the first ambient animation in the app, so it
has to respect what the app measured: idle wake-ups are 6 a second (RAM.md, M53-001) and
DESIGN's Motion section allows no ad-hoc durations, loops or `with_animation`. The loop
therefore lives in `motion.rs`, runs only while the Garden is rendered and the day is not
still, and is capped (one timer, not the display's frame rate). Settings live in
`app-runtime`, which this role does not edit, so the switch is a View toggle in the layout
file like Smooth scrolling.

## Scope

In: a `wind.rs` model (day character from the date, an hour curve, gusts that travel along
the day's direction), the painter's sway for stems, leaves, heads, trees, pines and tufts,
the repaint loop in `motion.rs`, View > Garden wind (layout file) and its palette command,
the Garden tests, DESIGN (Garden and Motion), PERFORMANCE, PLAN.

Out: a `garden_wind` setting in `settings.json` (domain crate, file a task if wanted),
wind in the welcome preview and the Legend pictures, sound, hit-testing that follows the
sway (the hover keeps the plant's rest position).

## Acceptance criteria

- [ ] `Wind::at(date, seconds)` is a pure function: the same inputs give the same wind;
      across a year all four characters (still, light, breezy, windy) occur, still days are
      about one in six and windy ones about one in four; the lean is bounded and continuous
      across minutes and midnight.
- [ ] A gust crosses the world along the day's direction (plants downwind move later), and
      each plant keeps its own phase, so neighbours do not move in lockstep.
- [ ] Stems bend (a quadratic profile, the tip moving most), leaves and heads ride the stem,
      trees and pines sway less, tufts lean; hover and click still hit the plant's rest spot.
- [ ] The repaint loop is capped at 30 frames a second, runs only while the Garden is
      rendered and the day is not still, and stops under reduced motion or with the toggle
      off; a still day adds no wake-up.
- [ ] View > Garden wind (checked by default, saved in the layout file) and the command
      `Toggle garden wind`.
- [ ] The Legend names today's wind in one muted line.
- [ ] Frame cost with wind on stays within 10% of the still frame on the 5,000-note harness.
- [ ] DESIGN's Motion and Garden sections describe it.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden wind
nix develop -c cargo test -p app-ui --lib garden_frame_cost -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

UI: Xephyr, a run of screenshots 200 ms apart on a windy day and the same on a still day
(the date is moved with `libfaketime` around the app, so no test hook ships in the code).

## Log

- 2026-12-17 agent: queued with M37-008.

## Result

Filled when done.
