---
id: M11-002
title: Project diet, one identity and the work surface
phase: M11
status: done
depends_on: [M11-001]
branch: task/M11-002-project-diet
---

## Goal

One project identity: a vault folder with `_project.md`. Delete the legacy
`type: project` path outright and make the page the folder's work surface — repository,
open tasks, done count and actions, no notes list. The Projects pane stays an index, the
tree carries a muted project marker, and the page shares `task_selected`.

## Context

- The plan is [plans/markdown-first.md](../archive/plans/markdown-first.md), step 2; the decision
  is [D-0038](../decisions/0038-project-page-job.md).
- The app has no users, so there is no migration and no release note for the removed
  legacy path.
- `app_projects` already resolves `repo:` and `repo_path`; the page already owns the
  repository row and the repo context menu.

## Scope

In: `app-projects/src/lib.rs`, `app-ui/src/shell/{mod,projects,tasks,sidebar,status_bar,tree,panes,render,palette,tests}.rs`,
this task file.

Out: the calendar, a second content root, editable external files, a relative picker, an
index note, project events.

## Acceptance criteria

- [x] `Project`, `ProjectRecord`, `parse`, `ProjectRef::Legacy`, the legacy capture
      fallback and their tests are deleted. `ProjectError` stays for marker `repo:`
      parsing.
- [x] A note with `type: project` behaves like any note; its tasks group by folder or No
      project, and it never opens a project page.
- [x] The Projects pane is an index: marker folders with open-task and note counts and
      New project. Selecting the pane does not change the content surface.
- [x] Marker folders carry a muted marker in the Notes tree and offer **Open project** in
      the folder context menu. The marker is derived from the note list, not extra I/O.
- [x] The page header has back, title (opens `_project.md`), folder path, New note, New
      task and close; the body has one repository row, the open tasks in `sort_tasks`
      order and a muted done count. There is no notes list.
- [x] Page task rows keep the Tasks actions (Space toggles, `d` sets due, Enter opens the
      source note), share `task_selected`, and are clamped to the open tasks.
- [x] Open repository hands the resolved path to the OS file manager. Change/remove stay
      in the row context menu; a dirty marker refuses a repo change and a picked folder
      must resolve to a git repository.
- [x] Capture order is the open project, then the active note's project folder, else the
      vault Inbox.
- [x] Tests cover the deleted legacy path, tree marker and menu, page actions, done
      count and Open repository; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-projects
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M11-002-project-diet`. `app-projects` loses `Project`,
  `ProjectRecord`, `parse`, the `type: project` scan and its tests; `load` reads note
  paths only, and `marker_folder` is public for the tree.
- 2026-12-10 agent: `ProjectRef` is gone. The Projects list is a plain sorted marker
  list; the page takes `&FolderProject`, its title opens `_project.md`, and the body is
  the repository row, open tasks and the done count. The notes list and legacy banner
  are deleted.
- 2026-12-10 agent: page tasks share `task_selected` and hold only open tasks; the one
  clamp considers the page surface. `task_action_index`, keyboard handling and status
  bar use the shared selection.
- 2026-12-10 agent: the tree derives project folders from `_project.md` note paths and
  renders a muted 4px marker; the folder aria label says "project folder" and the context
  menu offers Open project.
- 2026-12-10 agent: Open repository resolves `repo:` through `app_projects::repo_path`
  and calls `cx.open_url(file_url(path))`; a missing path shows an inline message. The
  dirty-marker refusal is tested.
- 2026-12-10 agent: capture reads the marker file for the active note's folder; the
  legacy note fallback is gone.
- 2026-12-10 agent: tests cover the ordinary `type: project` note, tree marker and Open
  project, page title/due/toggle/done count, Open repository, dirty-marker refusal and
  the project surface rule. app-ui has 216 tests; app-projects 11.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. A project now has one identity: a vault folder with `_project.md`. The legacy
`type: project` parser, types, capture fallback and page path are deleted; such a note
opens as an ordinary note and its tasks group under No project. The Projects pane is an
index, the tree marks marker folders and opens them from the folder menu, and the page is
the folder's work surface: title opens the marker, one repository row with Open
repository, the open tasks with the Tasks actions, and a muted done count. Page and pane
share one task selection. Verification: 216 app-ui tests, 11 app-projects tests and the
full check pass.
