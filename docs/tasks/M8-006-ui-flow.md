---
id: M8-006
title: UI flow completion
phase: M8
status: done
depends_on: []
branch: task/M8-006-ui-flow
---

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
4. The palette lists ten commands and omits every pane and New event; with fourteen it
   clips a row in half at the default height.
5. Empty content states offer no action; a vault with no open note cannot start one
   from the content pane, and a missing vault names only the CLI argument.
6. The project dashboard has no visible back control and repeats its title in the body.
7. The tab strip has no new-tab affordance; starting a note depends on the palette or a
   shortcut.
8. The status bar has no caret position and no calendar/dashboard context.
9. Pane error states show the error but no recovery action.
10. Timed calendar events are tinted with the accent, which is reserved for state;
    calendar and project headers clip instead of wrapping in a narrow content pane.

## Scope

In: `app-ui/src/shell/**`, `app-ui/src/lib.rs`, `app-ui/assets/icons/`,
`docs/DESIGN.md`, `README.md`, `docs/PLAN.md`, this task file. Out: data formats,
keybinding names, remote sync, tab safety (M8-002).

## Acceptance

- [x] Calendar is a sixth sidebar pane using the kit's calendar icon; Agenda uses the
      app's list-todo icon.
- [x] Selecting any pane leaves exactly that pane's content surface; leaving Calendar
      or Projects closes their surface.
- [x] Calendar sidebar shows the selected day's events; clicking a row opens its editor.
- [x] Calendar header exposes New event; the empty calendar invites a first event and
      names where events are saved.
- [x] Palette lists notes, search, tasks, agenda, calendar, projects, new event and the
      existing commands; the top bar exposes the quick switcher.
- [x] No-note and no-vault content states offer their next step.
- [x] Tab strip carries a new-note control; the Tasks pane pins Capture task.
- [x] Project dashboard has a 34px header with back, title/status, view switches and
      close; Escape still returns to the note.
- [x] Status bar reports caret line/column and calendar/dashboard context.
- [x] Pane load errors offer Retry; the calendar error does too.
- [x] Palette rows end on a whole row; calendar/project headers wrap in a narrow pane;
      the window has a 640×480 minimum.
- [x] `nix develop -c ./scripts/check.sh` green; UI evidence under X11.

## Verification

```
nix develop -c cargo nextest run -p app-ui        # 132 passed
nix develop -c ./scripts/check.sh
XDG_STATE_HOME=/tmp/sic-m8-006-state SIC_CONFIG_DIR=/tmp/sic-m8-006-config \
  env -u WAYLAND_DISPLAY ./target/debug/app-ui /tmp/sic-polish-vault
```

X11 evidence (captured with ImageMagick `import`): `/tmp/sic-006-cal5.png` (calendar
pane and day list), `/tmp/sic-006-zoom-cal.png` (150% zoom, 30rem sidebar: wrapped
calendar header and day list), `/tmp/sic-006-zoom-proj2.png` (project dashboard header
at the same stress size), `/tmp/sic-006-pal4.png` (the full command list ends on a whole
row), `/tmp/sic-006-tasks.png` (Agenda now has its own icon).

## Log

- 2026-12-08: started; audit of the shell, calendar, palette and Zed's `ui` crate
  (32px tab bar, dock buttons with tooltips and toggle actions, panel headers with
  title and actions).
- 2026-12-08: added the Calendar pane plus its selected-day list; made the pane the
  single owner of the content surface; added New event to the grid header and the
  sidebar; empty calendar now starts the first event.
- 2026-12-08: expanded the palette to 14 commands (navigation first, then actions),
  added the top-bar Go to note control and the tab-strip New note button; added a
  caret cell, calendar/dashboard status cells and a Retry action on every pane error.
- 2026-12-08: rebuilt the project dashboard header and moved its title out of the body;
  gave both surface headers a wrapping layout, set a 640×480 window minimum, and
  removed the accent from timed events (one accent = state).
- 2026-12-08: tests: 132 in `app-ui` (new coverage for the calendar pane, palette
  navigation, top-bar/tab prompts, project back and the status caret). `check.sh`
  green.
- 2026-12-08: rebased onto `origin/main` (the M8-005 status-bar cell heights); kept
  the explicit 26px cells and gained the upstream tab-strip/status-bar bounds test.
  132 tests and the full check green.

## Result

Done. The calendar is a first-class sixth pane (Calendar icon) with a selected-day
sidebar, a wrapped 34px header carrying New event/Month/Week/close, and a first-event
empty state. Every pane switch now leaves exactly that pane's surface, the dashboard
has a real header and back control, the palette reaches all six panes plus New event,
and the top bar and tab strip expose the quick switcher and a new note. Error states
retry; the status bar reports caret and calendar/dashboard facts; the calendar no longer
uses the accent for timed events. Verified with `cargo nextest run -p app-ui` (132
passed), `./scripts/check.sh`, and X11 screenshots at default and 150% zoom with a
30rem sidebar.

