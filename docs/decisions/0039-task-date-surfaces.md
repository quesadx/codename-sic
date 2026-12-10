# D-0039: One task pane and one shared date axis

- Status: accepted
- Date: 2026-12-10
- Task: M11
- Supersedes: D-0017
- Amends: D-0021

## Context

Tasks and Agenda were two panes over the same rows: Tasks grouped by project, Agenda
grouped by due date and also opened the calendar, hiding the note. The calendar day list
showed events only, and the month grid showed a multi-day event only on its start date.
The product claimed recurring events while only marking them.

## Decision

- One Tasks pane with a 26px `By project` / `By due` header. By project is the first-run
  default; the last grouping persists in `.sic/workspace.json` as `task_grouping`, and a
  missing or older file reads as By project. By due groups open tasks Overdue, Today,
  Tomorrow, each date, then No due date; closed tasks are hidden. By project shows every
  task grouped by project, closed tasks muted.
- `ctrl-t` opens Tasks; `ctrl-g` toggles the grouping. From another pane it opens Tasks
  in By due; from By due it switches to By project (and back). By due is a list and does
  not open the calendar grid. The `tasks::ToggleAgenda` action ID and `ctrl-g` stay; the
  label becomes "Tasks by due". `SidebarPane::Agenda` and `agenda_body` are deleted.
- Surface rule: Notes, Tasks, Projects and Links are lenses. Selecting one may load data
  and move focus but never changes the content surface. The Calendar rail cell is the one
  destination; it opens the calendar tab and leaves the note in its tab. Content changes
  only from an explicit open action (a note, a project, a palette result) or an explicit
  close (close control, tab close, `ctrl-shift-c`). Every lens path leaves
  `is_dashboard_open()` unchanged; when a dashboard is open, selecting Notes focuses the
  tree, not a hidden editor, and Escape from a lens returns to Notes without closing the
  dashboard.
- The Calendar Day list shows events and open tasks due that day: open due tasks, then
  all-day events, then timed events by time. A task marker toggles without opening the
  note; the row opens the source note; an event opens the editor. Closed tasks stay in By
  project. The day header counts open tasks and events. Loading tasks uses `load_tasks`,
  not project discovery; `refresh_tasks_if_visible` covers Calendar. Task and event load
  errors are independent. The sidebar's pinned New event is removed.
- Multi-day events render on every day they cover. `CalendarItem` stores the start and
  last covered date. All-day `DTEND` is exclusive; timed events exclude an end exactly at
  midnight; `EventEnd::Duration` resolves from the start; no end covers one day. A
  recurring multi-day event renders its stored occurrence's full span with `↻` on the
  start day. Recurrence expansion stays out of scope.
- PRODUCT and release notes do not claim recurring events, an agenda view or legacy
  projects until the code has them.

## Consequences

Tasks has one selection, one scroll handle, one empty state and one refresh path. The
Calendar Day list is the one place where a day's events and due tasks meet; the month grid
marks due days. The cost is one task load for calendar mode and month dots from the task
list, both on the existing in-memory index pass. By due hides closed tasks while By
project shows them muted; switching grouping clamps the selection and resets the scroll.
