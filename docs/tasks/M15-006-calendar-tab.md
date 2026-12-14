---
id: M15-006
title: Calendar tab with the Day panel
phase: M15
status: done
depends_on: [M15-004, M15-005]
branch: task/M15-006-calendar-tab
---

## Goal

The Calendar is one main-area surface: the month grid with the Day panel inside it as a
right column. The sidebar Calendar pane is removed.

## Context

- Today the Day list is a strip in the sidebar beside a large grid. It moves into the tab
  and uses the shared item row (M15-004) for events and tasks.
- Month cells list up to 3 items (events and due tasks), then `+n`. Today stays accent.
- Categories, the link picker and recurrence marking stay as shipped (D-0043); no scope
  growth. The event form switches to the shared date input from M15-005.

## Scope

In: the Day panel inside the calendar tab, month-cell items and `+n`, shared item row for
events and tasks, the event form's date input, removing the sidebar Calendar pane, tests.

Out: the link picker's project source (M15-007), event creation from the prompt (M15-010),
new calendar features.

## Acceptance criteria

- [x] The Calendar tab shows the month grid and the Day panel together; the sidebar no
      longer has a Calendar pane.
- [x] The Day panel lists open due tasks and events with the shared item row; toggling a
      task and opening an event behave as before.
- [x] A month cell shows up to 3 items then `+n`; today is accent.
- [x] The event form uses the shared date input.
- [x] Category filter, link chip, multi-day spans and recurrence marking still work.
- [x] Opening the Calendar leaves the open note in its tab.
- [x] X11 screenshots of the tab at wide and narrow widths recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: started on the user's instruction. D-0045 and D-0047 are still `proposed`;
  nothing here contradicts them.
- 2026-12-12 agent: **the pane is gone.** The Calendar was already a tab; only its Day list lived in
  the sidebar. `SidebarPane::Calendar` and `calendar_body` are deleted, and the rail's Calendar cell
  (`tab-calendar`, after Tasks) opens the tab through `select_calendar`, as Tasks does: the sidebar
  goes back to the notes tree and the open note stays in its tab. `calendar_surface()` (the tab on
  the surface and the sidebar on Notes) replaces `pane == Calendar` for the calendar keys, the
  status bar, the View menu and the rail highlight; a lens picked meanwhile still takes the keys.
  The status bar's char count stays hidden while the calendar owns the surface, as the pane rule did.
- 2026-12-12 agent: **Day panel** (`calendar_day_panel`) is a 20 rem right column inside the tab
  (`calendar-day-panel`), or a 12 rem strip under the grid when the main area is under 52 rem, because
  seven day columns and the panel do not both fit below that. Same content and order as the old list:
  open due tasks, all-day events, timed events, the header with the day and counts, the empty line, and
  independent task/event load errors with their retries. The Today/Tomorrow prefix no longer drops: the
  panel has a fixed width, not a draggable one. `show_calendar` now loads projects with the tasks, so a
  task row names its project (`Compilers - Week 3`); `load_projects` keeps its rows while the calendar
  is up, so re-entering does not flash "Loading tasks".
- 2026-12-12 agent: **shared item row for events and tasks.** `ItemRow` gained `toggles` (a task's
  marker is a button, an event's time is text) and `trailing` (an event's link button); an empty marker
  draws nothing and the aria label drops its leading space. Tasks: marker, title, `project - note`,
  priority. Events: time as the marker (an all-day event has none, as in the grid pill), title with the
  recurrence mark, categories as the metadata, the link button trailing. The row stacks its metadata
  under a long title by the same estimate as the Tasks view; the link button's slot is taken off the
  width. Metadata cells now carry `<row id>-meta`. Removed as dead: `calendar_task_row`,
  `calendar_event_row`, `sidebar_task_detail` (its two tests became `task_context_text` tests).
- 2026-12-12 agent: **month cells list up to three items**, events first and then open due tasks, then
  `+n` (`+2` on screen, label `+2 more`). Tasks in a cell are plain lines; the due-date dot is gone
  because the task itself is listed. `+n` is no longer a link to the week: the week grid lists no tasks,
  so it would not reveal what `+n` hides; a click lands on the cell, which selects the day, and the
  panel lists everything. The category filter narrows events only, as it did for the Day list.
  `shortcut:` a short cell clips its lines (overflow hidden); at the smallest window the stacked panel
  leaves the grid about 24 px a row, so the cells show the day number and the panel carries the detail.
  Upgrade by sizing the item count to the cell height if that window matters.
