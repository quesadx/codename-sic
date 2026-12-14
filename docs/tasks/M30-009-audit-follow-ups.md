---
id: M30-009
title: Follow-ups from the second preview audit
phase: M30
status: todo
depends_on: [M30-008]
branch: ""
---

## Goal

Close the M30-008 audit findings that were not preview blockers: none loses data or
dead-ends a flow, but each is a rough edge a preview user can hit.

## Context

Found by the four-reviewer audit in [M30-008](M30-008-preview-audit-2.md) on
2026-12-14 and checked against the code there. The Obsidian Tasks fields, Windows zone
names and moved-occurrence editing are listed in README "Known limits".

## Scope

In, each small and independent (split into tasks if one grows):

Calendar
1. ksic-written DISPLAY alarms lack the `DESCRIPTION` RFC 5545 requires; write one that
   does not go stale on rename, and keep the notification body "Starts at …".
2. Enter on the Day panel and Home's event list order by start; the Day panel puts
   all-day events first. Use one order.
3. Resolve Windows zone names through calcard (`Tz::from_ms_cdo_zone_id` or VTIMEZONE).
4. Allow editing a series that has moved occurrences when only text fields change.

Tasks
5. Capture `next fri` reads as this coming Friday, which can fall before `next week`.
   Decide the rule (D-0047) and test it on every weekday, not only Friday.
6. Two `📅` tokens on one line: the shown date and Clear due date disagree.
7. Capture into a CRLF note can mix line endings (`task.rs` reads only the last ending).
8. `d`/`shift-d` and the palette's Set/Clear due date on the calendar's Day list task
   rows and on Home (the row menu already offers them).

Projects
9. A repository nested in a registered project takes its tasks from that project's hub,
   and a repository hub shows no tasks (D-0046 vs the M30-006 nesting rule).
10. A `.gitignore`d repository folder cannot be added ("already a project").
11. Case-insensitive file systems: `projects/foo` for `Projects/Foo` registers an empty
    project; New project `foo` can duplicate it.
12. A symlinked folder registers but always looks empty.
13. Picking a bare repository says "Not a git repository".

Flow
14. Events say "Delete", notes say "Move to trash", though both go to the vault trash;
    the series dialog title should name the event.
15. Palette/menu parity: Sidebar on the right, zoom and the Settings items in the
    palette; Garden in the View menu.
16. View toggles: `ctrl-t`/Escape keep the Tasks tab while Calendar and Projects close
    theirs; check D-0039 and pick one rule.
17. Home has no row keys; the Projects empty state mentions only "Use folder as
    project", not "New project".

Out: anything in README "Known limits" beyond items 3 and 4.

## Acceptance criteria

- [ ] Each item fixed with a test, or dropped with the reason in the Log.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log
