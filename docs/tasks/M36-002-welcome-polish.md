---
id: M36-002
title: Welcome polish and garden stage
phase: M36
status: done
depends_on:
  - M36-001
branch: "task/M36-002-welcome-polish"
---

## Goal

Polish the welcome guide so every stage matches the app's chrome, typography and
controls, and show the Garden as an actual rendered miniature of the Garden tab.

## Context

`app-ui/src/shell/welcome.rs` holds the four-step first-run dialog. The app's
visual rules live in `docs/DESIGN.md`; the Garden's model, layout and painter live
in `app-ui/src/shell/garden.rs`.

## Scope

In:

- Restyle the notes and capture stages with the app's real tab strip, capture prompt
  and item-row anatomy.
- Restyle the calendar stage with the real month grid and Day panel anatomy.
- Replace the fourth step's fake rail preview with a read-only Garden miniature
  rendered by the real `Garden::build`, `Layout::compute` and `paint` code.
- Keep dismissal, replay, `welcome-seen` and keyboard behaviour intact.
- Update tests and `docs/DESIGN.md`.

Out:

- New interactions in the welcome beyond the existing live demos.
- Changes to the real Garden tab.
- New dependencies or state files.

## Acceptance criteria

- [x] All four stages use the app's tokens, sizes, hairlines and controls; no invented chrome.
- [x] Step 4 shows the Garden with real beds, plants, labels and trees, matching the Garden tab.
- [x] Keyboard, dismissal, marker and Help replay still work.
- [x] Tests and `docs/DESIGN.md` updated; `./scripts/check.sh` passes.
- [x] UI verified under Xephyr in dark and light themes; logs record what was seen.

## Verification

```
nix develop -c cargo test -p app-ui shell::tests::welcome
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started; branch created.
- 2026-12-15 agent: polished all four stages. Notes now draws the app tab strip
  with one mode cell (clicks cycle Live/Source/Reading), real heading scale,
  link colour, hairline checkbox and tab seam. Capture mirrors the command
  palette prompt, selected action row and parse footer, with ghost examples and
  the resulting shared item row. Calendar draws the real month grid (borders,
  right-aligned day numbers, today accent, selected fill) with its header
  controls and day strip. Replaced the rail mock with a Garden stage that uses
  `Garden::build`, `Layout::compute` and `paint` over a fixed six-note demo
  vault, centred with its real bed labels and folded Key card. Footer now uses
  the shared `dialog_footer` anatomy. Updated `docs/DESIGN.md` welcome section.
- Tests: `shell::tests::welcome` (mode cycling, live capture, calendar day
  selection, garden stage id/key, navigation/dismissal/no vault writes) and
  `the_welcome_garden_preview_fits_its_stage_with_real_beds_and_labels` guard
  the stage fit. `nix develop -c ./scripts/check.sh` passed.
- Xephyr (`DISPLAY=:91`, fresh state and vault): verified all four steps in dark
  and light themes, the Source and Reading note bodies, capture preview and
  result row, calendar today highlight, and the Garden beds, plants, labels,
  tree and folded Key. Resized to 640x480 and the step 4 dialog still fit.
- 2026-12-15 agent: final consistency pass. Every step is now a muted 12px label
  (Notes, Capture, Calendar, Garden) over one concise 14px line (no shortcut
  text), so the dialog height is stable across steps. The capture result row uses
  the task-row date form (`18 Dec - high`). Removed the dead calendar header
  buttons from the miniature (month title only) and drew today's day strip as
  real event/task row anatomy; month cells are clean day numbers, today accent
  and selected fill. Garden's folded Key matches the real 20px chip. Tests assert
  the four step labels; `shell::tests::welcome` passed. Xephyr `:89` (fresh
  state): verified all four steps in dark and light, Source/Reading modes,
  640x480 at steps 1 and 4, and stable dialog height. `docs/DESIGN.md` updated.
- 2026-12-15 agent: also added `shell::tests::garden_perf::garden_frame_cost`, an
  `#[ignore]` measurement (5000-note vault: idle, pan and home frame cost) used to check
  the Garden painter reuse; not part of the gate.

## Result

The welcome guide now matches the app's chrome and control anatomy, and its
fourth step shows the real Garden painter over a fixed demo garden (no vault
writes). All acceptance criteria and the quality gate pass. No follow-ups.
