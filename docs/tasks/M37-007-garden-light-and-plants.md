---
id: M37-007
title: Garden light, pines and plant kinds
phase: M37
status: doing
depends_on: [M37-006]
branch: task/M37-007-garden-palette
---

## Goal

The Garden's pane barely takes the hour and the world on it takes it in full and in
colour: at golden hour beds, trees and plants go orange with yellow lights and red
shadows, and every other hour has a palette of its own, eased so the day drifts without a
step, on any theme. Pines get the round trees' lit part and a softer, chubbier shape.
Each note grows a rose, a lily or a sunflower chosen by its name, and the flower fades
with the note's last edit like the rest of the plant.

## Context

Follow-up to [M37-006](M37-006-garden-daylight.md): that grade is one tint multiplied
into every colour, so the whole pane (the ground, weight 100%) took the mood and the
marks (55 to 85%) went muddy, brown on a dark theme. Colours stay a CPU grade over theme
roles; no shader, no new setting, no vendor patch. Pines and plant kinds were added by the
user while the palette was in progress (same painter, same Legend, same DESIGN paragraph),
so they ride this task as separate commits. Another agent restyles buttons in `theme.rs`,
`format.rs` and the dialogs; this task touches `daylight.rs`, `garden.rs`, one block of
`welcome.rs` and docs.

## Scope

In: `app-ui/src/shell/daylight.rs` (curve, grade, weights, shadows); `garden.rs` paint
(pines, plant heads and leaves by kind, `PlantColors::of`, a Vec-free polygon helper,
the Legend's Kind row); `welcome.rs` (build its colours with `PlantColors::of`); DESIGN's
Garden paragraphs, PRODUCT and README one-liners, PLAN.

Out: new settings, tinting chrome (labels, chip, Legend, status bar), the welcome preview
following the clock, a cross-fade when the time is pinned, a lit side that follows the sun,
README screenshots (they show the old look).

## Acceptance criteria

- [x] The ground fill takes 12% of the hour's tone; beds, trunks and outlines take 90%,
      foliage and heads 55%. A test pins the ground at under a quarter of the beds.
- [x] Each hour is a palette of three tones (shade, mid, light); golden hour reads red,
      orange, yellow, dusk indigo, magenta, pink, night blue, and a mark takes the tone
      that matches its own brightness.
- [x] The day eases between hours: continuous across midnight, no kink at a key (second
      difference test, which fails with the easing removed), and no mark moves by two
      of 255 levels between two minutes.
- [x] Consistent: marks keep their brightness within -20% / +35% all day; a light theme's
      bed face stays pastel (spread < 0.3) and a dark one keeps more mood; the accent
      stays findable (12%).
- [x] Pines are chubby, soft-skirted and lit on the left like the round trees' patch, in
      the shared `sunlit` batch.
- [x] A note's kind comes from its file name alone (a hash, all three kinds in a few
      hundred names, the welcome demo shows more than one), heads fade from their flower
      colour to gray with age, at most 24 more paint calls.
- [x] Frame cost stays within 2% of the original on the 5,000-note harness (+1.3%, see
      Log); no extra work per mark in the paint loops beyond the new heads.
- [x] Xephyr: dark and light, dawn, day, golden, dusk and night look warm, vivid, soft.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden daylight
nix develop -c cargo test -p app-ui --lib garden_frame_cost -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

UI: the app under a private nested Xephyr (display :147, `KSIC_*_DIR` in the scratchpad)
on a copy of `examples/vault` aged with `age-vault.sh`, `garden_time` pinned in the
copy's `.ksic/settings.json`, sidebar hidden, zoomed to 64% (overview) and 195% (close-up).

## Log

- 2026-12-17 agent: started; branch created in its own worktree
  (`../codename-sic-daylight`) because the main tree holds another agent's uncommitted
  button work.
- 2026-12-17 agent: "before" in the real app (original binary, dark, 18:00): the whole
  pane a brown wash, the beds barely visible and the plants still bright green. That is
  the user's complaint; the Python prototype of the old grade matched it.
- 2026-12-17 agent: the design came from a throwaway pure-Python scene renderer (not
  committed): a blend toward the hour's colour (gray mud where green meets purple at
  dawn and dusk), then a light filter (multiply by the hour's tone, then restore the
  mark's brightness), which keeps chroma, so green goes olive or teal. Kept the filter.
- 2026-12-17 agent: tests caught two real problems and one mistake of mine. At 4:30 the
  shadow lean swung from night's to dawn's in 90 minutes (a visible bend), so night
  shadows now pass through "short and centred" at midnight. A pale bed clipped to lemon
  yellow when channels hit white independently, so the restore is capped where the
  brightest channel reaches 1 and the hue stays orange. My first per-minute bound was on
  raw filter values, not on the marks you see; it now asserts two of 255 levels on real
  marks. Mutation check: with the easing removed the no-kink test fails (at 4:30).
- 2026-12-17 agent: user, mid-task: pines "don't look like the other trees with a light
  part"; make them a bit cuter without overdoing it. Done: three chubby tiers whose
  skirts sag by `curve_to`, the left half of each tier added to the round trees' `sunlit`
  batch (no new paint call), outline by path commands (no per-pine `Vec`).
- 2026-12-17 agent: user, mid-task: different plants by note name, roses, lilies and
  sunflowers, still affected by edit time. Kind = a blake3 hash of the file stem % 3
  (`Kind::of`); the head is one star-polygon routine whose point count, valley depth and
  hollow heart differ per kind; flower colours are theme roles (`red`, `magenta_light`,
  `yellow_light`; the light theme's plain `yellow` is a dark mustard); leaves differ in
  length and width; a head fades from its own hue to the same gray. Heads batch by kind
  x four ages x dimmed (24 calls at most) and below 3.2 px are plain diamonds.
- 2026-12-17 agent: frame cost, `garden_frame_cost` (5,000 notes, dev profile, idle frame,
  two runs each): original 14.10 and 14.20 ms; with palette, pines and kinds 14.50 and
  14.62 ms. A section timer showed plant shadows 0.78 ms, stems 0.43, leaves 0.35 and
  heads 0.77 of the frame, and that a `Vec` per polygon was not the cost (replacing
  `add_polygon` with path commands changed nothing in this build). Cost follows vertices,
  so a plant's pool now has 8 and 6 corners where a canopy has 10 (invisible at 10x3 px)
  and small heads are diamonds: 14.32 and 14.36 ms, +1.3% on the original frame (the
  Garden's own share, 4.4 ms over the 9.8 ms shell baseline, rose about 4%). A debug
  build; not a release measurement.
- 2026-12-17 agent: light theme at golden hour still has a strong rose band along the bed
  fronts and mauve pools; shadow alphas were cut to 0.8x of the first values (0.34 at
  golden hour, original 0.30). Left as is: soft enough in the close-ups.
- 2026-12-17 agent: `graphify . --update` (AGENTS.md, after doc edits) not run here:
  `graphify-out/` is untracked and lives only in the main tree, so a run in this
  worktree would rebuild from scratch for nobody. Run it after the merge.

## Result

Filled when done.
