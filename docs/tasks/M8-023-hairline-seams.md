---
id: M8-023
title: Single hairline seams across chrome
phase: M8
status: doing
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

- [ ] The selected first tab merges into the pane seam; a tab after the first keeps the
      strip edge.
- [ ] Month cells draw only the top hairline and, after the first column, the left
      hairline.
- [ ] Week columns draw left hairlines after the first, with no right border on the
      last column.
- [ ] The top menu panel keeps its left, right and bottom borders but not a top border.
- [ ] X11 before/after screenshots for the tab, month, week and menu seams.
- [ ] `nix develop -c cargo test -p app-ui --lib` and `nix develop -c ./scripts/check.sh`
      pass.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-023-hairline-seams` off `main` (`961ce25`).