- 2026-12-12 agent: **event form date.** The Date field is a button that shows the day (`Sat 12 Dec`)
  and opens the shared picker (`DateTarget::EventDate`, "Event date", no "No date" row because an event
  always has a day: new `DatePicker::clearable`). The chosen day goes into the open form, the draft
  keeps its other fields and the title takes focus back. `CalendarEditor.date` is a `Date`, so the
  "Date must be YYYY-MM-DD" error and the typed-date test are gone with the free text. Time, categories
  and the link picker are untouched; the link picker still reads `_project.md` (M15-007).
- 2026-12-12 agent: the form's overlay covers the whole calendar surface, so a click on a Day-panel
  row or link button while a draft is open no longer reaches it. The old tests clicked the sidebar
  beside the form; they now assert the covered click does nothing and call the guards
  (`edit_calendar_event`, `open_event_link`) directly, which still refuse with "Save or cancel the
  event first".
- 2026-12-12 agent: tests. Ported `calendar_tab.rs`: pane assertions became `calendar_surface()`, the Day
  list ids moved under `calendar-day-panel`, the category cell is `calendar-day-event-0-meta`, and the
  month test no longer expects a `+2 more` week link. New: month cell with three items and `+1` (no
  fourth line), a long task title stacking its row in the panel, the event form taking its date from
  the picker (no "No date", Escape closes only the picker, the saved `.ics` holds the chosen day), the
  empty-title validation in place of the bad-date one. `lenses_never_change_the_calendar_surface` now
  lights the Calendar cell for Notes-with-calendar. 346 `app-ui` tests pass.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passed (fmt, clippy -D warnings, tests,
  doctests, unused dependencies, licences, task board, dependency policy). `graphify update .`
  refreshed the code graph; the semantic doc pass of `/graphify . --update` was not run (as in
  M15-003/004/005).
- 2026-12-12 agent: X11 evidence under Xephyr `:193` on a seeded vault (`Compilers/` with
  `_project.md`, three events and three due tasks today, one task tomorrow), screenshots in
  `/tmp/claude-1000/-home-quesadx-github-codename-sic/09925c73-9f7f-4fad-84e4-7d8524cc006e/scratchpad/shots/`:
  - `01-calendar-wide.png`: 1200 px: the grid with the Day panel as its right column; today's cell is
    accent with two events, one task and `+3`; the panel lists three tasks (the long title whole on one
    line with `Week 3` under it), the all-day event with its category, the timed ones, and the link
    button on Standup; tomorrow's cell lists `[ ] Call...`.
  - `03-reopened.png`, `02-closed.png`: close and reopen from the keyboard; the note tab stays beside
    the Calendar tab.
  - `04-form.png`, `06-picker.png`, `07-date-chosen.png`: the form's date field matches the input
    height; the picker opens titled "Event date" with Today / Tomorrow / Next week / Pick a date and no
    "No date"; choosing Next week writes `Mon 14 Dec` into the form and the title regains focus.
  - `08-calendar-narrow.png`: 700 px wide: the panel sits under the grid with the same rows; the month
    cells clip to the day number plus a partial line (the ceiling above).

## Result

The Calendar is one main-area tab: the month (or week) grid with the Day panel as its right column,
or under it on a narrow window, and the sidebar Calendar pane is gone, with a rail cell that opens the
tab and leaves the open note in its tab. The panel's tasks and events are shared item rows (project and
note on tasks, categories and the link button on events); toggling a task and opening an event work as
before. A month cell lists up to three items, events then due tasks, then `+n`; today stays accent. The
event form's date is the shared picker. Categories, the link picker, multi-day spans and recurrence
marking are unchanged. 346 `app-ui` tests and the full check pass; screenshots at wide and narrow
widths.

Follow-ups, already planned: M15-007 swaps the link picker's project source to the registry and
`.git` detection and moves the project page onto `item_row`; M15-009 moves Home onto it; M15-010 adds
the capture prompt as the picker's third target. The week grid still lists events only. D-0045 and
D-0047 are still `proposed`; they need the user's acceptance.
