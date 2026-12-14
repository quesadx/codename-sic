---
id: M15-007
title: Projects registry, view and hub
phase: M15
status: done
depends_on: [M15-003, M15-005, M15-006]
branch: task/M15-007-projects-registry-hub
---

## Goal

Projects come from `.ksic/projects.json` and `.git`, the Projects view lists them, and
each project opens as a hub tab. `_project.md` stops being a marker. D-0046 was accepted
with the request to do this task.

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

- [x] A folder is a project if it is in `projects.json` or contains `.git`; ksic writes no
      file in any project folder except a `Tasks.md` the user asked for.
- [x] `_project.md` has no special meaning: it opens as an ordinary note and a folder
      holding one is not a project until registered or a repo.
- [x] The note walk still descends into repos; their `.md` files stay in the tree, search
      and index.
- [x] The Projects view lists projects with open-task count, next due, last activity and
      the repository mark (branch/dirty is M15-008, see the log), sorted by last activity, with search and an empty state offering
      **New project** and **Use folder as project**.
- [x] A hub is one tab per project with header actions, a description edited through the
      palette prompt (see the log) that writes `projects.json`, a read-only `README.md`, Progress, Open tasks, Events,
      Recent notes (8) and the repository path with Open; a repo hides tasks and Progress.
- [x] Hub **New task** appends to `<folder>/Tasks.md`, or to the inbox with a note for a
      repo; `git status` of a repo project stays clean.
- [x] Renaming or moving a folder updates its entry's `path`; a gone folder shows
      "missing" with a one-click remove and is never pruned silently; **Remove project**
      deletes the entry only.
- [x] The event link picker and project lookup read the registry, not the marker.
- [x] The sidebar Projects pane is gone.
- [x] Tests: registry round-trip and unreadable file, auto-detect, rename path update,
      missing state, repo hides tasks.
- [x] X11 screenshots of the list and a hub recorded in the log.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: **D-0046 accepted** (the user asked for this task, which its precondition names); status
  line in `docs/decisions/0046-project-hub-registry.md` set to `accepted`. D-0045/D-0047/D-0048 stay `proposed`.
