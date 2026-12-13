# D-0040: Events link to one vault path

- Status: accepted
- Date: 2026-12-10
- Task: M12-001
- Amends: D-0022, D-0039
- Amended by: D-0043 (Link picker)

## Context

Notes and tasks belong to a project through their folder; projects are folders with
`_project.md` (D-0036) and tasks carry no project metadata (D-0037). Calendar events are
the exception: they live in the vault-wide `calendar/` vdir and cannot say which course,
note or folder they belong to. A student with several courses per semester has no place
to see a course's schedule, and the Day list pairs events with tasks without project
context.

A semester does not need a new entity. It is a plain folder containing course project
folders; the folder tree is the hierarchy and the Projects pane is the index. Adding a
semester type, nested projects or per-event project tags would duplicate what paths
already say.

## Decision

- One `CalendarEvent` may carry one optional link: a vault-relative path to a project
  folder, any folder, or a Markdown note. The link is stored as `X-SIC-LINK` in the
  event's VEVENT. `%` and `;` are percent-encoded because `calcard` treats an unknown
  property as a semicolon-separated text value.
- `EventFields` gains the same optional link. Creating an event writes the property only
  when set; editing replaces or removes only that property, so unknown properties,
  recurrence rules, alarms and timezones stay byte-preserved.
- The editor takes one Link field and validates against the vault: an existing folder, a
  note with `.md`, or a note path whose `.md` suffix was omitted. Empty clears the link.
  Absolute paths, `..`, backslashes and missing targets are refused before any write.
- The Day list shows the link's leaf name as a muted chip. Clicking it opens the note,
  the nearest project page for a folder, or reveals a folder with no project; it never
  opens the event editor. A stale path shows a notice and can be cleared in the editor.
- The event's project is the nearest project folder containing its link. An event without
  a link belongs to no project. One link is deliberate: an event spanning two courses can
  link one and name the other in its title.
- (Amended by D-0052: links now follow renames.) Links are not rewritten on rename or move, matching wikilinks today. A stale link is
  visible and recoverable, not silently redirected.

## Consequences

The calendar joins the folder model without a new index table, calendar store or
metadata syntax. External calendar apps ignore the vendor property but generally preserve
it; a client that rewrites the event can drop the link. The Day list gains one chip, the
project page can read the same data, and `calendar/` stays the one vdir collection. A
future picker can replace the path field, and multiple links would be a new decision.
