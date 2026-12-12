# D-0046: Projects come from a registry and `.git`; the page becomes a hub

- Status: proposed
- Date: 2026-12-12
- Task: M15-007
- Amends: D-0036, D-0038, D-0040, D-0041

## Context

A project is a folder containing `_project.md` (D-0036). The marker is a file written
inside user folders: it dirties a repository's `git status`, appears in the Garden, in
search and as a `Compilers` tab title, and needs hiding. The project page (D-0038) is thin:
a repo path, **Open** and a task list, with no description, progress, recent notes or git
state (D-0041 removed the status on purpose). Most projects are repositories and need no
setup at all.

## Decision

- **Registry plus `.git`.** A folder is a project if it is listed in
  `.ksic/projects.json` or contains `.git`. ksic writes no marker file in any project
  folder. `_project.md` is discarded: no special meaning, no import, no hiding. An
  existing one is an ordinary note, and a folder holding one is not a project until it is
  registered or is a repo. ksic never creates or deletes it.
- **`projects.json`:** `{ "projects": [ { "path", "name"?, "description"?, "repo"?,
  "hidden"? } ] }`. `path` is vault-relative and the only required key; `name` defaults
  to the folder name; `repo` links a repository elsewhere with D-0041's semantics;
  `hidden` suppresses an auto-detected repo from the Projects view without deleting
  anything. File rules (atomic write, hand edits tolerated, unreadable means defaults and
  a warning, never overwrite a file that fails to parse) are D-0048's.
- **Auto-detect:** a folder with `.git` is a project whose `repo` is itself. Only project
  discovery stops at a repo (no nested detection); the note walk still descends, so a
  repo's `.md` files stay in the tree, search and index.
- **Repo projects have no tasks in the hub.** Capture and hub **New task** never write
  inside a repo (D-0048), so the hub hides Open tasks and Progress for a repo project.
- **Registry upkeep.** Rename or move updates an entry's `path` in the same pass that
  rewrites links (D-0042). An entry whose folder is gone shows as "missing" with a
  one-click remove and is never pruned silently. "Use as project" and "New project" add an
  entry; "Remove project" deletes the entry only, never the folder.
- **Hub (a tab per project, one scrolling column):** header with title, path and New
  note / New task / New event; Overview (registry `description`, editable in place, and
  the folder's `README.md` read-only if present); Progress (`n of m tasks done`, next due);
  Open tasks; Events anchored in the project; Recent notes (last 8 edited); Repository.
  The Projects view is the list: open-task count, next due, last activity and repo
  branch/dirty per row, sorted by last activity, with a search box.
- **Repository state returns, read-only** (amends D-0041): branch, dirty count,
  ahead/behind and the last 3 commits from the existing `app_git` snapshot, loaded in the
  background (M15-008). The path and **Open** row stay. `app-git` stays read-only (D-0028).
- **One lookup.** Task and event project membership is one longest-path-prefix match over
  the project set. The event link picker (D-0040/D-0043) lists projects from this set
  instead of the marker.

## Consequences

Repositories become projects with no setup and stay clean under `git status`. The
Projects pane, the thin page and every legacy-marker rule go away. One cost, accepted: a
non-repo folder that was a project only through its marker stops being one after M15-007
until re-added with "Use folder as project", one click each; the note is untouched and the
release note says so. A durable registry now lives in `.ksic/` (D-0048). A folder renamed
outside ksic orphans its entry until the user removes it. The hub's task features need
`Tasks.md` (D-0048) and the shared row (D-0047). Revisit nested projects or a repo-task
path only on a concrete request.
