---
id: M20-001
title: Repositories folder and repo picker
phase: M20
status: doing
depends_on: []
branch: task/M20-001-repos-root
---

## Goal

A student with 20 repositories under one folder (`~/code`) links a course to one in a few
keystrokes, with no per-repo registration and no writes inside any repo.

## Scope

In: setting `repos_root` (hand-editable, plus a palette command that picks it); a one-level
scan for `.git`; a filterable `Link repository` palette list when the setting yields repos,
else the native picker as today. Out: recursive scans, auto-linking a course by name,
the New course flow (M20-002).

## Acceptance criteria

- [ ] `repos_root` loads from settings (`~/` expands from `HOME`); a relative or missing
      value is ignored with a warning.
- [ ] `Link repository` lists the folders under it that hold `.git`, filterable; choosing
      one links it. With no setting or no repos it opens the native picker.
- [ ] `Set repositories folder` saves the picked folder to settings.
- [ ] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
