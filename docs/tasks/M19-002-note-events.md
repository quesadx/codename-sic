---
id: M19-002
title: A note shows its events
phase: M19
status: done
depends_on: [M19-001, M18-001]
branch: task/M19-002-note-events
---

## Goal

Opening a course note shows its exam: an Events tab in the right panel lists upcoming
events linked to the note or to any folder above it.

## Scope

In: `PanelTab::Events`; `CalendarData::next_per_event`, shared with the project hub so a
weekly lecture shows once (its next occurrence) instead of filling the list. Reverse lookup
over the loaded events, no table. Out: editing from the panel beyond opening the event.

## Acceptance criteria

- [x] The Events tab lists events linked to this note or an ancestor folder, one row per
      event, soonest first; a row opens the event on its day.
- [x] An empty state names how to link one.
- [x] The project hub also shows one row per event.
- [x] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: `PanelTab::Events` reads `calendar_data` (reloaded when the tab is
  chosen) and lists `CalendarData::next_per_event` filtered to links on the note or an
  ancestor folder; a row reuses `open_project_event`. The project hub now uses the same
  helper, so a weekly lecture is one row there too (M18-001 would otherwise have filled
  its five slots). Test: `the_events_tab_lists_events_linked_to_the_note_or_its_folder_once_each`.
  `./scripts/check.sh` green. No live UI run.

## Result

A course note shows its upcoming events in the right panel. Shortcut: the calendar reloads
on choosing the tab, not on every external `.ics` change.
