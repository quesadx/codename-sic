---
id: M15-008
title: Repo status in the hub
phase: M15
status: doing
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

- [ ] The hub shows branch, dirty count, ahead/behind and the last 3 commits for a
      repository, loaded in the background without blocking the page.
- [ ] A missing, broken or non-git repo path shows an error state, not a stall; the path
      and Open stay.
- [ ] The section is hidden when the project has no repository.
- [ ] No git write is issued; `app-git` stays read-only.
- [ ] Tests: snapshot mapping, loading and error states.
- [ ] X11 screenshot of a repo hub recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-git -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
