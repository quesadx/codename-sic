---
id: M15-004
title: Tasks view in the main area
phase: M15
status: doing
depends_on: [M15-003]
branch: task/M15-004-tasks-view
---

## Goal

Tasks is a main-area tab with filters and a project chip, built on the shared item row.
The sidebar Tasks pane is removed. D-0047 must be accepted before this starts.

## Context

- Filters: Today, Upcoming, Overdue, No date, Done; By project is a group-by toggle. This
  replaces the By project / By due header (D-0039). Filter and group persist in
  `workspace.json`.
- The project chip is fed by the one project-lookup function. It reads `_project.md`
  today and the registry after M15-007, so the chip needs no change then.
- The shared item row (marker, title, `project · note`, date) starts here with tasks;
  M15-006, 007, 009 and 010 reuse it. The title never truncates before the metadata, which
  wraps below at narrow widths.

## Scope

In: the Tasks view tab, filters, project chip, group-by toggle, the shared item row
component (tasks), removing the sidebar Tasks pane, persisting the choices, tests.

Out: `due:` parsing and capture (M15-005), the date picker, the calendar Day list,
events in the row.

## Acceptance criteria

- [ ] Tasks opens as a singleton tab from the rail and palette; `ctrl-t` and `ctrl-g` keep
      working.
- [ ] Each filter selects the right tasks (Today and Overdue on due date, Upcoming after
      today, No date, Done); a project chip narrows to one project.
- [ ] By project is a toggle on the same list, not a second view.
- [ ] Filter and group choice survive a restart and a missing `workspace.json` reads as
      defaults.
- [ ] Rows show title, due date, project and note together; the title never truncates
      before the metadata.
- [ ] Toggling a task works from the row and writes atomically as today.
- [ ] The sidebar Tasks pane is gone; the sidebar still shows the other panes.
- [ ] X11 screenshots of the view at wide and narrow widths recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
