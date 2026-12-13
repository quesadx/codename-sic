---
id: M22-004
title: Page consistency pass and event end time
phase: M22
status: done
depends_on: [M22-003]
branch: main
---

## Goal

Walk every page at the default and the minimum window size, fix what is inconsistent
or clipped, and add the one small missing feature the walk surfaced: an end time in the
event form.

## Scope

In: `app-ui/src/shell/{calendar,projects,mod}.rs`, `app-ui/src/shell/tests/calendar_tab.rs`,
`app-calendar/src/event.rs`, `docs/DESIGN.md`, this task file.

Out: Tasks "Today" filter vs Home "Today" (see Result); clearing a stored end from the form.

## Acceptance criteria

- [x] Projects header (flush search + actions) wraps under the search at 640 px instead
      of squeezing the field or clipping the actions, as M22-003 required.
- [x] The stacked Day panel is capped at 40% of the pane, so the month grid stays
      readable at 640x480.
- [x] The event form has an optional End next to Time; it is prefilled when editing,
      refused when it is not after the start or has no start, and written as DTEND.
- [x] `update_event` sets an explicit end (replacing DTEND or DURATION); `None` still keeps
      the stored end.
- [x] Tests: `update_sets_the_end_over_a_stored_duration`,
      `calendar_editor_validates_and_saves_an_end_time`; the editor layout test now
      asserts the Time/End pair.

## Log

- 2026-12-13 agent: Xephyr walk (1200x800 and 640x480, dark and light) over Home, Tasks,
  Calendar month/week, Projects, project hub, Garden, notes, capture, event form. Light
  theme had no defects. At 640x480 the uncommitted Projects header clipped its actions and
  the Calendar grid shrank to ~40 px under a fixed 16rem Day panel.

## Result

Done. Fixes above; verified with `cargo test -p app-ui` (371 pass), `cargo test -p
app-calendar`, clippy `-D warnings` and Xephyr shots of the new form (create and edit)
and both narrow layouts.

Left alone on purpose: Home's Today lists overdue items while the Tasks `Today` filter is
exactly today (Overdue is its own filter); the dialog title weight comes from the kit's
`DialogTitle`, shared by the unsaved dialog and the event form.
