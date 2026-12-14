---
id: M15-009
title: Home tab, right panel and five-cell rail
phase: M15
status: done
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

- [x] With no restorable tabs the app opens Home; with restored tabs it does not override
      them; Home is one rail click away.
- [x] Home shows Today, the Inbox card, recent projects, recent notes and the Garden link,
      all using the shared item row where items appear.
- [x] The Inbox card toggles done, sets a date through the picker and opens the source.
- [x] The rail has exactly five cells; Garden opens from the palette and the Home link.
- [x] Backlinks and Outline show in a right panel for the active note and hide on view
      tabs, returning with the same open/closed state.
- [x] The Links pane is gone; the old action names alias. (Links never had an action or
      keymap name, so there was nothing to alias; the pane's only entry was its rail cell.)
- [x] X11 screenshots of Home, the right panel and the rail recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: started on `task/M15-009-home-panel-rail`.
- 2026-12-12 agent: `Tab::Home` is a singleton view (`ViewEntry::Home` saved in
  `workspace.json`). A vault with nothing to restore, at launch and on a vault switch,
  opens Home; restored tabs are never overridden. `shell/home.rs`: Today (events, then open
  tasks due today or overdue), the Inbox card (open undated tasks of the `inbox` setting,
  shared item row plus a date button that opens the shared picker, the marker toggles,
  the row opens the source), recent projects (activity order, from the existing list),
  recent notes (one background stat pass per entry, newest first) and the quiet
  `Open garden` link. Each list shows 8 rows then `n more in Tasks`.
- 2026-12-12 agent: right panel (`shell/panel.rs`): Backlinks and Outline for the note
  you are in, toggled from View > Backlinks and outline or the palette (`Toggle backlinks
  and outline`); the open state is `right_panel` in the layout file, so it hides on any
  view tab and returns unchanged. Outline is an ATX line scan (shortcut: no setext),
  click jumps the caret. Backlinks follow the active note on every tab switch.
- 2026-12-12 agent: `SidebarPane` and the `pane` field are deleted: the sidebar is the
  Notes tree only. The rail is five cells (Notes toggles the sidebar, Home, Tasks,
  Calendar, Projects); the Links and Garden cells, the sidebar toggle and the two create
  cells are gone (New note/folder stay in the palette, the File menu and `ctrl-shift-n`).
  Garden is `Open garden` in the palette plus the Home link. Added Lucide `house.svg`.
- 2026-12-12 agent: tests. Most shell tests predate Home and expect the first note open, so
  the helpers set `START_ON_FIRST_NOTE` (test-only, thread-local) and `open_home_shell`
  starts as the app does. Rewrote the Links, rail and Garden-cell tests for the panel, the
  five cells and the palette; added `tests/home.rs` (8 tests) and unit tests for `outline`,
  `recent_notes` and the layout key. `cargo test -p app-ui`: 351 passed.
- 2026-12-12 agent: X11 (Xephyr :177, 1440x900, isolated XDG dirs) screenshots, in
  `/tmp/claude-1000/-home-quesadx-github-codename-sic/f18db265-dfd5-424d-b0c2-570d6c36af7a/scratchpad/`:
  `home.png`/`home2.png` (Home on first launch, five-cell rail, Today, Inbox, projects,
  notes, garden link), `panel.png` (Backlinks beside alpha), `outline.png` (Outline),
  `home-hidden-panel.png` (panel hidden on the Home tab, sidebar unchanged). A row looked
  selected on Home in the first shot; fixed by not selecting rows there.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passed. `graphify update .` refreshed
  the code graph; the semantic `/graphify . --update` pass for doc edits was not run (an
  LLM extraction over untracked, non-authoritative output).

## Result

Home is the empty-state tab, the right panel replaces the Links pane, the rail has five
cells and the sidebar is the Notes tree. Deliberate limits: no keybinding for the right
panel (View menu and palette only); the Outline is a line scan without setext headings;
Home event rows open the Calendar on today rather than the event form, which lives in the
Calendar tab; backlink rows are click-only now that the panel does not own the keys.
DESIGN still describes the old rail and panes until M15-011. Next: M15-010.
