---
id: M5-002
title: Projects pane and project detail
phase: M5
status: done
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
  `ctrl-shift-b`), added to the keymap table and the compile-time action list.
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

- [x] The Projects pane lists only `type: project` notes, ordered by status and title,
      and shows their status and owners.
- [x] Selecting a project and pressing Enter shows its owners, milestones and repo
      strings, plus exactly the tasks carrying that project name; `e` opens the note.
- [x] Enter on a task opens its source note; a dirty buffer refuses both actions with the
      existing message.
- [x] An empty vault and a malformed project note are explained without hiding the rest.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-26 agent: added the Projects tab and `projects::ToggleProjects` (`ctrl-shift-b`;
  `ctrl-shift-o` collided with a custom-keymap fixture for `palette::OpenNotes`). The pane
  builds a throwaway index in the background, loads `app-projects`, sorts active → paused
  → done → other by title, and reports per-file errors. Enter opens a read-only dashboard
  (title, status/path, owners, milestones, repo strings, tasks filtered by title or file
  stem); `e` opens the project note, `escape` returns to the note, and up/down/Enter move
  through the dashboard tasks. The dashboard reuses the existing task list and
  `task_row`, so ordering and the dirty-buffer guard are unchanged.
- 2026-11-26 agent: `cargo test -p app-ui` 63/63. New tests cover project/error rows and
  status counts, dashboard fields and task filtering, Enter on a task, `e` opening the
  project note, escape returning to it, and dirty-buffer refusals for both `e` and task
  Enter; the empty-vault test now also checks the Projects pane.
- 2026-11-26 agent: X11 run (`DISPLAY=:0`, `env -u WAYLAND_DISPLAY`) with a fixture vault
  (`Projects/Sic.md` active with two owners, two milestones and two repos, `Projects/Old.md`
  done, `alpha.md` with tasks for `Sic` and `Other`). `/tmp/opencode/m5-002-projects3.png`
  shows the Projects pane (`Sic · active · 2 owners`, `Old · done · 0 owners`,
  `2 projects`); `/tmp/opencode/m5-002-dashboard3.png` shows the dashboard with owners,
  milestones, repos and only the two `Sic` tasks; `/tmp/opencode/m5-002-note3.png` shows
  `Projects/Sic.md` after `e`; `/tmp/opencode/m5-002-escape.png` shows the note view after
  escape. Key injection needed explicit ctrl/shift keydown+keyup.
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy, 220 nextest tests (1
  skipped), doctests, machete, deny, audit and the dependency policy.

## Result

The app has a fourth sidebar pane, Projects, opened with `ctrl-shift-b` or the tab. It
lists indexed `type: project` notes sorted active → paused → done → other, shows status
and owner count, and reports malformed project files inline without hiding the rest.
Enter opens a read-only dashboard with title, status, owners, milestones, repo strings
and exactly the tasks whose `project:` metadata matches the project title or file stem.
`e` opens the project note, escape returns to it, and up/down/Enter navigate the
dashboard tasks. Loading and empty states match the existing panes, and all note/task
switches reuse the dirty-buffer guard.

Follow-ups: M5-003 resolves `repos:` into git status, M5-004 adds board/timeline views
and richer in-dashboard interaction, and M5-005 adds follow-up state. The dashboard is
read-only by design; editing milestones stays in the note.
