# D-0019: VTODO model and Markdown task mapping

- Status: accepted
- Date: 2026-11-25
- Task: M4-002

## Context

Stack §7 says tasks also exist as iCalendar `VTODO` so they can sync with CalDAV servers
that support tasks (Nextcloud, Radicale) and be exported. Markdown checkbox lines remain
the primary task model, parsed by `app-core` with due, scheduled, priority, project, repo
and follow-up metadata. M4-001 added `app-calendar` and its read-only event boundary but
left VTODO out; this task adds it without creating a second task model.

A VTODO can carry fields Markdown tasks do not have (description, percent complete,
completion time, recurrence, alarms) and Markdown metadata can be absent from a VTODO.
The mapping therefore has to be explicit about what is lossy, and it must not turn a read
of a server file into a rewrite that drops fields.

## Decision

`app-calendar` decodes VTODO components into `CalendarTodo`: UID (required), SUMMARY,
DESCRIPTION, STATUS (absent = `NEEDS-ACTION`), DTSTART, DUE, COMPLETED, PRIORITY,
PERCENT-COMPLETE and CATEGORIES. Start and due reuse `EventTime`, so DATE, UTC, TZID and
floating values decode exactly as for VEVENTs; malformed todos are isolated by index like
events (`Error::Todo`).

`TaskFields` is the Markdown-shaped view of a todo, using the same strings as
`app-core::task`: title, status, scheduled, due, priority, project, repo, follow-up. The
mapping is:

| Markdown task | VTODO |
|---|---|
| title | `SUMMARY` |
| `todo` / `done` / `cancelled` | `STATUS:NEEDS-ACTION` (or `IN-PROCESS`) / `COMPLETED` / `CANCELLED` |
| `⏳` scheduled date | `DTSTART;VALUE=DATE` |
| `📅` due date | `DUE;VALUE=DATE` |
| priority level | `PRIORITY` number |
| `project:` / `repo:` / `follow-up:` | `CATEGORIES` value with the same prefix |
| — | `DESCRIPTION`, `COMPLETED`, `PERCENT-COMPLETE` |

`TodoStatus` maps the draft task states to the nearest RFC state: DRAFT and PENDING read
as open, FINAL as completed, FAILED as cancelled. IN-PROCESS reads as `todo` in Markdown;
re-exporting it writes `NEEDS-ACTION` because the Markdown model has no in-process state.

`TodoPriority`: highest 1, high 2, medium 5, normal 0, low 7, lowest 9. Reading buckets
1 to highest, 2-4 to high, 5 to medium, 6-8 to low, 9 to lowest and 0 to normal, so all six
app levels round-trip and foreign values collapse into the nearest level.

`CalendarTodo::task_fields` takes the civil date of a DATE-TIME start/due (the wall date,
not the UTC date) and keeps only `project:`, `repo:` and `follow-up:` categories; other
categories stay in the file but are not imported into a Markdown line. `CalendarFile::from_task`
creates a fresh calendar with one VTODO, a caller-supplied UID, a current UTC `DTSTAMP`
and date-only fields. It is creation-only: an existing file is still edited by mutating the
matching parsed component, never by re-serializing a view (D-0018).

The generated calendar uses `PRODID:-//sic//calendar//EN`; imported calendars keep their
own root properties because only the VTODO view is read.

## Consequences

Markdown tasks and VTODO tasks now share one set of status, date and priority conversions,
so the vdir store, ICS export and CalDAV sync can be built on either side. The mapping is
deliberately lossy in one direction: a Markdown task has no description, completion time,
percent complete, recurrence or time of day, so exporting it omits those fields and
importing them drops the extra values from the Markdown line (the `.ics` file keeps them).
A done Markdown task exported with `from_task` has `STATUS:COMPLETED` but no `COMPLETED`
timestamp, which RFC 5545 permits.

No source-note link is persisted in the VTODO; mapping a Markdown line and syncing a
calendar task are separate operations. Per-instance mutation of a parsed VTODO, VTODO
alarms, recurrence and attaching imported todos to notes are deferred to the vdir/store
and CalDAV tasks. Revisit the CATEGORIES convention if a server round-trips categories
lossily; a vendor `X-` property would then carry the three fields instead.
