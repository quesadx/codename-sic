---
id: M8-023
title: Single hairline seams across chrome
phase: M8
status: done
depends_on: []
branch: task/M8-023-hairline-seams
---

## Goal

Every chrome seam is one hairline. The selected first tab doubles the pane seam, the
month and week grids double their interior seams and outer edges, and the top menus
double the top bar's bottom hairline.

## Context

- `gpui-kit`'s selected tab paints its own left hairline even when it sits on the pane
  seam, so tab 0 against the sidebar divider reads as 2 px.
- Month cells used `border_1()`, so every shared edge and the pane/status edges drew
  twice; week columns drew `border_r_1()` on every column, including the last against
  the window edge.
- The top menu panel drew `border_1()` while the top bar's own bottom border is its
  top edge.
- `docs/DESIGN.md` already states the 1 px seam rule; no design token changes.

## Scope

In: `app-ui/src/shell/tabs.rs`, `app-ui/src/shell/calendar.rs`,
`app-ui/src/shell/top_bar.rs`, `app-ui/src/shell/tests.rs`, this task file.

Out: theme tokens, other chrome, dialogs, the component kit.

## Acceptance criteria

- [x] The selected first tab merges into the pane seam; a tab after the first keeps the
      strip edge.
- [x] Month cells draw only the top hairline and, after the first column, the left
      hairline.
- [x] Week columns draw left hairlines after the first, with no right border on the
      last column.
- [x] The top menu panel keeps its left, right and bottom borders but not a top border.
- [x] X11 before/after screenshots for the tab, month, week and menu seams.
- [x] `nix develop -c cargo test -p app-ui --lib` and `nix develop -c ./scripts/check.sh`
      pass.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-023-hairline-seams` off `main` (`961ce25`).
- 2026-12-09 agent: tab strip gets a 1 px `tab_active` overlay at the left edge while
  tab 0 is selected and the strip is at scroll 0; the kit's own left hairline is still
  there underneath. Month cells now draw `border_t_1` plus `border_l_1` only after the
  first column; week columns draw `border_l_1` after the first instead of a right
  border on all; the top menu panel drops its top border. New test
  `first_tab_merges_with_the_pane_seam`.
- 2026-12-09 agent: `cargo test -p app-ui --lib`: 197 passed.
- 2026-12-09 agent: X11 evidence (real app, vault `/tmp/opencode/final-vault`):
  tabs `/tmp/opencode/layout-border/tabs3-first-selected.png` before and
  `after-tabs.png` after; month `calendar.png` before and `after-calendar2.png` after;
  week `week-view.png` before and `after-week2.png` after; menu
  `project-dashboard.png` before and `after-menu.png` after. Interior verticals went
  4→2 physical px, the month's left edge 3→1, the bottom 4→2, and the menu top 2→1.
- 2026-12-09 agent: `./scripts/check.sh` green (fmt, clippy, nextest, doctests,
  machete, deny, audit, board, dependency policy).

## Result

Done. The selected first tab merges into the pane seam, month and week cells draw only
the hairlines between them, and the top menu no longer doubles the top bar's bottom
border. Interior verticals in the month grid went from 4 to 2 physical px, the left edge
from 3 to 1, the bottom from 4 to 2, and the menu top from 2 to 1. Pinned by
`first_tab_merges_with_the_pane_seam`; the other seams are covered by the X11
before/after shots above.

Ceiling: the tab fix is a 1 px `tab_active` overlay over the kit tab's left edge, so it
also covers 1 px of that tab's inset focus ring; upgrade when `gpui-kit` exposes
per-tab border control.
