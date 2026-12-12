---
id: M9-010
title: Tasks and calendar state polish
phase: M9
status: done
depends_on: [M9-009]
branch: task/M9-010-tasks-calendar-polish
---

## Goal

Make every state of the Tasks pane, the Calendar and the Day list complete: no blank
grid over an empty calendar, no lying empty line under a loading tasks list, the same
retry on both Day-list failures, and the Capture action pinned to the pane foot in every
state.

## Context

- A vault whose `calendar/` existed but held no event rendered a blank six-week grid
  where the pane's empty state belongs.
- The month cell's `+N more` wrapped to a second line in a narrow cell and clipped.
- The Day list printed "Nothing on this day" under "Loading tasks…", and a failed task
  load showed muted 12px text with no retry while the event failure offered one.
- The Tasks pane's Capture action floated up under the header whenever the body was
  shorter than the pane.

## Scope

In: `app-ui/src/shell/calendar.rs`, `app-ui/src/shell/sidebar.rs`,
`app-ui/src/shell/tests.rs`, this task file.

Out: the narrow-grid mode the 660px window needs (month titles clip, the week pill
shows only its time), the Day list's four-facts-per-row density, group-header
disambiguation, and the Projects pane's loading-state action — all recorded as
follow-ups, each needing a design decision.

## Acceptance criteria

- [x] An existing but empty calendar folder shows the pane empty state, and its hint
      only promises the folder appears with the first event when the folder is missing.
- [x] `+N more` stays on one line in a narrow month cell.
- [x] The Day list shows "Nothing on this day" only once the task load has settled.
- [x] A failed task load in the Day list uses the same danger message and Retry as a
      failed calendar load.
- [x] Capture task stays pinned to the Tasks pane foot in the loading and error states.
- [x] `nix develop -c ./scripts/check.sh` passes, including the new calendar test.
- [x] Rendered at 1440×900, 900×800 and 660×560 in dark and light.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: branch `task/M9-010-tasks-calendar-polish`. The month body now
  treats an existing but empty calendar folder as the empty state, and
  `calendar_empty_body(missing)` drops the "the folder appears with the first one"
  promise when the folder already exists.
- 2026-12-12 agent: `+N more` truncates instead of wrapping; the Day list's "Nothing on
  this day" waits for `TaskList::Loaded`; a task error goes through `sidebar_error` with
  a `load_tasks` retry, matching the calendar's own failure.
- 2026-12-12 agent: the Tasks pane body sits in a `flex_1` column above the Capture
  action, so the action no longer floats up under the header in short states.
- 2026-12-12 agent: a new `calendar_with_an_empty_folder_shows_the_empty_state` test
  covers the empty folder, and `calendar_events_render_when_tasks_fail` now asserts the
  retry. Captures at 1440×900, 900×800 and 660×560, dark and light.
- 2026-12-12 agent: rebased onto `main` after M9-009; the Day list's `Loaded` guard and
  the M9-009 empty-state branch merged without conflict. `./scripts/check.sh` green.

## Result

The Calendar and the Day list now have a state for every load outcome, and the Tasks
pane keeps its one action where the user expects it. The empty-folder case is covered by
a test; the rest is verified by rendering at three window sizes in both themes.

Follow-ups, each needing a design decision: a width-driven month mode for the 660px
window, which facts the Day list drops when a row carries four, group-header
disambiguation for same-named projects, and the Projects pane's loading-state action.
