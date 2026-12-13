# D-0047: Items: one input, one date picker, one row

- Status: accepted (2026-12-13, shipped code depends on it)
- Date: 2026-12-12
- Task: M15-004
- Amends: D-0014, D-0039

## Context

Tasks follow Obsidian Tasks syntax only: `due:2026-12-14` silently does nothing, the 📅
token is the only form and the UI never teaches it. A task row shows its due date or its
note, never both; capture has no date input. Tasks and calendar events share a date axis
(D-0039) but are three separate surfaces with different rows. Events cannot be created
from the one-line capture prompt.

## Decision

- **An item** is a task (a `- [ ]` line in a note) or an event (an `.ics` file in
  `calendar/`). Both have a title, an optional date and an anchor. Tasks stay text in
  notes; events stay `.ics`. Moving events to Markdown would lose recurrence and time-zone
  handling and break the iCalendar-is-truth promise.
- **One attachment rule:** an item belongs to the project that contains its anchor. A
  task's anchor is the note it is written in; an event's anchor is its link, a note or a
  folder (D-0040/D-0043). Both resolve through the same longest-path-prefix match (D-0046).
- **Read more date forms:** `due:YYYY-MM-DD` and `[due:: YYYY-MM-DD]` count as due dates.
  The app never writes them; an edit normalises to 📅.
- **Capture parses natural input and previews it.** The prompt writes
  `- [ ] Call mom 📅 2026-12-18` and shows the parsed kind and date as the user types
  (`Task · Fri 18 Dec`, `Event · Fri 18 Dec 14:00–16:00`). Grammar, small and
  dependency-free:
  - dates: `today`, `tomorrow`, weekday names (the next one strictly after today),
    `in Nd`, `in Nw`, `MM-DD` (zero-padded; next occurrence, rolls to next year),
    `YYYY-MM-DD`;
  - priority: `!high`, `!med`, `!low` set ⏫, 🔼, 🔽, a mark only, no statuses;
  - times: `14:00`, `2pm`, `2:30pm`, ranges `14:00-16:00`, `2-4pm`; a bare number is never
    a time; a time with no date means today; a lone time is one hour;
  - **trailing-token rule:** tokens are read from the end of the line, one at a time, in
    any order, and reading stops at the first word that is not a token. At most one date,
    one time or range, and one priority are taken; a repeat stays in the title. `Call mom
    fri` parses, `Fri night party` does not;
  - unrecognised text stays in the title; a leading `\` escapes the parse.
- **Kind:** a time or range makes an **event** (written through the existing
  `write_calendar_event` path, anchor = the note you are in, the hub's folder on a hub,
  none elsewhere); otherwise a **task**. The event form edits details, categories and
  recurrence.
- **One date picker** (a reusable `app-ui` component): Today / Tomorrow / Next week / pick,
  plus clear. It serves task rows (replacing the `d` plus typed-text flow, key kept),
  capture, the event form and the hub.
- **One row component:** marker (checkbox for tasks, time for events), title,
  `project · note`, date. Home, Tasks, the Calendar Day panel and the hub use it; the
  title never truncates before the metadata, which wraps below at narrow widths.
- **One Tasks view in the main area**: filters Today, Upcoming, Overdue, No date, Done and
  a Project chip, with By project as a group-by toggle. It replaces the sidebar pane and
  the By project / By due header (D-0039); filter and group choice persist in
  `workspace.json`.

## Consequences

Hand-typed dates work and the syntax teaches itself. The prompt can misread a title or
pick the wrong kind, so the preview names both before Enter, the trailing-token rule and
`\` bound the damage, and the parser gets proptests. Tasks, Calendar and the hub read the
same items and look the same. `.ics` todos are unchanged: `CalendarTodo` serves only the
dormant CalDAV code and the Tasks view has one source, checkboxes in notes. Out, to stop
creep: kanban, statuses, recurrence in the prompt, `@note` target choice and "Move to…"
triage. Revisit them as follow-ups only if missed.
