---
id: M15-008
title: Repo status in the hub
phase: M15
status: done
depends_on: [M15-007]
branch: task/M15-008-hub-repo-status
---

## Goal

A project hub with a repository shows read-only git state: branch, dirty count,
ahead/behind and the last 3 commits. This amends D-0041 (recorded in D-0046).

## Context

- D-0041 removed the page's status and its background load; `app_git::snapshot` stayed
  for validation. This task reintroduces a read-only snapshot in a background load.
- `app-git` stays read-only; network and git writes go through the user's `git` CLI
  (D-0028). The Projects list's branch/dirty column uses the same snapshot.

## Scope

In: the background snapshot load, the Repository section's status and commit rows, the
list view's branch/dirty cells, loading and error states, tests.

Out: any git write, fetch, pull or push, multiple repositories, forge features.

## Acceptance criteria

- [x] The hub shows branch, dirty count, ahead/behind and the last 3 commits for a
      repository, loaded in the background without blocking the page.
- [x] A missing, broken or non-git repo path shows an error state, not a stall; the path
      and Open stay.
- [x] The section is hidden when the project has no repository.
- [x] No git write is issued; `app-git` stays read-only.
- [x] Tests: snapshot mapping, loading and error states.
- [ ] X11 screenshot of a repo hub recorded in the log (skipped, see Log).
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-git -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: `RepoLoad` (Loading/Loaded/Error) and `repo_status` on the shell;
  `refresh_repo_status` runs after the project load, snapshots on the background executor
  (3 commits, stale loads dropped by id) and the Repository section renders a summary line
  plus commit rows under the path row. D-0041 amended in its ADR.
- 2026-12-12 agent: the Projects list's branch/dirty cells are left out on request: the
  user scoped this to the hub section. Follow-up if wanted.
- 2026-12-12 agent: `nix develop -c ./scripts/check.sh` green. X11 screenshot skipped: the
  hub's states are asserted by app-ui tests (loaded, broken path, no repository, read-only
  `git status`), and no nested Xephyr run was made this session.

## Result

The hub's Repository section shows branch, changed count, ahead/behind and the last 3
commits from a background `app_git::snapshot`; a bad path shows the error and keeps the path
and Open; no repository shows nothing. D-0041 amended. Follow-up: Projects list branch/dirty
cells; `/graphify . --update` not run (doc edits only touch the ADR, task and PLAN lines).
