---
id: M10-002a
title: Project page for folder and legacy projects
phase: M10
status: done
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

- [x] Projects lists folder projects and legacy notes together by title; a row says
      `title · N open · N notes`, or `title · N open · legacy`; duplicate titles show the
      folder or note path; errors stay as danger rows.
- [x] The folder page shows back, folder-name title, muted folder path, close, New note
      and New task; the repository row shows the declared path and status (one repo),
      or "No repository linked"; tasks and notes sections have their empty states.
- [x] New note prompts in the folder root and opens the note; New task appends to
      `Inbox.md` and creates it when missing; both refresh the page.
- [x] The legacy page shows the title, note path, banner, first repo and its tasks; New
      note, New task and the notes section are hidden.
- [x] Tasks show open first and closed dimmed; `Space` toggles, `Enter` opens the source
      note, and the context menu mirrors both; selection skips nothing hidden.
- [x] Notes rows open on click and offer Open and Open in new tab; the marker is hidden.
- [x] List/Board/Timeline, milestones, owners and the commit list are deleted.
- [x] One background pass loads projects and tasks; opening the page does not rescan the
      index twice.
- [x] The project tab shows the new title, survives rename/move remap and closes cleanly
      when the project is gone.
- [x] Tests cover the merged list, folder page, legacy page, capture target and combined
      load; `cargo test -p app-ui --lib` and `./scripts/check.sh` pass.
- [x] UI evidence is recorded (X11 screenshot or a Wayland run with logs).

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M10-002a-project-page`, split from M10-002.
- 2026-12-10 agent: `Projects` merges `FolderProject` and legacy `ProjectRecord` in one
  title order; rows carry open-task and note counts and show the path on duplicate
  titles. The old status sort, `task_belongs`, board, timeline and milestone helpers are
  deleted.
- 2026-12-10 agent: the page renders the folder header, one repository row, tasks
  (open first, closed dimmed) and notes (marker hidden). Legacy pages show the banner,
  first `repos:` entry and tasks, with folder actions and the notes section hidden.
- 2026-12-10 agent: `load_projects` builds the index once and returns both project and
  task results; a task-query failure leaves the project list visible and omits the open
  count. `capture_task` takes a target; New task writes `Inbox.md`. Rename remaps the
  open project path; a vanished project closes to the list with "Project not found".
- 2026-12-10 agent: `cargo test -p app-ui --lib`: 200 passed (16 project-focused,
  including the legacy page, new note, new task, duplicate titles and vanished project).
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/sic-m10a-vault`: the list showed
  `Sic · 1 open · 2 notes` and `Zed · 1 open · legacy`; the folder page showed
  `main · clean`, `aad96a5 initial`, the open task selected, the closed task dimmed and
  the two notes with the marker hidden; the legacy page showed the banner, repo and task
  with no New note/New task. Screenshots: `/tmp/opencode/sic-m10a-page2.png`,
  `/tmp/opencode/sic-m10a-legacy3.png`.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. The Projects pane is one alphabetical list of folder projects and legacy notes;
folder rows show open and note counts, legacy rows say `legacy`, duplicate titles show
the path, and malformed or nested markers stay as danger rows. The folder page is an
actionable view of one folder: back, folder-name title, path, close, New note, New task,
one repository row with branch/change/ahead-behind/last commit or a danger line, tasks
with closed rows dimmed, and notes with the marker hidden. New task captures into the
project's `Inbox.md`, and a task-query failure no longer hides the project list. The
legacy page keeps its banner, first repo and tasks and hides folder actions. Projects and
tasks load in one index pass; the project tab follows renames and closes cleanly when
the folder is gone. Verification: 200 app-ui tests pass, the full check is green, and
the X11 screenshots above record both pages.
