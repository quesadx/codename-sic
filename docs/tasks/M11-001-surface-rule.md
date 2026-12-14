---
id: M11-001
title: Surface rule and one Tasks pane
phase: M11
status: done
depends_on: []
branch: task/M11-001-surface-rule
---

## Goal

Make the lens rule real and merge Tasks and Agenda into one pane. Notes, Tasks, Projects
and Links become lenses: selecting one may load data and move focus, but never replaces
the open note or closes the calendar/project surface. Tasks gains a 26px By project / By
due header, persisted in `.sic/workspace.json`; the Agenda pane, its body, scroll handle,
action handling and menu entries are deleted.

## Context

- The plan is [plans/markdown-first.md](../archive/plans/markdown-first.md), step 1; the decision
  is [D-0039](../decisions/0039-task-date-surfaces.md).
- Today `show_task_pane`, `show_projects`, `show_links` and `show_notes` set
  `showing_view = false`, and Agenda opens the calendar. Selecting a lens therefore hides
  the dashboard, and Agenda is a second list over the same tasks.
- `AgendaGroup` / `agenda_groups` already produce the Overdue / Today / Tomorrow / date /
  No due date groups; they become the By due grouping.

## Scope

In: `app-ui/src/shell/{mod,sidebar,tasks,panes,render,status_bar,calendar,top_bar,palette,tests}.rs`,
`app-runtime/src/workspace.rs`, `docs/DESIGN.md` surface text, this task file.

Out: project page diet (M11-002), calendar Day list tasks and month dots (M11-003),
multi-day spans (M11-004).

## Acceptance criteria

- [x] The rail has five cells; `SidebarPane::Agenda`, `agenda_body`, `agenda_scroll` and
      `show_agenda` are gone.
- [x] Tasks shows a 26px `By project` / `By due` header in every state, including empty
      and error.
- [x] By project groups every task by project folder with closed rows muted and **No
      project** last; By due groups only open tasks Overdue, Today, Tomorrow, each date,
      then No due date.
- [x] A missing or older `workspace.json` reads as By project; the last grouping
      persists; switching grouping clamps the selection and resets the list scroll.
- [x] `ctrl-t` opens Tasks; `ctrl-g` opens Tasks in By due from another pane, toggles
      between the groupings inside Tasks, and never opens the calendar.
- [x] The `tasks::ToggleAgenda` action id and `ctrl-g` stay; the label reads "Tasks by
      due". The View menu drops Agenda and the palette lists Tasks by due and both
      groupings.
- [x] Selecting Notes, Tasks, Projects or Links while a calendar or project surface is
      open leaves that tab selected and `is_dashboard_open()` true; selecting Notes
      focuses the tree, not a hidden editor; Escape returns to Notes without closing the
      surface; `ctrl-shift-c` closes the calendar through `close_calendar`.
- [x] By due's empty state says "No open tasks" and offers "Show all tasks" when By
      project has closed tasks.
- [x] Tests cover the surface rule, grouping persistence, clamping, and the empty state;
      `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c cargo test -p app-runtime workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M11-001-surface-rule`. `SidebarPane::Agenda`,
  `agenda_body`, `agenda_scroll` and `show_agenda` are deleted; the rail is five cells.
- 2026-12-10 agent: Tasks has one 26px grouping header in every state. By project uses
  `Projects::task_groups`; By due uses `due_groups` over open tasks and the same
  `TaskGroup`/row renderer. Selection follows rendered row order and the one
  `task_scroll`; switching grouping clamps and scrolls to the top.
- 2026-12-10 agent: `TaskGrouping` is saved as `task_grouping` in
  `.sic/workspace.json`; a missing field reads By project. `ctrl-g` opens By due from
  another pane and toggles inside Tasks; it never opens the calendar. The action id stays
  `tasks::ToggleAgenda`.
- 2026-12-10 agent: the lens paths no longer write `showing_view` or clear the dashboard.
  `show_notes` focuses the shell when a dashboard is open; `toggle_calendar` closes
  through `close_calendar`. The View menu drops Agenda; the palette lists Tasks by due
  and both grouping commands.
- 2026-12-10 agent: tests: `lenses_never_change_the_calendar_surface` walks all four
  lenses, Escape and `ctrl-shift-c`; `ctrl_g_toggles_the_grouping_without_opening_the_calendar`
  checks persistence and clamping; `empty_by_due_offers_the_closed_tasks` covers the
  empty state. app-ui has 212 tests.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. Tasks is one pane with a persisted By project / By due header, and the rail is five
cells. By project is the inventory (closed tasks muted); By due is the plan (open tasks
only, grouped Overdue / Today / Tomorrow / date / No due date) and never opens the
calendar. Notes, Tasks, Projects and Links are lenses: they keep the open calendar or
project surface and the note in its tab, Escape returns to the Notes tree, and only
`ctrl-shift-c` or the view's close control closes the calendar. Verification: 212 app-ui
tests and the full check pass.
