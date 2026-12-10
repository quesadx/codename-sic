---
id: M5-004
title: Project board and timeline views
phase: M5
status: done
depends_on: [M5-002, M5-003]
branch: task/M5-004-project-board
---

> Superseded by M10-002a: the List/Board/Timeline switch, milestones and the timeline
> are removed; the project page lists the folder's tasks and notes.

## Goal

Give the project dashboard the list, board and timeline views the product promises: the
same project tasks as a list, grouped by status in a kanban board, and its milestones on
a date axis.

## Context

- PRODUCT.md "Projects": list, kanban and timeline views.
- M5-002 renders the project dashboard and its task list; M5-003 adds repo snapshots.
- Tasks come from `Index::tasks` with a `project` filter; milestones from M5-001.
- D-0017's keyboard-first, one-pane layout; no drag and drop in this task.

## Scope

In:

- Dashboard view switch: `list` (default, M5-002), `board` and `timeline`, toggled by a
  key (`v` cycles; the status bar names the current view). The project selection and
  repo section stay visible in all three.
- Board: the project's tasks in three columns (`todo`, `done`, `cancelled`) in the
  task order already used by the list. Each card shows title, due date and priority.
  The dashboard scrolls as one; columns share that scroll. An empty project shows one
  empty state.
- Timeline: a three-month window starting at the earliest milestone, with milestones
  placed under their month; undated milestones are listed below. Done milestones are
  visually distinct. The axis labels use `YYYY-MM`; no zoom or drag.
- Keys: left/right (or `[`/`]`) move the timeline window by one month when it overflows;
  up/down keep the task selection in list/board and move between milestones in timeline.
  Enter still opens a task's source note; escape still closes the dashboard.
- Tests: list/board/timeline switching, column grouping and order, empty project,
  milestone placement and undated fallback, keyboard movement, and a view switch that
  keeps the project and selection.
- No new decision record unless the view model departs from M5-002.

Out:

- Drag and drop, status writing from the board, configurable columns, filters.
- Editing or creating milestones from the dashboard.
- Timeline zoom, dependencies between milestones, gantt bars for tasks.
- Rendering tasks of all projects in one board.

## Acceptance criteria

- [x] `v` cycles list → board → timeline and back; the status bar names the view and the
      project selection is preserved.
- [x] The board shows every project task once, in the right status column, in the same
      order as the list.
- [x] The timeline places dated milestones by month with done ones marked; undated
      milestones are listed separately; an empty project has a clear empty state.
- [x] Keyboard navigation works in every view and Enter still opens task notes.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m5-004-config nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m5-004-vault
nix develop -c ./scripts/check.sh
```

Record the fixture project, milestone dates and task statuses, plus what each view showed.

## Log

- 2026-11-25 agent: cut from the PLAN M5 order after M5-002.
- 2026-11-26 agent: started on branch `task/M5-004-project-board`; timeline window fixed
  at three months from the earliest milestone, and board columns share the dashboard
  scroll.
- 2026-11-26 agent: added `ProjectView` and `v` cycling. The board groups the project's
  tasks into Todo/Done/Cancelled columns with title, due date and priority cards; the
  timeline shows three month columns from the earliest milestone, marks done milestones,
  lists undated ones under `No date`, and moves with left/right or `[`/`]`. Up/down move
  between dated milestones in timeline mode and keep the task selection in list/board;
  Enter still opens the selected task. The status bar appends `list`, `board` or
  `timeline`; the hint names `v view`.
- 2026-11-26 agent: `cargo test -p app-ui` 68/68. New tests cover board grouping and
  selection, the three-month year boundary, milestone sorting/selection, timeline
  movement, undated milestones, the empty project, Enter on a board card, and the view
  label in the status bar.
- 2026-11-26 agent: X11 run with a project holding three milestones and a task per
  status. `/tmp/opencode/m5-004-board.png` shows `Todo · 1 task`, `Done · 1 task`,
  `Cancelled · 1 task`, the due/priority card and `1 project · board`;
  `/tmp/opencode/m5-004-timeline.png` shows `2026-12`/`2027-01`/`2027-02`, Model selected,
  done Ship, `No date` Later and `1 project · timeline`.
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy, 231 nextest tests (1
  skipped), doctests, machete, deny, audit and the dependency policy.

## Result

The project dashboard now has three views. `v` cycles list → board → timeline; the
status bar names the current view and the project/task selection survives the switch.
The board puts every project task in exactly one status column in the existing task
order, with due date and priority on each card. The timeline shows a three-month window
from the earliest milestone, places dated milestones by month, marks done ones, lists
undated milestones under `No date`, and shifts a month at a time with left/right or
`[`/`]`. Up/down moves between dated milestones in timeline mode and between tasks
elsewhere; Enter opens task notes in all views, and an empty project explains itself.

Follow-ups: M5-005 adds forge follow-ups to the same dashboard. Drag/drop, column
configuration, milestone editing, task creation from the board and timeline zoom remain
out of scope.
