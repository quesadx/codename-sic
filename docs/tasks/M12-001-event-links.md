---
id: M12-001
title: Event link model and Day list link
phase: M12
status: doing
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

- [ ] `CalendarEvent` carries one optional `link`; `EventFields` carries it; create,
      update and clear write or remove only `X-SIC-LINK`; a foreign `X-` property and
      recurrence/alarm data survive.
- [ ] The event form has one Link field; empty is no link. A note (with or without `.md`)
      and a folder are accepted; absolute paths, `..`, missing targets and non-Markdown
      files are refused in the form with no write.
- [ ] The Day list row shows a muted link chip (leaf name); clicking it opens the note,
      the nearest project page for a folder, or reveals a plain folder, without opening
      the editor. A missing target shows a notice.
- [ ] Tests cover the ICS round-trip, update/clear, path validation, the chip click and
      the missing target; `cargo test -p app-calendar`, `cargo test -p app-ui --lib` and
      `./scripts/check.sh` pass.
- [ ] X11 evidence records the link field and the Day list chip.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M12-001-event-links` off `main` (`e4d2bd8`).

## Result
