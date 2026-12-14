---
id: M30-010
title: UI consistency, smooth scrolling and vault setup polish
phase: M30
status: done
depends_on: []
branch: "task/M30-010-ui-consistency"
---

## Goal

Views read as one app: text fields share one placeholder standard, layout spacing is
consistent, mouse-wheel scrolling is smooth (with a View toggle to turn it off), and
the vault setup screen is polished.

## Context

Requested by the user on 2026-12-14 after the second preview audit.

## Scope

In: placeholder copy across palette prompts, finds and forms; smooth wheel scrolling
for the app's scroll areas plus a persisted View toggle; layout inconsistencies found
in a walk of every view; the setup window. Out: new features, new settings files.

## Acceptance criteria

- [x] Every text field has a placeholder that follows the standard in docs/DESIGN.md.
- [x] Wheel scrolling animates; View > Smooth scrolling turns it off and persists.
- [x] Layout inconsistencies found in the walk are fixed.
- [x] The setup window is polished and its tests pass.
- [x] `./scripts/check.sh` passes.

## Verification

`nix develop -c ./scripts/check.sh`; Xephyr walk of the setup window and each view.

## Log

- 2026-12-14: Walked the setup window, Home, a note, Tasks, Calendar, the event form,
  Projects and the View menu under Xephyr. Found: placeholders in four styles (actions,
  sentences with semicolons, an example value "My vault" that read as input, none on
  the event title, categories, location and notes); Home text 12px right of note text;
  the editor's first line 8px under the tabs while Home and Reading start at 24px;
  Tasks' Capture among the filters while New event and New project sit at the trailing
  edge; on the setup window, the location text inset 2px off the name input's and the
  config-folder link 8px off the column edge.
- 2026-12-14: Placeholder standard written in docs/DESIGN.md and applied to every
  field. Smooth wheel scrolling in `motion::smooth_wheel` (undo GPUI's step, replay it
  over the 150 ms figure; steps add up) on the editor, Home, the tree, Tasks, the Day
  list, week columns, Projects, the project hub, the side panel and the Garden;
  `Shell::scroll_area` gives handle-less areas a kept handle. View > Smooth scrolling
  and the palette's "Toggle smooth scrolling" persist it as `smooth_scroll` in the
  layout file. Xephyr: View menu shows the checked item; a wheel step captured mid-glide
  differs from the settled frame.
- 2026-12-14: Setup window: name placeholder `Required`; the location shows `~` for the
  home folder and the folder Create will make as a muted `/Name` tail in one run (the
  start ellipsis keeps it); value inset matches the kit input; config link aligned.

## Result

Done. Fields share one placeholder rule (docs/DESIGN.md Rules). Wheel scrolling glides
everywhere except Reading (a `shortcut:` in content.rs: the kit list clamps each step
itself) and the setup window, which fits without scrolling; View > Smooth scrolling
turns it off. Home, notes and Reading share one text edge and top inset; Tasks'
Capture moved to the trailing edge. The setup window shows where the vault will be
created before the click. New tests: `wheel_steps_glide_unless_smooth_scrolling_is_off`,
the layout round-trip key, and the setup target path. `./scripts/check.sh` green.
Follow-ups: none.
