---
id: M37-007
title: Garden daylight palette
phase: M37
status: doing
depends_on: [M37-006]
branch: task/M37-007-garden-palette
---

## Goal

The Garden's pane barely takes the hour, and the world on it takes the hour in full and
in colour: at golden hour beds, trees and plants go orange with yellow lights and red
shadows, and every other hour has a palette of its own. The day drifts without a step,
on any theme, at no extra cost per frame.

## Context

Follow-up to [M37-006](M37-006-garden-daylight.md): that grade is one tint multiplied
into every colour, so the whole pane (the ground, weight 100%) took the mood and the
marks (55 to 85%) went muddy, brown on a dark theme. Colours stay a CPU grade over theme
roles; no shader, no new setting, no vendor patch. Another agent is restyling buttons in
`theme.rs`, `format.rs` and the dialogs; this task touches only `daylight.rs`, the
`garden.rs` paint code and docs.

## Scope

In: `app-ui/src/shell/daylight.rs` (the curve, the grade, weights), the colour use in
`garden.rs::paint`, DESIGN's Garden daylight paragraph, README's setting comment.

Out: new settings, tinting chrome (labels, chip, Legend, status bar), the welcome preview
following the clock, a cross-fade when the time is pinned, any scenery.

## Acceptance criteria

- [ ] The ground fill takes at most a quarter of the hour's tint; beds, grass, trees,
      plants and shadows take it in full.
- [ ] Each hour is a palette of three tones (shade, mid, light); golden hour reads red,
      orange, yellow, and a mark takes the tone that matches its own brightness.
- [ ] The day eases between hours: continuous across midnight, no step from one minute to
      the next, no kink at a key.
- [ ] Consistent: marks keep their brightness within a bound all day, and colour stays
      under a chroma ceiling on dark and light themes; the accent stays findable.
- [ ] No new work per mark in the paint loops: colours are graded once per frame.
- [ ] Xephyr: dark and light at dawn, day, golden, dusk and night look warm, vivid, soft.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui daylight garden
nix develop -c ./scripts/check.sh
```

UI: the app under a private nested Xephyr on a copy of `examples/vault`, `garden_time`
pinned in the copy's `.ksic/settings.json`, dark and light.

## Log

- 2026-12-17 agent: started; branch created in its own worktree
  (`../codename-sic-daylight`) because the main tree holds another agent's uncommitted
  button work.

## Result

Filled when done.
