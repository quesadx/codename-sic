# M8-006 — UI flow completion

- id: M8-006
- title: UI flow completion
- phase: M8
- status: doing
- depends_on: []
- branch: task/M8-006-ui-flow

## Goal

Make every workspace view reachable, complete and consistent in the existing
snapped/solid editor chrome, studied against Zed's UI: the calendar becomes a real
sidebar pane and content surface instead of a keycombo-only mode, each view gains its
missing primary action, empty state and way back, and the command palette, tab strip
and status bar cover the same set of places.

No new dependency, no GPUI outside `app-ui`, no data-format change. Zoom, keymap
names and persisted file formats stay as they are.

## Findings this task fixes

1. The calendar has no visible entry point: it is absent from the sidebar toolbar,
   while Agenda reuses the Calendar icon. Only `ctrl-shift-c`, View > Calendar and the
   palette reach it.
2. Pane switching and content disagree: Tasks or Links leave the calendar open as the
   content, and Notes clears the calendar but not the project dashboard.
3. Calendar selection has no effect beyond a highlight; no day detail, no visible New
   event, and a missing `calendar/` folder is a dead-end message.
4. The palette lists ten commands and omits every pane and New event.
5. Empty content states offer no action; a vault with no open note cannot start one
   from the content pane.
6. The project dashboard has no visible back control and repeats its title in the body.
7. The tab strip has no new-tab affordance and is capped at 15rem, so the Raw/Preview
   cell floats mid-window instead of hugging the right edge.
8. The status bar has no caret position and no calendar/dashboard context.

## Scope

In: `app-ui/src/shell/**`, `docs/DESIGN.md`, `README.md`, this task file. Out: data
formats, keybinding names, remote sync, tab safety (M8-002).

## Acceptance

- [ ] Calendar is a sixth sidebar pane with a CalendarDays icon; Agenda uses a list icon.
- [ ] Selecting any pane leaves exactly that pane's content surface; leaving Calendar
      or Projects closes their surface.
- [ ] Calendar sidebar shows the selected day's events; clicking a row opens its editor.
- [ ] Calendar header exposes New event; the empty calendar invites a first event.
- [ ] Palette lists notes, tasks, agenda, calendar, projects, new event and the existing
      commands; the top bar exposes the quick switcher.
- [ ] No-note and no-vault content states offer their next step.
- [ ] Tab strip covers the full width and carries a new-note control.
- [ ] Project dashboard has a header with a back control and view switches.
- [ ] Status bar reports caret line/column and calendar/dashboard context.
- [ ] `nix develop -c ./scripts/check.sh` green; UI evidence under X11.

## Log

- 2026-12-08: started; audit of the shell, calendar, palette and Zed's `ui` crate
  (tab bar height, dock buttons, panel headers).
