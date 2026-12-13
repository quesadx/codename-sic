---
id: M16-003
title: Backend hardening
phase: M16
status: doing
depends_on: [M15-011]
branch: task/M16-003-backend-hardening
---

## Goal

Close audited backend defects: data-loss races, whole-operation aborts caused by one bad
file, panics on stale offsets, and silent drops of user data.

## Scope

In: `app-core` (vault, index, task), `app-projects`, `app-git`, `app-runtime` config
writes. One regression test per fix.

Out: `app-ui`, `app-sync`, the `write_note` change-check API, calendar import dedupe,
calendar delete-to-trash.

## Acceptance criteria

- [ ] Trash name exhaustion errors instead of overwriting.
- [ ] `rename` of a file never clobbers a file created in between.
- [ ] One unreadable note does not abort rebuild/rescan/sync_paths.
- [ ] One unreadable folder does not abort `list_entries`.
- [ ] A corrupt index file is moved aside to `.corrupt` and recreated.
- [ ] `projects.json` keeps unknown keys; bad paths are dropped; no `expect`.
- [ ] `app-git` only reports a folder that is itself a repo.
- [ ] `Task::set_due` cannot panic on stale offsets.
- [ ] Notes over 64 MiB are rejected with a typed error and skipped by indexing.
- [ ] Trailing task metadata scan is not quadratic.
- [ ] Frontmatter YAML errors are logged.
- [ ] Config `write_atomic` uses create_new, unique names and parent fsync.
- [ ] `nix develop -c ./scripts/check.sh` green.

## Log

## Result
