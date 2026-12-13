---
id: M20-001
title: Repositories folder and repo picker
phase: M20
status: done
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

- [x] `repos_root` loads from settings (`~/` expands from `HOME`); a relative or missing
      value is ignored with a warning.
- [x] `Link repository` lists the folders under it that hold `.git`, filterable; choosing
      one links it. With no setting or no repos it opens the native picker.
- [x] `Set repositories folder` saves the picked folder to settings.
- [x] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: `Settings.repos_root` (absolute or `~/`), `app_projects::scan_repos`
  (one level), `PaletteMode::Repos` (filterable; confirm uses the original index, per
  gpui-component), `Set repositories folder` command saving through
  `AppPaths::save_repos_root`. The new command sits after Export ICS so the visible head
  of the palette is unchanged. Tests: config, `scan_repos`,
  `link_repository_lists_the_repos_root_and_links_the_chosen_one`. `./scripts/check.sh`
  green. No live UI run.

## Result

`Link repository` offers the repositories under `repos_root`; no repo is registered or
written to. Shortcuts (commented): `~` needs `HOME`; one scan level.