- 2026-12-12 agent: **domain (`app-projects`, rewritten).** `.ksic/projects.json` is a serde type
  (`Registry`/`Entry`: `path` required, `name`, `description`, `repo`, `hidden`); read with
  `serde_json_lenient` so hand edits (comments, trailing commas) load; a missing file is empty and an
  unreadable one is `RegistryError::Parse`, which every writer returns before touching the file, so a broken
  file is never overwritten. Writes go through the new `app_runtime::workspace::write_ksic_file` (atomic, makes
  `.ksic/` and its `.gitignore`, which lists only `workspace.json`). `load` merges the registry with the
  repositories the vault walk reports; `discover` is the same without notes for the tree. `create`/`register`/
  `remove`/`set_description`/`set_repo`/`retarget` are the only writes and none touches a project folder.
  The vault root is never a project (a vault kept in git would otherwise swallow every note); a repository
  inside a repository is not a project; the marker constants, `declared_repo`, the nesting errors and
  `_project.md` parsing are gone. `FolderProject` now has `folder` (identity), `description`, `repo`
  (the entry's, else the folder itself), `is_repo`, `missing`, `notes`, `recent` (8 newest) and `last_activity`.
  `app_core::Vault::list_entries` gained `repos` (folders holding a `.git`); the walk still descends, so a
  repository's notes stay in the tree, search and index (test in `app-core/tests/vault.rs`).
- 2026-12-12 agent: **UI.** `Tab::Projects` (list, singleton, `ViewEntry::Projects`) and `Tab::Project` hubs
  keyed by folder (`ProjectTab.marker` became `folder`; old saved `.../_project.md` hub entries restore as
  "Project not found" and close). The sidebar Projects pane, `project_body`, the pane key handler and
  `SidebarPane::Projects` are removed; a `tab-projects` rail cell opens the tab and lights for the list and
  for a hub; `show_projects` keeps the sidebar on Notes. List rows: title, `n open`, `next <date>` (not for a
  repository), last-edit date, `repository`, or `missing`; sorted by last activity; search box (`/` focuses it,
  Escape/Enter/Down hand the keys back); empty state offers New project and Use folder as project.
  Hub, one scrolling column: header (Projects back, title, path, New note / New task / New event / Remove
  project / close), Overview (description, README.md rendered read-only), Progress (`n of m tasks done`, bar,
  next due), Open tasks as shared `item_row`s, Events, Recent notes, Repository (path, Open). A repository
  hides Tasks and Progress, and its keys find no task. A missing folder shows one line and Remove project.
- 2026-12-12 agent: **routing.** `capture_route` on a hub target is `<folder>/Tasks.md` (created on first
  use by the existing capture path); a hub inside or on a repository routes to the inbox and the prompt says
  "<name> is a repository, adding to Inbox instead". `git status` of a repository project stays clean (test).
- 2026-12-12 agent: **registry upkeep.** `retarget_entry` (rename and move) calls `app_projects::retarget` after
  the filesystem rename, in the same pass that rewrites links; a registry that cannot be read is reported in the
  notice and left alone. Trashing a registered project's folder keeps the entry, shown as missing, until the
  user removes it; a detected repository whose folder goes just disappears and its hub closes. **Remove
  project** deletes the entry only; for a repository it sets `hidden` (otherwise detection would bring it
  back) and never touches the folder.
- 2026-12-12 agent: **lookup and picker.** `Projects::owner` stays the one longest-folder match; the event link
  picker and `nearest_project_folder` read `Shell::project_folders` (the loaded list, else registry plus
  repositories), never the marker. The tree's folder marks and its menu (`Open project`, `Use as project`) come
  from `app_projects::discover`.
- 2026-12-12 agent: decisions and deviations, for the user to veto:
  - **Description edit** goes through the palette one-line prompt (`PaletteMode::ProjectDescription`, also the
    command "Edit project description"), not an inline input: AGENTS.md says one-line entry stays in the
    palette. The hub text is the click target and the empty state reads "Add a short description".
  - **List repo branch/dirty** is not shown: the acceptance line lists it, but the plan assigns the read-only
    git snapshot to M15-008; the row says `repository` until then.
  - Hub **Events** keeps its own row (not the shared `item_row`); the Day panel already uses `item_row`.
  - `shortcut:` the registry drops unknown keys on the next save; README read, mtime stats and git remote
    lookups run on the UI/background thread as commented in code.
- 2026-12-12 agent: tests. Removed `tests/projects_pane.rs` (the pane and marker are gone) and wrote
  `tests/projects_tab.rs` (26 tests): list order/labels/status, search, empty state, hub sections and
  one-tab-per-project, repository hides tasks and progress, note walk descends into a repository, hub New task
  writes `Tasks.md` only, repository hub captures to the inbox and `git status` stays clean, New project and
  Use folder as project write only the registry, a marker note is an ordinary note, rename and move update
  the entry, missing state plus explicit remove, trash keeps the entry, Remove project (entry only, repository
  hidden), unreadable registry warns and is never overwritten, description round trip, link picker and lookup
  read the registry, tree marks and menu, remote-host marks, linked events and prefilled New event, rail opens
  the list, header fits at 640 px, tab title and restore entry, hub task toggle. `app-projects` has 16 unit and
  property tests (registry round trip, comments tolerated, unreadable never saved, auto-detect and stop at a
  repository, root is not a project, create/register write only the registry, hide/unhide, retarget prefix
  rules, missing, recent order, arbitrary text never panics). Other test files moved their fixtures from
  `_project.md` to the registry (`write_registry`).
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` passed (fmt, clippy -D warnings, tests, licences, task
  board, dependency policy). `/graphify . --update` semantic pass not run, as in M15-003…006; `graphify
  update .` refreshes the code graph on commit.
- 2026-12-12 agent: X11 evidence under Xephyr `:153` on a seeded vault (`Projects/Compilers` and `Projects/Thesis`
  in the registry, `Archive/old` listed but absent, `code/ksic-tool` a git repository), screenshots in
  `/tmp/claude-1000/-home-quesadx-github-codename-sic/722a2d82-d861-4d29-a2b3-70b408d04a63/scratchpad/shots/`:
  - `01-list.png`: the Projects tab beside the notes tree: `ksic-tool` (repository), `Compilers - 1 open - next
    2026-12-18`, `Thesis - 1 open`, `old - missing` in red; status bar `4 projects`; the tree marks the repository.
  - `02-hub.png`: the repository hub: path, Recent notes and the repository path with Open; no Tasks or
    Progress; "Add a short description"; status bar `Repository`.
  - `03-hub-compilers.png`: the Compilers hub: description, rendered README, `1 of 2 tasks done - next: Read
    ch.4 (2026-12-18)` with the bar, the open task as a shared row (`Compilers - Week 3 - 18 Dec`), Recent notes,
    Link repository; status bar `1 open task - 1 closed task`.

## Result

A project is a folder in `.ksic/projects.json` or holding a `.git`, and ksic writes nothing inside it:
`_project.md` is an ordinary note, the sidebar Projects pane and the marker code are gone, and the list and
each hub are tabs. The list shows open tasks, next due, last activity and the repository mark, newest first,
with search and an empty state; a hub shows description, README, progress, open tasks, events, recent notes and
the repository path, and a repository hides tasks and progress. Hub New task writes `<folder>/Tasks.md`, or the
inbox with a note for a repository, which stays `git status` clean. Rename and move update entry paths, a gone
folder shows as missing until removed, Remove project deletes the entry only, and the event link picker and
every project lookup read the registry. Tests per rule and the full check pass.

Follow-ups, already planned: M15-008 adds the read-only repository status (branch, dirty, ahead/behind, commits)
to the hub and the list's repository mark; M15-009 adds Home and the five-cell rail; M15-011 rewrites DESIGN
and PRODUCT (the "Projects" rail cell and the removed `_project.md` marker rule). The release note must say a
non-repository folder that was a project only through its marker needs **Use folder as project** once.
D-0045, D-0047 and D-0048 still need the user's acceptance.
