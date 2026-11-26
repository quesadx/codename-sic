---
id: M3-005
title: Task agenda
phase: M3
status: doing
depends_on: [M3-004]
branch: task/M3-005-agenda
---

## Goal

Add the M3 agenda: a sidebar Agenda tab groups open tasks by due date — Overdue, Today,
Tomorrow, one group per later date, then No due date — so the tasks captured and indexed
in M3-001…M3-004 can be read as a schedule. Selecting a row opens its source note through
the existing dirty-buffer guard; the existing Space toggle keeps working. This closes the
M3 gate ("tasks appear in the agenda") without adding calendar events.

## Context

- Stack §7: tasks are Markdown checkboxes; views read the index; follow-ups surface in
  the agenda. Product v0.2: tasks and agenda.
- D-0014 (task model, ISO dates), D-0015 (throwaway view index), D-0016 (capture).
- M3-002/M3-003 built the Tasks pane, row rendering, selection and toggle; this task
  reuses them rather than adding a second task reader.
- PLAN order after M3-004: VTODO mapping and the agenda. The agenda is the gate item;
  VTODO mapping has no CalDAV consumer until M4, so it stays a follow-up.

## Scope

In:

- `app-ui`: a third sidebar pane `Agenda` with a clickable tab and a configurable
  `tasks::ToggleAgenda` action (`ctrl-g` default). Showing it loads tasks with the same
  off-thread throwaway index as the Tasks pane.
- A pure `agenda_groups(tasks, today)` helper: include open (`todo`) tasks only, keep the
  tasks-pane order (due, path, source), and emit Overdue, Today, Tomorrow, each later
  due date, then No due date. Done and cancelled tasks never appear.
- Reuse `task_row`, selection and `open_task`; up/down/home/end move only through rows
  visible in the current pane, Enter or a click opens the source note, Space reuses the
  M3-003 toggle and its dirty/stale guards. A row that leaves the agenda after a toggle
  is dropped and the selection moves to the next visible row.
- Status bar counts open tasks while the Agenda tab is active.
- Tests: grouping order and exclusions, navigation skipping hidden done tasks, opening
  a note, empty vault and index error, agenda refresh after capture/save/toggle.
- Update the task board, README keymap example, D-0013 action table and a short decision
  record (sidebar agenda, due-date grouping, scheduled-only tasks under No due date).

Out:

- Calendar events, month/week views, scheduled-date grouping or a separate agenda date
  picker (M4).
- Task filters, search, editing metadata, drag/drop or writes unique to the agenda.
- VTODO mapping, a persistent index, file watching or CLI changes.

## Acceptance criteria

- [ ] `ctrl-g` (configurable) opens an Agenda tab; open tasks appear under Overdue,
      Today, Tomorrow, later dates and No due date, in that order.
- [ ] Done and cancelled tasks are absent; an undated open task appears last.
- [ ] Up/down/home/end move through agenda rows only; Enter or a click opens the source
      note and a dirty buffer still refuses the switch.
- [ ] A task due today is under Today, an overdue task under Overdue, and tomorrow's
      task under Tomorrow.
- [ ] The Agenda refreshes after capture, save or toggle; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m3-005-config nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m3-005-vault
nix develop -c ./scripts/check.sh
```

Record the fixture (relative dates around the run day), observed groups and order, the
navigation path, the opened note, the dirty refusal, the toggle refresh and the desktop
launch result in the log.

## Log

- 2026-11-25 agent: cut from the PLAN order after M3-004 as the remaining M3 gate item;
  started on branch `task/M3-005-agenda`.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
