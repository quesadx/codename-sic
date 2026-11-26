---
id: M5-003
title: Repo linking and local git status
phase: M5
status: doing
depends_on: [M5-001]
branch: task/M5-003-local-git
---

## Goal

Link a project to one or more local git repositories through its `repos:` frontmatter and
show the repo's current branch, dirty state, ahead/behind counts and recent commits in the
project dashboard. Read-only: no network, no index writes, no repository mutation.

## Context

- Stack §8: `git2 0.21.0` with `default-features = false` for local read operations;
  network (fetch/pull/push) is the system `git` CLI and comes later.
- Stack §13: `app-git` owns git2 and the CLI wrapper.
- M5-001 parses `repos`; M5-002 renders the dashboard.
- Bundled libgit2 is C; the dev shell provides the toolchain. Check `cargo tree` for
  `openssl-sys`/`aws-lc-sys` after adding the dependency.

## Scope

In:

- New workspace crate `app-git` with `git2 =0.21` (`default-features = false`, no network
  features), `thiserror`, `jiff` for commit times.
- `Repository::discover(path)`: open the repo at a directory (walking up like git);
  errors name the path.
- Read models: current branch or detached HEAD, `ahead`/`behind` against the configured
  upstream when one exists, status counts split into staged, unstaged, untracked and
  conflicted, and the last N commits (short id, summary, author, commit time).
- `app-projects`: `repo_path(vault_root, declared)` resolves an entry to a path (absolute
  kept; relative joined to the vault root; empty entries skipped) so the view and later
  forge code share one rule. Snapshot loading itself stays in `app-ui`, which calls
  `app-git`; `app-projects` does not depend on git2.
- `app-ui`: load the open project's repo snapshots off the UI thread; a missing path,
  non-repo directory or broken repo is a per-entry error that does not hide other repos
  or the project.
- Project dashboard lists each repo: label, branch, counts, ahead/behind, and the recent
  commits. A refresh action (key or command) re-reads them.
- Tests with temporary repos created through git2: init + commit is clean; a modified
  file, an untracked file and an index-staged file produce the right counts; branch and
  log values; missing path and non-repo errors; a project with two repos where one fails.
- D-0028 records the git2 read-only boundary, bundled libgit2 and the CLI deferral.

Out:

- Fetch/pull/push, clone, authentication, credential helpers, worktrees and submodules.
- Writing the repo, staging, committing or checkout from the app.
- Blame, diff rendering and forge calls.
- A repo picker; the user edits `repos:` in frontmatter.

## Acceptance criteria

- [ ] A project note's relative and absolute `repos:` entries open and show branch,
      staged/unstaged/untracked counts, ahead/behind and recent commits.
- [ ] A clean repo reports zero changes; a modified, staged and untracked file each count
      once in the right bucket.
- [ ] A missing or non-repo path shows a per-repo error and the other repos still load.
- [ ] The app never writes to the repository or the network during status/log reads.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-git
nix develop -c cargo test -p app-projects
nix develop -c ./scripts/check.sh
```

Record the temporary repo setup, the status fixtures and the dashboard evidence in the
log. UI evidence: run the app against a vault with a linked repo and record what was seen.

## Log

- 2026-11-25 agent: cut from the PLAN M5 order after M5-001.
- 2026-11-26 agent: started on branch `task/M5-003-local-git`; snapshot loading kept in
  `app-ui` so `app-projects` stays free of git2 and only resolves paths.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
