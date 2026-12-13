---
id: M19-002
title: A note shows its events
phase: M19
status: doing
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

- [ ] The Events tab lists events linked to this note or an ancestor folder, one row per
      event, soonest first; a row opens the event on its day.
- [ ] An empty state names how to link one.
- [ ] The project hub also shows one row per event.
- [ ] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
