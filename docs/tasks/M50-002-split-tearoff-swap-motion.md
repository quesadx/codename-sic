---
id: M50-002
title: Split tear-off and tab swap on the strip figure
phase: M50
status: todo
depends_on: [M50-001]
branch: ""
---

## Goal

Tearing a split tab off into a new window and swapping a main tab with the split tab
move on the same figure as the rest of the strip, so no split change in the window jumps.

## Context

[DESIGN.md](../DESIGN.md) Splits and tab drag, Motion; `app-ui/src/shell/split.rs`
(`tear_off_tab`, `swap_with_split`), `strip.rs` (the strip's frame plan, which already
collapses a tab that leaves the strip and grows one that rejoins it). M50-001 set the
figure and the split exit.

## Scope

In:

- Tear-off of a split tab: keep the split pane on the figure while the tab leaves the
  window, then open the new window at the drop point.
- Swap of a main tab with the split tab: the two slots and the split pane's content swap
  on the figure, without a jump in the neighbouring tabs.

Out:

- Tear-off of a main tab (already animates through the strip's collapse).
- Changing the new window's opening behaviour.

## Acceptance criteria

- [ ] Tearing a split tab off keeps the pane on the figure until the tab's window opens, with no jump in the source window.
- [ ] Swapping a main tab with the split tab animates both slots without moving the neighbouring tabs by more than the width difference.
- [ ] Tests cover both paths (GPUI tests stepping the test clock).
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-16 agent: created as the follow-up to M50-001.

## Result

Filled when done.
