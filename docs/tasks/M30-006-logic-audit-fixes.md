---
id: M30-006
title: Calendar, tasks and projects logic fixes from the preview audit
phase: M30
status: done
depends_on: []
branch: "task/M30-006-logic-audit-fixes"
---

## Goal

One rule per question across Home, Tasks, Calendar and project hubs, no silent loss in
the project registry, and no surprises in capture or the calendar that a preview user
would hit in the first week.

## Context

Preview plan ([plans/preview.md](../archive/plans/preview.md)). A read-only audit of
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

- [x] Each item above has a test or is covered by an updated one (15, Home's "more events", is a one-line call with no test).
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started from a read-only audit of the four crates (16 findings;
  the `🔁` repeating-task one is out of scope and goes to the README's known limits).
- 2026-12-14: (1) `Registry::validated` keeps unusable entries in the file and
  `project_list` skips them. (2) `rows::task_day` (due, else scheduled) feeds Home's
  Today and Inbox, the calendar's day and grid tasks, project "next" and progress;
  row sorting keeps due-first (shortcut comment). (3) `Projects::owns` through
  `owner()` for project task lists, counts, progress and hub events. (4) occurrence
  budget 10 000 per file and a two-year window either side of today (plus each
  series' own first two years) in `calendar_view`. (5) `dated_short_date` shows any
  other year, also in project rows and progress. (6) a series with no occurrences
  shows nothing; a rule calcard rejects still shows its stored start. (7) "Delete
  series..." asks through a standard dialog. (8) capture reads overnight ranges that
  end before 06:00. (9) a pasted `- [ ]` line loses its checkbox. (10) a repository
  nested in a repository can be registered. (11) import counts events and reports
  kept VTODOs. (12) `commands::create_parents` for inbox, daily note and capture.
  (13) capture `next week` is next Monday, as in the picker. (14) a dangling
  `at`/`on`/`by` goes with its token; bare `sun` is a word unless after `on` or before
  a taken token. (15) Home's "more events" opens the calendar on today.
- 2026-12-14: tests: `a_repository_inside_a_repository_can_be_added`, the registry
  round-trip in `entries_with_unsafe_paths_are_skipped_and_kept` (app-projects);
  `audit_cases_read_the_way_people_mean_them` and updated next-week/weekday tests
  (app-core); `an_old_daily_series_still_shows_today`,
  `a_series_with_every_day_skipped_shows_nothing`,
  `nested_projects_count_a_task_once_and_dates_agree`,
  `an_inbox_in_a_missing_folder_creates_its_folders`, `deleting_a_series_asks_first`
  and the import notice (app-ui); the transfer report (app-calendar).

## Result

Done. Home, Tasks, Calendar and project hubs now agree on a task's day and a
project's tasks; the registry never drops a hand edit; long series keep showing;
capture reads overnight ranges, pasted task lines and connectors; deleting a series
asks first. Follow-ups: repeating tasks (`🔁`) stay a known limit; row sorting by
scheduled date is a marked shortcut.
