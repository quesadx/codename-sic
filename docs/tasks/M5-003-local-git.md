---
id: M5-003
title: Repo linking and local git status
phase: M5
status: done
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

- [x] A project note's relative and absolute `repos:` entries open and show branch,
      staged/unstaged/untracked counts, ahead/behind and recent commits.
- [x] A clean repo reports zero changes; a modified, staged and untracked file each count
      once in the right bucket.
- [x] A missing or non-repo path shows a per-repo error and the other repos still load.
- [x] The app never writes to the repository or the network during status/log reads.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-26 agent: added `app-git` with `git2 =0.21` (`default-features = false`).
  `snapshot` discovers the repo (walking up), reports branch/detached/unborn HEAD,
  staged/unstaged/untracked/conflicted counts, ahead/behind when an upstream exists, and
  the newest commits. `app-projects::repo_path` resolves entries against the vault root.
  The dashboard loads snapshots per open project off the UI thread, shows branch, counts,
  ahead/behind and five commits per repo, reports a failed entry inline, and `r`
  refreshes. D-0028 records the read-only boundary and the bundled libgit2 choice.
- 2026-11-26 agent: `cargo tree -p app-git` is `git2 0.21 → libgit2-sys 0.18.8+1.9.7`;
  the system probe fails and the bundled C library builds. No `openssl-sys` or
  `aws-lc-sys`. `cargo test -p app-git` 5/5: clean branch/log order and limit, status
  buckets, ahead of a local bare upstream, unborn repo, missing/non-repo errors with the
  path. `app-projects` 10/10 adds the absolute/relative/empty path cases.
- 2026-11-26 agent: `cargo test -p app-ui` 64/64. The project fixture now links a real
  one-commit `repo` and a `missing` entry; tests assert `main · clean`, the commit line,
  the per-repo error and that `r` picks up a modified file as `1 unstaged`.
- 2026-11-26 agent: X11 run with a vault whose project links the actual sic repository and
  a missing path. `/tmp/opencode/m5-003-git-dashboard.png` shows
  `task/M5-003-local-git · 5 unstaged · 3 untracked`, the five recent commits, the
  `missing` entry's `cannot open a git repository ... NotFound` error, and the project
  task. `r` reloaded the same state (`/tmp/opencode/m5-003-refreshed.png`).
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy, 227 nextest tests (1
  skipped), doctests, machete, deny, audit and the dependency policy.

## Result

Projects can point at local repositories with `repos:` paths and the dashboard shows real
git facts: branch, staged/unstaged/untracked/conflicted counts, ahead/behind and the
newest five commits, one entry per repository. Failures are per repo and never hide the
others or the project; `r` reloads. `app-git` is read-only and offline (`git2 0.21`,
bundled libgit2, no OpenSSL/TLS features), and `app-projects::repo_path` is the single
absolute/relative rule. D-0028 records the boundary.

Follow-ups: M5-004 can place milestones and task cards beside these repos; M5-005 adds
forge follow-ups. Fetch/pull/push, diff/blame, submodules and worktrees remain later work
through the system `git` CLI.
