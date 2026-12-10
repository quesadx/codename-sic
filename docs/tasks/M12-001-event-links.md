---
id: M12-001
title: Event link model and Day list link
phase: M12
status: done
depends_on: []
branch: task/M12-001-event-links
---

## Goal

An event may link to one vault path: a project folder, any folder or a Markdown note. The
link is written as `X-SIC-LINK` in the `.ics`, edited in the event form and shown in the
Calendar Day list as a clickable chip that opens the target. Unknown properties stay
untouched.

## Context

- Notes and tasks belong to a project by their folder; an event lives in `calendar/` and
  has no owner. One path link closes that gap without a semester entity or a new index.
- D-0018 keeps edits to the parsed component; adding one property must not rewrite the
  rest. D-0022 fixes the editor shape, which this task extends.
- `calcard` parses unknown properties as `Other` text with semicolon values, so the path
  is percent-encoded for `%` and `;` and decoded on read.
- A project is still a folder with `_project.md` (D-0036); an event belongs to the
  nearest project containing its link.

## Scope

In: `app-calendar/src/{lib,event}.rs`, `app-ui/src/{calendar_view.rs,shell/{mod,calendar,rows,sidebar,projects,tests}}.rs`,
`docs/decisions/0040-event-links.md`, this task file.

Out: project-page events (M12-002), multiple links, event categories, link rewriting on
rename, calendar filters.

## Acceptance criteria

- [x] `CalendarEvent` carries one optional `link`; `EventFields` carries it; create,
      update and clear write or remove only `X-SIC-LINK`; a foreign `X-` property and
      recurrence/alarm data survive.
- [x] The event form has one Link field; empty is no link. A note (with or without `.md`)
      and a folder are accepted; absolute paths, `..`, missing targets and non-Markdown
      files are refused in the form with no write.
- [x] The Day list row shows a muted link chip (leaf name); clicking it opens the note,
      the nearest project page for a folder, or reveals a plain folder, without opening
      the editor. A missing target shows a notice.
- [x] Tests cover the ICS round-trip, update/clear, path validation, the chip click and
      the missing target; `cargo test -p app-calendar`, `cargo test -p app-ui --lib` and
      `./scripts/check.sh` pass.
- [x] X11 evidence records the link field and the Day list chip.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M12-001-event-links` off `main` (`e4d2bd8`).
- 2026-12-10 agent: `CalendarEvent.link` and `EventFields.link` read/write
  `X-SIC-LINK`; `%` and `;` are percent-encoded because `calcard` parses an unknown
  property as semicolon-separated text. Update removes only that property and keeps a
  foreign `X-SIC-TEST` and the alarm/recurrence fields.
- 2026-12-10 agent: the event form gains one Link field. `event_link` accepts an existing
  folder, a note with `.md`, or a note whose `.md` suffix was omitted; it refuses a
  missing target, absolute paths and `.`/`..` segments before writing.
- 2026-12-10 agent: the Day list renders a muted leaf chip with the full path in its
  accessible label. The chip stops propagation and opens the note or nearest project
  page; a missing target sets `calendar-notice`.
- 2026-12-10 agent: tests: app-calendar round-trip/clear/escape, app-ui editor
  create/refuse/clear, the note/project chip and the missing-target notice.
  `cargo test -p app-calendar`: 62; `cargo test -p app-ui --lib`: 233; full check green.
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/m12-001-vault`. The Day list
  showed `CS101 Deadline` with the `CS101` chip and `CS101 Lecture` with the
  `lecture-01` chip; editing the lecture prefilled
  `Uni/2026-fall/CS101/lecture-01.md` in the Link field. Screenshots:
  `/tmp/opencode/m12-001-day.png`, `/tmp/opencode/m12-001-editor-existing.png`.

## Result

Done. An event can link to one project folder, subfolder or Markdown note. The link is
stored as `X-SIC-LINK` in the VEVENT, edited in the event form and shown as a clickable
leaf chip in the Day list; clicking it opens the note or the nearest project page without
opening the event. A stale target shows a notice. Unknown properties, alarms and
recurrence data survive an edit.
