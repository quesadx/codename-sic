---
id: M15-004
title: Tasks view in the main area
phase: M15
status: done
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

- [x] Tasks opens as a singleton tab from the rail and palette; `ctrl-t` and `ctrl-g` keep
      working.
- [x] Each filter selects the right tasks (Today and Overdue on due date, Upcoming after
      today, No date, Done); a project chip narrows to one project.
- [x] By project is a toggle on the same list, not a second view.
- [x] Filter and group choice survive a restart and a missing `workspace.json` reads as
      defaults.
- [x] Rows show title, due date, project and note together; the title never truncates
      before the metadata.
- [x] Toggling a task works from the row and writes atomically as today.
- [x] The sidebar Tasks pane is gone; the sidebar still shows the other panes.
- [x] X11 screenshots of the view at wide and narrow widths recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: started on the user's instruction. D-0047 is still `proposed` (as D-0045
  was for M15-003); nothing here contradicts it.
- 2026-12-12 agent: `Tab::Tasks(TasksView)` is a singleton tab. `SidebarPane::Tasks` and the
  pane's body, header and `empty_tasks` are gone; the rail keeps a Tasks cell between Notes and
  Calendar that opens the tab (`select_tasks`), and Tasks selected means the sidebar shows the
  notes tree. `ctrl-t` opens the tab, or from it returns to the note you are in (the tab stays
  in the strip); Escape does the same. `ctrl-g` from another tab opens Tasks as a flat list,
  inside it toggles the group-by. The palette's "Tasks by due" opens the flat list and "Group
  tasks by due" became "Ungroup tasks". Like the calendar, the Tasks keys, status cell, rail
  highlight and View-menu check only apply while the sidebar is on Notes (`tasks_surface`); a
  lens picked meanwhile takes them.
- 2026-12-12 agent: filters are `TaskFilter` in `app-runtime`: Today, Upcoming, Overdue and No
  date list open tasks by due date; Done lists every closed task (done and cancelled). There
  is no "All": the five filters are the plan's list. A missing field reads as Today. The group
  toggle is `TaskGrouping::{Project, Flat}`; a saved `"due"` reads as Flat. Both persist in
  `workspace.json` (`task_filter`, `task_grouping`) and the tab as `{"view":"tasks"}`; the
  project chip is not saved. Keys (Space, Enter, `d`, `shift-d`) and palette due commands act
  only on a task the view lists, so a filter can never aim a key at a hidden row.
- 2026-12-12 agent: the project chip and the row's project resolve through one lookup,
  `Projects::owner` (longest project folder containing the path), which `nearest_project_folder`
  now uses too. It reads the loaded `_project.md` markers today and the registry after M15-007,
  so neither the chip nor the rows change then. A chip on a project that vanished clears itself.
- 2026-12-12 agent: the shared item row is `shell/item_row.rs` (marker, title, `project - note`,
  date). Separator is ` - `, not the plan's `·`, because DESIGN fixes list metadata to ` - `.
  Both parts of a row's height and layout come from one estimate, `item_row_stacked`: when the
  title and metadata do not fit one line the metadata moves to a second line under the title
  instead of cutting the title short; a title only ellipsizes when it alone exceeds the line.
  The estimate uses fixed glyph widths because the virtual list needs every height up front.
  The first screenshot showed it too optimistic for the monospace font (title cut with the
  metadata still inline), so the widths were raised and re-shot. The project page and the
  calendar Day list keep their own rows until M15-006/007 move them onto this one.
- 2026-12-12 agent: tests. Ported `tasks_pane.rs` to `tests/tasks_view.rs`: the sidebar-pane
  tests now drive filters on the tab. New: filter selection (unit and UI), row text, stacked and
  one-line row heights, project chip and its clearing, filter and group surviving a restart, a
  missing workspace reading as Today / By project, the Tasks tab as one tab from rail, palette
  and keys, and its restore position. `item_row` has unit tests for the fit rule. 327
  `app-ui` tests and 33 `app-runtime` tests pass.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passed (formatting, clippy -D warnings, tests, doctests, unused
  dependencies, licences, task board, dependency policy), also after the glyph-width change. `graphify update .` refreshed the code graph; the semantic doc
  pass of `/graphify . --update` was not run (full LLM extraction, as in M15-003's log).
- 2026-12-12 agent: X11 evidence under Xephyr `:177` on a seeded vault (two course projects,
  an inbox), screenshots in
  `/tmp/claude-1000/-home-quesadx-github-codename-sic/cb2dd6cf-365a-4d79-be8b-695ab1b74343/scratchpad/shots/`:
  - `wide-restored-today.png`: 1200 px, after a restart: the Tasks tab restored and selected on
    Today, grouped by project, a long title whole with `Compilers - Week 3 - 12 Dec` under it,
    short rows with the metadata at the right edge.
  - `wide-overdue.png`: the Overdue filter selected, one row, `Email the TA`, `Compilers - Week 3
    - 10 Dec`; `.ksic/workspace.json` holds `"task_filter": "overdue"`.
  - `narrow-overdue.png`: 640 px: the toolbar wraps onto three lines, rows with metadata stack
    it under the title, `Call mom` stays on one line.
  - `wide-today.png`: the first build, kept as the before of the glyph-width fix: the long title
    ended in an ellipsis with the metadata still beside it.

## Result

Tasks is a main-area tab with the Today / Upcoming / Overdue / No date / Done filters, a project
chip, a By project toggle and the capture action; the filter and group persist in
`workspace.json`, and the sidebar Tasks pane is gone. Rows are the new shared item row (marker,
title, `project - note`, date) and keep the whole title, moving the metadata under it when both
do not fit. Toggling, opening, due dates and the keys work from the tab as they did from the
pane. 327 `app-ui` tests and the full check pass; screenshots at wide and narrow widths.

Follow-ups, already planned: M15-005 adds the date picker and natural input; M15-006, 007 and
009 move the Day list, project page and Home onto `item_row` (the project page and Day list
still use their own rows); M15-007 swaps `Projects::owner` to the registry. D-0047 is still
`proposed`; it needs the user's acceptance.
