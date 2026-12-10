---
id: M12-002
title: Project page events and a link-only repository row
phase: M12
status: done
depends_on: [M12-001]
branch: task/M12-002-project-page-events
---

## Goal

The project page shows the project's upcoming linked events and can create one prefilled
with the project folder. The repository row stops being a git status surface: it shows the
path and Open, with Link/Change/Remove still reachable.

## Context

- M12-001 gives events one vault path link. The project page is the course work surface;
  it should show the course's events without opening the global calendar.
- The calendar load currently lives inside `CalendarView`; the project page needs the same
  data. Hoist it into `Shell` so both surfaces read one load.
- D-0038 made the repository optional and read-only but kept branch, change counts and
  last commit on the page. The product need is a link, not a status dashboard.
- The page order becomes header, Events, Tasks, closed count, Repository.

## Scope

In: `app-ui/src/shell/{mod,calendar,projects,panes,status_bar,sidebar,tests}.rs`,
`app-ui/src/shell/rows.rs`, this task file.

Out: live git status, multiple repositories, calendar filtering, recurrence editing.

## Acceptance criteria

- [x] The calendar load lives on `Shell`; the calendar and project page share it. Saving
      an event reloads it once.
- [x] Opening a project loads its calendar data; the page lists up to five events from
      today whose link is the project folder or under it, sorted by start, with an empty
      state. Events linked outside the project are excluded.
- [x] Clicking a project event opens the calendar at its start date and the event editor.
- [x] New event on the project page opens the calendar and prefills the project folder as
      the link.
- [x] The repository row shows only the declared path and Open; Link repository remains
      when none. Change and Remove stay in the row context menu. No git status is read or
      rendered; `r` no longer reloads a repository.
- [x] Tests cover project filtering, the row click, the prefilled new event, the repo
      path/Open row and the removed status; `cargo test -p app-ui --lib` and
      `./scripts/check.sh` pass.
- [x] X11 evidence records the project Events section and the repo row.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: task cut; starts after M12-001.
- 2026-12-10 agent: `CalendarLoad` moved from `CalendarView` to `Shell`; one load now
  feeds the Calendar content, Day list, status bar and the project page. Opening a
  project, creating one, using a folder as one and the project view tab all load it.
- 2026-12-10 agent: the project page orders Events, Tasks, Repository. Events filters
  `item.last >= today` and `in_entry(link, project.folder)`, takes five from the sorted
  list; the row opens the calendar at the event's start date and its editor. New event
  switches to the calendar, anchors today and prefills the project folder.
- 2026-12-10 agent: removed the repository snapshot load and `RepoLoad`; the row is now
  `Repository <path> Open`, with Change/Remove in its context menu and Link repository
  when none. The `r` reload binding and `repo_summary` are gone; `repo:` validation on
  link/change still uses `app_git::snapshot`.
- 2026-12-10 agent: tests: the project filter (two linked events shown, another project
  and a past event excluded), the row click and prefilled New event, the repo path/Open
  row and the absence of status. `cargo test -p app-ui --lib`: 233.
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/m12-001-vault` and a linked
  `/tmp/opencode/m12-002-repo`. The CS101 page showed Events (`CS101 Deadline`,
  `CS101 Lecture` with `lecture-01`), Tasks and `Repository /tmp/opencode/m12-002-repo`
  with Open; New event opened the calendar with `Uni/2026-fall/CS101` prefilled in Link.
  Screenshots: `/tmp/opencode/m12-002-project.png`,
  `/tmp/opencode/m12-002-new-event.png`.

## Result

Done. The project page now shows the project's upcoming linked events and can create a
prefilled one; clicking an event opens the calendar at its date and its editor. The
repository row is just the declared path and Open, with Link/Change/Remove still
available. One calendar read serves both surfaces, and the git status surface is gone.
