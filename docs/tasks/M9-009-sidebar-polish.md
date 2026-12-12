---
id: M9-009
title: Narrow sidebar row and calendar header polish
phase: M9
status: doing
depends_on: [M9-008]
branch: task/M9-009-sidebar-polish
---

## Goal

Keep the sidebar readable at its narrowest width: a project row keeps its title, the
calendar day's count reads as a caption under the day instead of stranded at the right
edge, and a missing calendar folder uses the same empty state as every other pane.

## Context

- M8-028 gave the sidebar a 160px floor; the project row's trailing count/path could
  take 60% of that, leaving `Cour… 2026/Cours…` for two projects that differ only by
  title.
- The calendar Day header wrapped the count with `ml_auto`, so once it dropped to its
  own line it stayed pinned right, away from the label it belongs to.
- The missing-calendar notice was one muted 14px sentence where Notes, Tasks, Projects
  and Links use the shared `empty_state_hint`.

## Scope

In: `app-ui/src/shell/projects.rs`, `app-ui/src/shell/sidebar.rs`, this task file.

Out: Notes empty-state create buttons, task group-header height, repository marks on
project rows (`docs/DESIGN.md` specifies count/path only), any pane redesign.

## Acceptance criteria

- [x] At 160px the project row keeps the title and still disambiguates same-titled
      projects by path prefix.
- [x] The calendar Day header's count starts at the label's edge when it wraps, at both
      248px and 160px.
- [x] The missing-calendar notice matches the shared label + hint empty state.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh` pass.
- [x] Xephyr captures at 248px and 160px for both panes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M9-009-sidebar-polish`. The project row's trailing
  count/path is capped at 40% of the row instead of 60%, so the title leads: at 160px
  `Cour… 2026/Cours…` became `Coursew… 2026/C…` and the path prefix still tells two
  same-titled projects apart.
- 2026-12-11 agent: the calendar Day header uses `justify_between` instead of `ml_auto`,
  so a count that wraps to its own line at the narrowest sidebar starts under the day
  label (`Fri 11 Dec` / `1 open task`) rather than hugging the right edge.
- 2026-12-11 agent: a missing calendar folder now uses `empty_state_hint("No events
  yet", "The calendar folder appears with the first one.")`; a quiet day keeps its one
  muted line, since that is not a pane empty state.
- 2026-12-11 agent: Xephyr captures at 248px and 160px in a demo vault with tasks,
  projects and links: `ksic-projects-default.png`, `ksic-projects-narrow2.png`,
  `ksic-calendar-default2.png`, `ksic-calendar-narrow2.png`,
  `ksic-calendar-missing-default.png` under `/tmp/opencode/`. All panes were also
  checked empty, loading-free and with long names.

## Result

At the sidebar floor a project title keeps most of the row while the count and a
colliding path share the trailing edge, the calendar day's count sits with its day
label when it wraps, and a vault without a calendar folder shows the same empty state
as the other panes.

No automated test covers narrow-layout crowding: the change is two style values inside
view builders that have no test seam, so both fixes rest on the 160px and 248px
captures. A future row-content change can re-crowd the project row; the cap lives in
`projects.rs` next to the row it guards.
