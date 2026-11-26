---
id: M5-002
title: Projects pane and project detail
phase: M5
status: doing
depends_on: [M5-001]
branch: task/M5-002-project-view
---

## Goal

Show projects in the app: a sidebar Projects pane lists project notes with status, and
selecting one opens a read-only dashboard with owners, milestones, linked repos (paths
only until M5-003) and the tasks whose `project:` metadata names it. From the dashboard
the project note itself can be opened for editing.

## Context

- M5-001 provides `app-projects::Project` and the candidate lookup through the index.
- D-0017/M3-002: sidebar panes build a throwaway in-memory index, share selection and the
  dirty-buffer guard; Task rows already render project metadata.
- `app-core::index::TaskQuery` already filters tasks by `project`.
- Stack §7: list view over the index, custom GPUI elements, quiet chrome.

## Scope

In:

- Fourth sidebar pane `Projects`, action `projects::ToggleProjects` (default
  `ctrl-shift-o`), added to the keymap table and the compile-time action list.
- Loading follows the Tasks pane: build the index on the background executor, find
  `type: project` notes, parse them through `app-projects`, then show rows sorted by
  status (`active`, `paused`, `done`, then other values) and title. Loading, empty and
  error states stay usable.
- Rows show title, status and owner count. Up/down/home/end move the selection; Enter
  opens the project dashboard. `e` in the dashboard opens the project note through the
  existing note-switch guard; `escape` closes the dashboard and returns to the note.
- Project dashboard replaces the note content while it is open: title, status, owners,
  milestone list with due dates and done marks, linked repo strings, and that project's
  tasks (open first, then by due date). Up/down move the task selection; Enter on a task
  opens its source note. The dashboard is read-only.
- The project choice survives switching panes and is refreshed after a save that changes
  a project note.
- Tests: project rows and ordering, dashboard fields and task filter, keys open the
  note/tasks, dirty-buffer refusal, empty vault and a project parse error.
- No new decision record unless the pane layout departs from D-0017.

Out:

- Editing project frontmatter or milestones from the dashboard.
- Kanban and timeline views (M5-004); git status (M5-003); forge calls (M5-005).
- Project creation, templates, drag and drop, search and filters.

## Acceptance criteria

- [ ] The Projects pane lists only `type: project` notes, ordered by status and title,
      and shows their status and owners.
- [ ] Selecting a project and pressing Enter shows its owners, milestones and repo
      strings, plus exactly the tasks carrying that project name; `e` opens the note.
- [ ] Enter on a task opens its source note; a dirty buffer refuses both actions with the
      existing message.
- [ ] An empty vault and a malformed project note are explained without hiding the rest.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m5-002-config nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m5-002-vault
nix develop -c ./scripts/check.sh
```

Record the fixture project notes and tasks, the observed rows/dashboard and the key
behaviour in the log.

## Log

- 2026-11-25 agent: cut from the PLAN M5 order after M5-001.
- 2026-11-25 agent: started on branch `task/M5-002-project-view`; keys fixed as Enter =
  dashboard, `e` = project note, `escape` = back to the note.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
