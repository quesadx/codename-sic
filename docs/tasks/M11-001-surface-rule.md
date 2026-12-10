---
id: M11-001
title: Surface rule and one Tasks pane
phase: M11
status: doing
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

- The plan is [plans/markdown-first.md](../plans/markdown-first.md), step 1; the decision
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

- [ ] The rail has five cells; `SidebarPane::Agenda`, `agenda_body`, `agenda_scroll` and
      `show_agenda` are gone.
- [ ] Tasks shows a 26px `By project` / `By due` header in every state, including empty
      and error.
- [ ] By project groups every task by project folder with closed rows muted and **No
      project** last; By due groups only open tasks Overdue, Today, Tomorrow, each date,
      then No due date.
- [ ] A missing or older `workspace.json` reads as By project; the last grouping
      persists; switching grouping clamps the selection and resets the list scroll.
- [ ] `ctrl-t` opens Tasks; `ctrl-g` opens Tasks in By due from another pane, toggles
      between the groupings inside Tasks, and never opens the calendar.
- [ ] The `tasks::ToggleAgenda` action id and `ctrl-g` stay; the label reads "Tasks by
      due". The View menu drops Agenda and the palette lists Tasks by due and both
      groupings.
- [ ] Selecting Notes, Tasks, Projects or Links while a calendar or project surface is
      open leaves that tab selected and `is_dashboard_open()` true; selecting Notes
      focuses the tree, not a hidden editor; Escape returns to Notes without closing the
      surface; `ctrl-shift-c` closes the calendar through `close_calendar`.
- [ ] By due's empty state says "No open tasks" and offers "Show all tasks" when By
      project has closed tasks.
- [ ] Tests cover the surface rule, grouping persistence, clamping, and the empty state;
      `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c cargo test -p app-runtime workspace
nix develop -c ./scripts/check.sh
```

## Log

## Result
