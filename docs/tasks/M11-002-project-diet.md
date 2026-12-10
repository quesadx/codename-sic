---
id: M11-002
title: Project diet, one identity and the work surface
phase: M11
status: todo
depends_on: [M11-001]
branch:
---

## Goal

One project identity: a vault folder with `_project.md`. Delete the legacy
`type: project` path outright and make the page the folder's work surface — repository,
open tasks, done count and actions, no notes list. The Projects pane stays an index, the
tree carries a muted project marker, and the page shares `task_selected`.

## Context

- The plan is [plans/markdown-first.md](../plans/markdown-first.md), step 2; the decision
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

- [ ] `Project`, `ProjectRecord`, `parse`, `ProjectRef::Legacy`, the legacy capture
      fallback and their tests are deleted. `ProjectError` stays for marker `repo:`
      parsing.
- [ ] A note with `type: project` behaves like any note; its tasks group by folder or No
      project, and it never opens a project page.
- [ ] The Projects pane is an index: marker folders with open-task and note counts and
      New project. Selecting the pane does not change the content surface.
- [ ] Marker folders carry a muted marker in the Notes tree and offer **Open project** in
      the folder context menu. The marker is derived from the note list, not extra I/O.
- [ ] The page header has back, title (opens `_project.md`), folder path, New note, New
      task and close; the body has one repository row, the open tasks in `sort_tasks`
      order and a muted done count. There is no notes list.
- [ ] Page task rows keep the Tasks actions (Space toggles, `d` sets due, Enter opens the
      source note), share `task_selected`, and are clamped to the open tasks.
- [ ] Open repository hands the resolved path to the OS file manager. Change/remove stay
      in the row context menu; a dirty marker refuses a repo change and a picked folder
      must resolve to a git repository.
- [ ] Capture order is the open project, then the active note's project folder, else the
      vault Inbox.
- [ ] Tests cover the deleted legacy path, tree marker and menu, page actions, done
      count and Open repository; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-projects
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

## Result
