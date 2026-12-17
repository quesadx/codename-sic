---
id: M50-001
title: Tab strip, split pane and rail motion on the one figure
phase: M50
status: doing
depends_on: []
branch: task/M50-001-tab-rail-motion
---

## Goal

Tabs and the split pane move the way the rest of the app moves. When a tab leaves the
main strip (split out, closed, torn off) its slot collapses on the one 150 ms figure and
the tabs after it slide into the gap. When a tab comes back (unsplit, dropped back on the
main pane) its slot grows back into place. A new tab fades in. The split pane slides open
and shut with its content, instead of appearing and vanishing at once. Drag feedback
matches between the notes tree and the tab strip: the preview settles in on the shared
figure and drop targets highlight instantly.

## Context

[DESIGN.md](../DESIGN.md) Splits and tab drag, Tabs, Rail, Motion; `app-ui/src/shell/`
`motion.rs`, `tabs.rs` (tab strip), `split.rs` (split and tab drag), `content.rs` (panes),
`sidebar.rs` (rail); D-0045 (views are tabs), D-0049 (rail actions). The kit `TabBar`
takes only `Tab` children, so slot widths are driven per frame from motion state.

## Scope

In:

- Strip slot motion, computed from the strip's previous layout: a removed tab becomes an
  inert collapsing slot (width to zero) that the tabs after it follow; a tab that re-enters
  the strip grows from zero to its remembered width; a new tab fades in. A replaced
  note (same tab position, new path) stays instant.
- Split pane motion: opening grows the pane's share of the content area from zero, closing
  keeps the pane's content on screen while it shrinks, and the tab rejoins the strip only
  when the figure settles. Pane layout does not reflow during the motion.
- Reduced motion settles every figure immediately.
- Drop targets: the split drop zone highlights instantly, like the tree's folder targets,
  with the same fill and accent outline.
- DESIGN.md Motion and Splits sections updated to describe the new anatomy.

Out:

- Tab selection and content swaps stay instant (keystroke rule).
- Reordering tabs by dragging inside the strip.
- Rail button motion beyond what the strip and sidebar already do.
- The uncommitted Notes-cell fix in the main checkout (not on `main`).

## Acceptance criteria

- [ ] Closing or splitting out a main tab collapses its slot over ENTER and the following tabs slide without a jump.
- [ ] A tab that rejoins the strip grows back to its remembered width over ENTER.
- [ ] A new tab fades in over ENTER; a replaced note does not animate.
- [ ] Opening a split pane slides it in from its edge while the main pane narrows; closing it keeps its content until the figure settles.
- [ ] Reduced motion makes every slot and pane change land immediately.
- [ ] Split drop zone highlight is instant and matches the tree's drop target fill and outline.
- [ ] DESIGN.md Motion and Splits sections describe the new behaviour.
- [ ] Unit tests cover the eased figure and the strip plan (collapse, grow, fade, replacement).
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

UI evidence: run the app under the nested Xephyr recipe in README.md#ui-testing if it
starts; otherwise record that the visible evidence was skipped.

## Log

- 2026-12-16 agent: started; branch created from main in a separate worktree (the main
  checkout holds an unrelated uncommitted rail fix that this task leaves alone).

## Result

Filled when done.
