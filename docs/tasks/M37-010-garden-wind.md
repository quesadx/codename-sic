---
id: M37-010
title: Garden wind
phase: M37
status: done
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

- [x] `Wind::at(date, seconds)` is a pure function: the same inputs give the same wind;
      across two years the days spread as designed (about one in six nearly still, about one
      in four windy, light and breezy ones between; tests pin the shares); the level is
      continuous across minutes and midnight (a mutation that drops the join to the next day
      fails the test).
- [x] A gust crosses the world along the day's direction (a point down the wind sees now
      the gust an upwind point saw a front's travel ago), and each plant keeps its own phase,
      so neighbours do not move in lockstep.
- [x] Stems bend (a quadratic profile, the tip moving most, the foot rooted), leaves and
      heads ride the stem, trees and pines lean with the gusts, tufts lean with their bed;
      hover and click still hit the plant's rest spot.
- [x] The repaint loop is one 50 ms timer (20 frames a second; first cut 30, see Log), runs
      only while the Garden is rendered in an active window and the wind moves, and stops
      under reduced motion or with the toggle off; a still day adds no wake-up (tests).
- [x] View > Garden wind (checked by default, saved in the layout file) and the command
      `Toggle garden wind`.
- [x] The Legend names the wind now in one muted line.
- [x] Frame cost with wind on stays within 10% of the still frame on the 5,000-note
      harness (no measurable difference); the loop's own cost is measured and filed as
      [M37-011](M37-011-garden-canvas-view.md).
- [x] DESIGN's Motion and Garden sections describe it.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib -- garden wind
nix develop -c cargo test -p app-ui --lib garden_frame_cost -- --ignored --nocapture
nix develop -c ./scripts/check.sh
```

UI: Xephyr, a run of screenshots 200 ms apart on a windy day and the same on a still day
(the date is moved with `libfaketime` around the app, so no test hook ships in the code).

## Log

- 2026-12-17 agent: queued with M37-008; started after M37-009 merged.
- 2026-12-17 agent: the algorithm, chosen to be the simplest that has days and hours in it:
  a day's base level is a hash of its date squared (most days light, a few windy or nearly
  still); eight three-hour knots multiply it by an afternoon bump and a drift of their own,
  eased between knots and joined to tomorrow's first knot, so there is no step at midnight;
  quick gusts are three sines of unrelated periods that travel along the day's heading, and a
  flower's flutter rides the same wave. The shares of still, light, breezy and windy days were
  tuned first in a throwaway Python mirror of the hash (the exponent 2 gave 15% nearly still
  and 25% windy over two years); the Rust tests pin them.
- 2026-12-17 agent: the first look in Xephyr (a libfaketime'd windy afternoon) was correct but
  restless: each plant fluttered on a random phase, so neighbours bent opposite ways. The
  flutter now travels with the gusts (a phase that follows the distance down the wind) with
  only a small phase of its own, and the lean keeps a little of its sign when the wind blows
  across the view (a soft sign, so it never jumps), so a bed leans and ripples together.
- 2026-12-17 agent: the cost of animating. The frame harness shows no difference between a
  dead-air and a windy frame (PERFORMANCE.md Run 17), but a windy day repaints the whole window
  20 times a second: 113% of a core in a debug build under software Vulkan against 1% on a still
  day (142% at the first cut's 30 frames a second). That setup is pessimistic (no GPU, no
  release), and I could not measure a real one here, but the shell is two thirds of a frame, so
  M37-011 is filed to repaint the Garden's canvas alone. Until then the loop is capped at 20 fps,
  runs only in an active window, and has two switches (View, reduced motion).
- 2026-12-17 agent: no `garden_wind` key in `settings.json`: that file belongs to
  `app-runtime`, a domain crate this role does not edit, and a View toggle in the layout file
  is how Smooth scrolling already works. Say so if it should also be a setting.
- 2026-12-17 agent: tests use dead air unless one asks for a wind (`TestWind`), so none depends on
  the date; the loop test also checks an inactive window does not ask.
- 2026-12-17 agent: left alone, because another agent has uncommitted edits in them: README.md
  (its Garden row could name the wind). `git add` here names this task's files.

## Result

The Garden has weather. The wind is a pure function of the local date and clock: some days are
nearly still and about one in four windy, the afternoon is the windiest hour, and a gust front
crosses the world along the day's heading so a bed sways in waves with each flower a little out
of step. Stems bend with the square of the way up, leaves and heads ride them, trees and pines lean
with the gusts, grass leans with its bed. A still day, View > Garden wind off and reduced motion
leave the world exactly as before; the Legend's last line says what the wind is now.

Evidence: 7 wind tests (determinism, the day shares over two years, the afternoon peak,
continuity across minutes and midnight with a mutation check, gusts travelling down the wind,
neighbours out of step but bounded, names), 2 loop and switch tests, a View-menu test, the layout
round trip; 3 + 3 shape tests for the bend; the workspace gate; Xephyr on a libfaketime'd windy
afternoon (6 frames 0.3 s apart differ by about 1,500 pixels), a still day (three frames
a second apart identical, 0 pixels), today's light wind and the Legend line; frame cost and the loop's
CPU in PERFORMANCE.md Run 17.

Limits: the loop is the whole window 20 times a second on a windy day, 113% of a core in the debug
Xephyr setup (M37-011 filed); no release or real-GPU measurement; the wind follows the real
clock, not a pinned `garden_time`; hit-testing and the name chip use a plant's rest position;
a gale bends a tall stem about 14 px at 100% zoom; README's Garden row does not name the wind yet.

Follow-ups: [M37-011](M37-011-garden-canvas-view.md).
