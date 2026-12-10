# D-0038: One project identity and a project work surface

- Status: accepted
- Date: 2026-12-10
- Task: M11
- Amends: D-0036, D-0016

## Context

M10 made a project a folder containing `_project.md` (D-0036), but kept two identities:
folder projects and legacy `type: project` notes. It also left the project page as a
report that repeated the notes tree and the Tasks pane, with no job of its own. The app
has no users, so the legacy path costs code, tests and a second capture rule without
serving a real vault; the duplicate page makes the same work appear twice and leaves no
obvious place to act.

## Decision

- One project identity: a vault folder containing `_project.md`. Delete the legacy
  parser and types (`Project`, `ProjectRecord`, `parse`), `ProjectRef::Legacy`, the
  legacy page banner, the legacy capture fallback and their tests. `ProjectError` stays
  for marker `repo:` parsing. A note with `type: project` is an ordinary note; its tasks
  group by folder or No project.
- The project page is the folder's work surface: back, title (opens `_project.md`),
  folder path, New note, New task and close; one repository row; the project's open
  tasks in `sort_tasks` order; a muted done count. There is no notes list; the tree is
  the index. Closed tasks are not rows, only the count.
- Page task rows keep the Tasks actions (Space toggles, `d` sets due, Enter opens the
  source note) and share `task_selected`, clamped to the project's open tasks.
- The Projects pane is an index. Selecting it never changes the content surface. Marker
  folders carry a muted tree marker and offer Open project in the folder context menu.
- Capture order is the open project, then the active note's project folder, else the
  vault Inbox. The legacy note target is removed.
- The repository stays optional and read-only: `repo:` in `_project.md`, status through
  the existing `git2` snapshot, Open repository through the OS file manager, and
  Change/Remove in the row context menu. A picked folder must resolve to a git
  repository before anything is written. Paths are absolute unless they are inside the
  vault; hand-written `../code` survives a vault move.

## Consequences

A compatibility path with no users disappears. A `type: project` note opens as a normal
note and its tasks group by folder or No project; no migration or release note is needed.
The page stops repeating the tree and Tasks, so the tree is the one index and the page is
the one scoped work surface. D-0036's legacy-note clause and D-0016's legacy capture
target are removed. The repository row remains the page's only git surface; there is no
second content root and no write path to git.
