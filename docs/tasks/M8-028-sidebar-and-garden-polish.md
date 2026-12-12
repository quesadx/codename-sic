---
id: M8-028
title: Sidebar narrow width and garden polish
phase: M8
status: done
depends_on: []
branch: task/M8-028-sidebar-garden-polish
---

## Goal

The sidebar keeps a readable row at its 160px minimum, and the garden shows one
selection color with roots that pass under names and labels that stay legible in
light theme.

## Context

- M10-007 and M11-001 gave the sidebar a resizable width down to `SIDEBAR_MIN_WIDTH`
  (10rem). The trailing fact on task, calendar and backlink rows squeezed titles to
  `Fi…`/`20…` there, and Tasks group headers wrapped over the next row.
- M14-001's garden mixed the accent stem with green leaves on the selected plant, ran
  the roots through the selected plant's nameplate, and dimmed non-selected labels to
  about 2:1 contrast on the light background.

## Scope

In: `app-ui/src/shell/mod.rs` (two width thresholds), `shell/sidebar.rs`,
`shell/rows.rs`, `shell/tree.rs`, `shell/format.rs`, `shell/garden.rs`,
`app-ui/src/calendar_view.rs` (`day_date`), `shell/tests.rs`, this task file.

Out: the top bar's rounded `Go to note` control (noted for a later task), the garden's
layout and model, and every behaviour outside these rows.

## Acceptance criteria

- [x] Below 14rem the sidebar drops each row's trailing fact and keeps the title's
      words; the Calendar Day task rows do the same.
- [x] Tasks group headers ellipsize on one line instead of wrapping into the row below.
- [x] Below 11.5rem the Calendar Day header drops the `Today ·`/`Tomorrow ·` prefix,
      and the grouping labels share the same threshold.
- [x] Calendar Day header, Tasks group headers and backlinks follow the same primary
      label plus muted fact pattern; the empty Notes pane uses the shared empty state.
- [x] The selected garden plant uses the one accent for stem, leaves and flower; roots
      pass under its nameplate; non-selected labels stay legible in light theme.
- [x] `nix develop -c cargo test -p app-ui` and `./scripts/check.sh` pass.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M8-028-sidebar-garden-polish`. Sidebar rows keep the
  title at the 160px minimum (shared `SIDEBAR_METADATA_MIN`), Tasks group headers
  ellipsize on one line, the Calendar Day header drops its relative prefix below
  `SIDEBAR_LABEL_MIN`, and backlinks, the Calendar Day header and the empty Notes pane
  follow the shared row and empty-state patterns. The pinned-action icon moves to the
  14px icon rule.
- 2026-12-11 agent: garden selection paints stem, leaves and flower in the accent,
  nameplates mask the roots behind them, and labels rely on the muted role rather than
  a 0.48 opacity; the plants still dim to 0.35.
- 2026-12-11 agent: `nix develop -c ./scripts/check.sh` green (test, clippy, fmt, task
  board, dependency policy). Two narrow-width shell tests and an empty-state assertion
  added.

## Result

The sidebar now keeps a readable row at its 160px minimum: titles keep their words
instead of trailing facts, Tasks group headers ellipsize on one line, the Calendar Day
header drops its relative prefix, and backlinks and the empty Notes pane follow the
shared row and empty-state patterns. The garden's selected plant is one accent from root
to flower, roots pass behind the nameplates, and non-selected labels stay legible in
light theme.

Follow-up not taken: the top bar's `Go to note` control is still a rounded pill against
the zero-radius rule; it needs its own small task.
