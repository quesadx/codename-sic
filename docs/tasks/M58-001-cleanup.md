---
id: M58-001
title: Repository and docs cleanup
phase: M58
status: done
depends_on: []
branch: task/M58-001-cleanup
---

## Goal

The repository and docs say what is true: no stale branches or worktrees, PLAN is short,
its History has every closed phase, and the release state is current. M34 (the web build)
is left as it is.

## Scope

In: local and remote branches already merged (or obsolete), worktrees other than the M34
one, `docs/PLAN.md` ("Where we are", "Next", History), `docs/PRODUCT.md` release line,
M30-005's status.
Out: any code change, M34 branch and tasks, M38-001 (its Flatpak boxes are unverified).

## Acceptance

- [x] Only `main` and `task/M34-005-web-webdav-vault` remain locally; `origin` has only `main`.
- [x] PLAN "Where we are" fits on one screen and no longer calls M39 open or 0.1.0 current.
- [x] History has a row for every closed phase.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-19 agent: removed 12 merged branches, 5 clean worktrees, 2 merged remote
  branches. Deleted 3 obsolete unmerged branches (tips `9fec198`, `fcfcb27`, `32ec40e`,
  recoverable from the reflog): the M9 spike and padding tasks are `done` on `main`, and
  `ui-polish-pass` edits the Tasks pane D-0064 cut.
- 2026-12-19 agent: reverted stray example-vault edits (a layout shuffle, a theme
  change, a `{ff{date}}` typo in `Templates/Daily.md`, two notes missing their H1).

## Result

Branches and worktrees cleaned (only `main` and the M34 branch remain, `origin` has only
`main`), PLAN cut from 167 to 118 lines with a current "Where we are" and "Next", History
has every closed phase, PRODUCT names 0.1.4-preview, M30-005 closed as published.
`./scripts/check.sh` passed. Open question, not changed: M38-001 (Flatpak test build) looks
shipped through M46-001 but its boxes are unticked and unverified.
