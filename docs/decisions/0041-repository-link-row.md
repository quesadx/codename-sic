# D-0041: The repository row is a link, not a status surface

- Status: accepted
- Date: 2026-12-10
- Task: M12-002
- Amends: D-0038
- Amended by: D-0046 (M15-008)

## Context

M10-003 made one optional `repo:` path editable from the project page and rendered the
repository's branch, change counts, ahead/behind and last commit. The course workspace
only needs a project to point at its repository: the status duplicates what the git CLI
already says, costs a background snapshot load and keeps a second copy of repository
state on the page.

## Decision

- The project page shows the declared `repo:` path and one **Open** action. With no
  repository it shows **No repository** and **Link repository**.
- Change repository and Remove repository stay in the row context menu and the palette
  while a project page is open. A picked folder must still resolve to a git repository
  before `repo:` is written; `app_git::snapshot` remains for that validation only.
- The page reads no branch, change count, ahead/behind or commit data, and the `r` key no
  longer reloads a repository. The `repo:` key stays one optional scalar; multiple
  repositories are a later schema change.

## Consequences

The project page is a link surface; repository state lives in the user's git client. The
background snapshot load and its `RepoLoad` state disappear, and `app-git` remains a
read-only validation helper rather than a page feature. No file or frontmatter format
changes, so existing markers keep working.

## Amendment (M15-008, 2026-12-12)

D-0046 returns repository state to the hub, read-only: branch, dirty count, ahead/behind
and the last 3 commits from `app_git::snapshot`, loaded on a background task whenever the
hub loads. The path and **Open** row stay. A failed snapshot shows its error under the row
and never stalls the page; a project with no repository shows nothing. `git2` still only
reads; fetch, pull, push and every write stay with the user's `git` CLI (D-0028). The
"reads no branch" and "`RepoLoad` disappears" lines above no longer hold; `app_git::snapshot`
is no longer validation-only. The Projects list's branch/dirty cells are not built.
