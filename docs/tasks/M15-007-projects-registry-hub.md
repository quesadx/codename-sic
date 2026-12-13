---
id: M15-007
title: Projects registry, view and hub
phase: M15
status: doing
depends_on: [M15-003, M15-005, M15-006]
branch: task/M15-007-projects-registry-hub
---

## Goal

Projects come from `.ksic/projects.json` and `.git`, the Projects view lists them, and
each project opens as a hub tab. `_project.md` stops being a marker. D-0046 must be
accepted before this starts.

## Context

- Registry shape, auto-detect and repo rules are D-0046's. After this task, fixtures with
  `_project.md` open it as an ordinary note.
- The project-lookup function the Tasks chip and the event link picker call now reads the
  registry. The picker's source was `shell/calendar.rs:518`.
- Hub **New task** appends to `<folder>/Tasks.md`, created on first use; for a repo it
  targets the inbox and says so. Repo projects hide Open tasks and Progress.
- Repository status is M15-008; here the Repository section is the path and Open.

## Scope

In: `projects.json` read/write, `.git` auto-detect, the Projects list view and the hub
(header, Overview, Progress, Open tasks, Events, Recent notes, Repository path), rename
and move updating registry paths, the "missing" state and remove, **Use folder as
project** / **New project** / **Remove project**, the link picker and lookup change,
removing the sidebar Projects pane and the `_project.md` marker, tests.

Out: git status (M15-008), nested projects, a `capture` key, Home.

## Acceptance criteria

- [ ] A folder is a project if it is in `projects.json` or contains `.git`; ksic writes no
      file in any project folder except a `Tasks.md` the user asked for.
- [ ] `_project.md` has no special meaning: it opens as an ordinary note and a folder
      holding one is not a project until registered or a repo.
- [ ] The note walk still descends into repos; their `.md` files stay in the tree, search
      and index.
- [ ] The Projects view lists projects with open-task count, next due, last activity and
      repo branch/dirty, sorted by last activity, with search and an empty state offering
      **New project** and **Use folder as project**.
- [ ] A hub is one tab per project with header actions, an editable description that
      writes `projects.json`, a read-only `README.md`, Progress, Open tasks, Events,
      Recent notes (8) and the repository path with Open; a repo hides tasks and Progress.
- [ ] Hub **New task** appends to `<folder>/Tasks.md`, or to the inbox with a note for a
      repo; `git status` of a repo project stays clean.
- [ ] Renaming or moving a folder updates its entry's `path`; a gone folder shows
      "missing" with a one-click remove and is never pruned silently; **Remove project**
      deletes the entry only.
- [ ] The event link picker and project lookup read the registry, not the marker.
- [ ] The sidebar Projects pane is gone.
- [ ] Tests: registry round-trip and unreadable file, auto-detect, rename path update,
      missing state, repo hides tasks.
- [ ] X11 screenshots of the list and a hub recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
