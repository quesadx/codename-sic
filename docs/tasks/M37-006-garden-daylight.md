---
id: M37-006
title: Garden daylight
phase: M37
status: done
depends_on: [M37-004]
branch: task/M37-006-daylight
---

## Goal

The Garden takes the time of day: orange at golden hour, blue-violet at night, with
small soft shadows that follow the sun. It works on any theme, can be pinned to one
time, and costs nothing per frame.

## Context

Planned in one session as five slices (core, paint wiring, shadows, setting and clock,
docs) and built as one change, since each slice was a few lines. GPUI exposes no custom
shader API (nothing in `vendor/gpui-pre-wgpu`), and the Garden paints a dozen batched
colours per frame, so the "shader" is a CPU colour grade (no vendor patch, so no new
decision record). Built on M37-004's branch, which is not on `main` yet.

## Scope

In: `app-ui/src/shell/daylight.rs` (curve, `grade`, shadow params, local clock); graded
`PlantColors` plus a ground fill and soft shadows in `garden.rs::paint`;
`garden_time` and `garden_daylight` in `settings.json` (`app-runtime`); the `Cycle time
of day` palette command; a one-minute repaint tick while the Garden is in front.

Out: user-edited tint colours (pinning a time covers "solid"), a real GPU shader,
tinting the app chrome, the welcome preview following the clock.

## Acceptance criteria

- [x] Golden hour warms and night cools any base colour, gray or blue; midday leaves the
      theme untouched; intensity 0 is the identity.
- [x] The curve is continuous across midnight; grading stays in range and never goes black.
- [x] Settings load, validate with a warning, save, and the command cycles and pins.
- [x] Shadows lean with the sun and fall off the slab's see-through faces.
- [x] Xephyr: dark and light at dawn, day, golden, dusk and night look soft and cute.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-runtime config
nix develop -c cargo test -p app-ui daylight garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started; `docs/PLAN.md` "Next" untouched, this is an add-on to M37.
- 2026-12-15 agent: first Xephyr pass (1440x900, private display) showed the light theme
  too loud (white times orange is peach at 90%). Bright colours now take up to 45% less
  of the tint (`1 - 0.45 * luma^2`), so one rule keeps every theme comfy.
- 2026-12-15 agent: a first multiply rule made foliage barely move at golden hour;
  foliage weight raised to 85%. A test that a blue base turns red-dominant at golden hour
  was wrong (a multiply cannot flip a hue); it now checks the red-to-blue lean instead.
- 2026-12-15 agent: the command was first named "Cycle garden time of day" and broke the
  palette test that searches "garden" for one row; renamed "Cycle time of day".
- 2026-12-15 user: light mode was too loud, the base squares most of all. Cause: the
  translucent slab colours were graded and then laid over an already-graded ground, so
  the tint stacked. Added a Soil role (55%) for overlay marks, stale gray follows
  foliage, bright colours now take up to 65% less (`1 - 0.65 * luma^2`), and shadows get
  paler and fainter on a bright ground. New test: white stays under 0.2 spread at
  golden, dusk and night; soil takes less than the ground. Xephyr, light and dark at
  day, golden, dusk and night: cream, lilac and periwinkle, dark unchanged.

## Result

The Garden follows the clock (or a pinned time) with a per-colour grade, soft layered
shadows and a graded ground, off with `garden_daylight: 0`. Limits: the welcome preview
stays in plain daylight, the command cycles presets only (an exact `HH:MM` goes in
`settings.json`), tint colours are fixed.
