---
id: M3-005
title: Task agenda
phase: M3
status: done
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

- [x] `ctrl-g` (configurable) opens an Agenda tab; open tasks appear under Overdue,
      Today, Tomorrow, later dates and No due date, in that order.
- [x] Done and cancelled tasks are absent; an undated open task appears last.
- [x] Up/down/home/end move through agenda rows only; Enter or a click opens the source
      note and a dirty buffer still refuses the switch.
- [x] A task due today is under Today, an overdue task under Overdue, and tomorrow's
      task under Tomorrow.
- [x] The Agenda refreshes after capture, save or toggle; `./scripts/check.sh` passes.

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
- 2026-11-25 agent: added `SidebarPane::Agenda`, a third tab and a configurable
  `tasks::ToggleAgenda` (`ctrl-g`). `agenda_groups` filters to open tasks, groups them by
  ISO due date into Overdue/Today/Tomorrow/later/No due date and keeps the Tasks order.
  Rendering reuses `task_row`; `visible_task_indices` + `clamp_task_selection` keep
  arrow keys and the selection on rows the agenda actually shows. Enter and Space reuse
  the existing open/toggle paths. Showing or saving/capturing while the agenda is visible
  reloads it; the status bar counts open tasks. D-0017 records the choices.
- 2026-11-25 agent: `cargo test -p app-ui` passes 44/44. New tests cover grouping order
  and closed-task exclusion, the pure fixed-date fixture, tab navigation and opening a
  note, the hidden-row navigation, toggle refresh with selection clamping, capture and
  save refresh, and the empty/error agenda states.
- 2026-11-25 agent: `nix develop -c cargo clippy -p app-ui --all-targets -- -D warnings`
  passes; `cargo fmt --all` applied.
- 2026-11-25 agent: X11 evidence under a nested Xephyr display (`:2`), because the host
  GNOME/Wayland session left the app frame on desktop 1 and xdotool could not warp the
  pointer or deliver keys to the XWayland client. Fixture
  `/tmp/opencode/sic-m3-005-vault`: `alpha.md` with overdue `2026-11-23`, today
  `2026-11-25` (project app) and done `2026-11-24`; `folder/beta.md` with tomorrow
  `2026-11-26`, later `2026-11-28` (repo sic), no due date and cancelled `2026-11-25`.
  `ctrl-g` showed Overdue, Today, Tomorrow, 2026-11-28 and No due date with 5 open tasks;
  done and cancelled were absent. Down selected the today task; End selected the no-due
  task; Enter opened `folder/beta.md`. Reopening the agenda kept the no-due selection;
  Space wrote `[x]` to `folder/beta.md` (SHA-256 `8bcb719f…` → `d85119ef…`), removed the
  No due date group, kept 4 open tasks and moved the selection to the later task.
  `ctrl-n` captured `captured from desktop` into `Inbox.md` (exact bytes
  `- [ ] captured from desktop\n`, SHA-256 `116c793c…`); it appeared under No due date and
  the status read 5 open tasks. Typing ` EDITED` in the open beta note then Home + Enter in
  the agenda showed `Unsaved changes: save before switching.`, kept `folder/beta.md` open
  and left both disk hashes unchanged (`c217f486…`, `d85119ef…`). Screenshots:
  `/tmp/opencode/sic-m3-005-notes.png`, `-agenda.png`, `-agenda-selected.png`,
  `-agenda-end.png`, `-opened.png`, `-toggled.png`, `-captured.png`, `-dirty.png`; log
  `/tmp/opencode/sic-m3-005-x11.log`. A Wayland run stayed alive for the 10-second timeout
  with only the known font/Vulkan warnings (`/tmp/opencode/sic-m3-005-wayland.log`,
  exit 124).
- 2026-11-25 agent: `nix develop -c ./scripts/check.sh` passes fmt, clippy, nextest
  (135 passed, 1 skipped), doctests, machete, deny, audit, task board and dependency
  policy. Audit reports the existing nine allowed unmaintained-crate warnings and no
  vulnerabilities.

## Result

The agenda is live as a third sidebar tab (`ctrl-g`, configurable). `agenda_groups` turns
the same throwaway task index into Overdue, Today, Tomorrow, later-date and No due date
groups, includes open tasks only and keeps the Tasks order. Arrow keys move through the
visible rows, Enter/click opens the source note behind the existing dirty guard, and Space
reuses the byte-exact toggle; the list refreshes after toggles, saves and captures, with
the selection clamped to a visible row. Status counts open tasks. This meets the M3 gate.
Follow-ups: VTODO mapping needs the `calcard`/`app-calendar` boundary from M4; scheduled
dates, filters, calendar events and month/week agenda views remain out of scope (D-0017).
