# D-0051: Events stay `.ics`

- Status: accepted (student-fit plan, 2026-12-13)
- Date: 2026-12-13
- Task: M18-002

## Context

A student switching from Obsidian + FullCalendar expects events as notes. ksic stores
events as `.ics` in `<vault>/calendar` (D-0040).

## Decision

Events stay `.ics`: a standard, phone-calendar compatible, byte-preserving format. No
FullCalendar import and no mirroring of events into notes. A note sees its events through
the link (M19), not through a second store.

## Consequences

- Recurrence, EXDATE and moved instances are the `.ics` ones, expanded by `calcard`.
- Gap "notes cannot see their events" is closed by M19, without a second store.
