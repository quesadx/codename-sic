---
id: M15-009
title: Home tab, right panel and five-cell rail
phase: M15
status: doing
depends_on: [M15-007]
branch: task/M15-009-home-panel-rail
---

## Goal

Home answers "what now?", Backlinks and Outline move to a right panel, the rail has five
cells and the Links pane is deleted. After this the app lands on Home when no tabs
restore.

## Context

- Home: Today (tasks due today or overdue, plus events), the Inbox card (open undated
  items from the vault inbox with toggle, date picker and open-source), recent projects,
  recent notes and a quiet footer link to the Garden. No pinning.
- Rail: Notes (toggles the sidebar), Home, Tasks, Calendar, Projects. Garden is palette
  only plus the Home link.
- Right panel: Backlinks and Outline for the active note; hidden, not closed, on a view
  tab, and it returns with the same state.
- It lands last because every view must exist (D-0045).

## Scope

In: the Home tab, the empty-state default, the Inbox card, the right panel, the rail
change, deleting the Links pane, the Garden palette entry and Home link, tests.

Out: pinning, new views, editor changes.

## Acceptance criteria

- [ ] With no restorable tabs the app opens Home; with restored tabs it does not override
      them; Home is one rail click away.
- [ ] Home shows Today, the Inbox card, recent projects, recent notes and the Garden link,
      all using the shared item row where items appear.
- [ ] The Inbox card toggles done, sets a date through the picker and opens the source.
- [ ] The rail has exactly five cells; Garden opens from the palette and the Home link.
- [ ] Backlinks and Outline show in a right panel for the active note and hide on view
      tabs, returning with the same open/closed state.
- [ ] The Links pane is gone; the old action names alias.
- [ ] X11 screenshots of Home, the right panel and the rail recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
