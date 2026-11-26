# D-0017: Task agenda

- Status: accepted
- Date: 2026-11-25
- Task: M3-005

## Context

The M3 gate requires tasks to round-trip and appear in the agenda. M3-001…M3-004 built
the task parser, index rows, Tasks pane, checkbox toggles and quick capture. M4 adds
calendar files, month/week views and events; no calendar store exists yet.

Stack §7 says tasks and follow-ups surface in the agenda. An agenda therefore has to be
useful with Markdown tasks alone, and extend to events later without a second task model.

## Decision

Add a third sidebar pane, `Agenda`, with a configurable `tasks::ToggleAgenda` action
(`ctrl-g` by default). It reuses the Tasks pane's throwaway index, row rendering,
selection and toggle path. A pure `agenda_groups(tasks, today)` helper groups open
(`todo`) tasks by their due date:

- `Overdue` — every due date before today, in due order;
- `Today` and `Tomorrow`;
- one group per later due date, labelled with the ISO date;
- `No due date` — open tasks without a due date, including scheduled-only tasks.

Done and cancelled tasks are excluded. The local civil date is read at render time, so a
running window crosses midnight without a restart. Arrow keys move through the rows the
current pane shows; Enter opens the source note through the existing dirty-buffer guard;
Space uses the existing toggle and the list refreshes afterwards.

## Consequences

The agenda ships with no new storage, date picker or task representation; it is the same
index read as the Tasks pane. It is intentionally compact in the sidebar and due-date
based. M4 can extend the same grouping with calendar events and add month/week views.
Scheduled-date grouping, custom ranges, filters and drag/drop are out of scope; upgrade
the grouping helper when events or scheduled dates need a first-class agenda. VTODO
mapping remains a separate task because it needs the calendar (calcard) boundary.
