---
id: M10-002a
title: Project page for folder and legacy projects
phase: M10
status: doing
depends_on: [M10-001, M10-007]
branch: task/M10-002a-project-page
---

## Goal

The Projects pane lists folder projects and legacy notes in one alphabetical list. The
project page becomes an actionable view of one folder: back, title, folder path, New
note, New task, a repository row, its tasks and its notes. Legacy notes get the banner,
their tasks and their first repo, with the folder actions hidden. The List/Board/Timeline
switch, milestones, owners and commit list are gone.

## Context

- M10-001 adds `FolderProject` beside the legacy `ProjectRecord`; the UI still renders
  only the legacy list and page.
- `show_projects` builds the index twice (`load_projects` then `load_tasks`); the page
  needs both, so they load in one background pass.
- `capture_task` always appends to the vault `Inbox.md`; the page needs a target so New
  task lands in the project's `Inbox.md`.
- Move to folder and Use as project are split into M10-002b so each change stays one
  session.

## Scope

In: `app-ui/src/shell/{mod,projects,sidebar,rows,panes,tabs,render,tasks,palette,tree,status_bar,tests}.rs`,
this task file.

Out: Use as project and Move to folder (M10-002b), the repo picker and frontmatter
writer (M10-003), task metadata deletion (M10-004), due-date editing and Tasks-pane
grouping (M10-005), docs and release note (M10-006).

## Acceptance criteria

- [ ] Projects lists folder projects and legacy notes together by title; a row says
      `title · N open · N notes`, or `title · N open · legacy`; duplicate titles show the
      folder or note path; errors stay as danger rows.
- [ ] The folder page shows back, folder-name title, muted folder path, close, New note
      and New task; the repository row shows the declared path and status (one repo),
      or "No repository linked"; tasks and notes sections have their empty states.
- [ ] New note prompts in the folder root and opens the note; New task appends to
      `Inbox.md` and creates it when missing; both refresh the page.
- [ ] The legacy page shows the title, note path, banner, first repo and its tasks; New
      note, New task and the notes section are hidden.
- [ ] Tasks show open first and closed dimmed; `Space` toggles, `Enter` opens the source
      note, and the context menu mirrors both; selection skips nothing hidden.
- [ ] Notes rows open on click and offer Open and Open in new tab; the marker is hidden.
- [ ] List/Board/Timeline, milestones, owners and the commit list are deleted.
- [ ] One background pass loads projects and tasks; opening the page does not rescan the
      index twice.
- [ ] The project tab shows the new title, survives rename/move remap and closes cleanly
      when the project is gone.
- [ ] Tests cover the merged list, folder page, legacy page, capture target and combined
      load; `cargo test -p app-ui --lib` and `./scripts/check.sh` pass.
- [ ] UI evidence is recorded (X11 screenshot or a Wayland run with logs).

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M10-002a-project-page`, split from M10-002.
