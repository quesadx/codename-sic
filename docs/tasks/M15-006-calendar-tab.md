---
id: M15-006
title: Calendar tab with the Day panel
phase: M15
status: doing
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

- [ ] The Calendar tab shows the month grid and the Day panel together; the sidebar no
      longer has a Calendar pane.
- [ ] The Day panel lists open due tasks and events with the shared item row; toggling a
      task and opening an event behave as before.
- [ ] A month cell shows up to 3 items then `+n`; today is accent.
- [ ] The event form uses the shared date input.
- [ ] Category filter, link chip, multi-day spans and recurrence marking still work.
- [ ] Opening the Calendar leaves the open note in its tab.
- [ ] X11 screenshots of the tab at wide and narrow widths recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
