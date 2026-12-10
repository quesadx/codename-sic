---
id: M12-002
title: Project page events and a link-only repository row
phase: M12
status: todo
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

- [ ] The calendar load lives on `Shell`; the calendar and project page share it. Saving
      an event reloads it once.
- [ ] Opening a project loads its calendar data; the page lists up to five events from
      today whose link is the project folder or under it, sorted by start, with an empty
      state. Events linked outside the project are excluded.
- [ ] Clicking a project event opens the calendar at its start date and the event editor.
- [ ] New event on the project page opens the calendar and prefills the project folder as
      the link.
- [ ] The repository row shows only the declared path and Open; Link repository remains
      when none. Change and Remove stay in the row context menu. No git status is read or
      rendered; `r` no longer reloads a repository.
- [ ] Tests cover project filtering, the row click, the prefilled new event, the repo
      path/Open row and the removed status; `cargo test -p app-ui --lib` and
      `./scripts/check.sh` pass.
- [ ] X11 evidence records the project Events section and the repo row.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: task cut; starts after M12-001.

## Result
