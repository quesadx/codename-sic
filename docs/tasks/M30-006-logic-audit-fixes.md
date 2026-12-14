---
id: M30-006
title: Calendar, tasks and projects logic fixes from the preview audit
phase: M30
status: doing
depends_on: []
branch: "task/M30-006-logic-audit-fixes"
---

## Goal

One rule per question across Home, Tasks, Calendar and project hubs, no silent loss in
the project registry, and no surprises in capture or the calendar that a preview user
would hit in the first week.

## Context

Preview plan ([plans/preview.md](../plans/preview.md)). A read-only audit of
`app-core`, `app-calendar`, `app-projects` and `app-ui` on 2026-12-14 found these
items; each was checked against the code. D-0046/D-0048 (registry), D-0047 (dates),
D-0039 (date surfaces).

## Scope

In:

1. Registry: entries whose path ksic cannot use stay in `projects.json` untouched on
   save; only the project list skips them.
2. One task date rule (due, else scheduled) for Home, Tasks, Calendar, project
   "next" and sorting.
3. Nested projects: a task or event counts only under its owning (deepest) project.
4. Long-running series: today's occurrences show and remind no matter how old the
   series is or how many series share a file.
5. Dates in any other year show the year (rows and project "next").
6. A series with no occurrences left shows nothing, not its first date.
7. Delete on a series row says it deletes the series and asks first.
8. Capture reads `22:00-01:00` as an overnight event.
9. A pasted `- [ ] task` line in capture does not double its checkbox.
10. A repository nested in another repository can be added as a project.
11. ICS import reports tasks (VTODO) it keeps but does not show.
12. A nested inbox path creates its folders.
13. "Next week" means the same day in the date picker and in capture.
14. Capture drops a dangling `at`/`on`/`by` before a time or date it took, and `sun`,
    `sat`, `wed` mid-sentence are words, not days.
15. Home's "more events" opens the calendar on today.

Out: repeating tasks (`🔁`, listed as a known limit), a zone picker, editing one
occurrence.

## Acceptance criteria

- [ ] Each item above has a test or is covered by an updated one.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

## Result
