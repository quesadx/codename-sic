---
id: M10-003
title: Repository link and status
phase: M10
status: done
depends_on: [M10-001, M10-002a]
branch: task/M10-003-repository-link
---

## Goal

A folder project links one local repository through the native folder picker, stores
only the `repo:` key in `_project.md`, and shows branch, changes, ahead/behind and the
last commit. Change and Remove use the same setter. A non-git folder is refused with an
inline error and no write.

## Context

- M10-002a renders the declared `repo:` and reads `app_git::snapshot`; there is no way
  to set, change or remove it from the app.
- `app_core::frontmatter` splits and parses the block but has no writer. The setter must
  preserve every other key and the body byte-for-byte.
- Paths inside the vault are stored relative to the vault root; other paths stay
  absolute. The value is written as a quoted YAML string.
- Legacy project notes stay read-only: no link, change or remove on their page.

## Scope

In: `app-core/src/frontmatter.rs`, `app-projects/src/lib.rs`,
`app-ui/src/shell/{mod,projects,palette,panes,tests}.rs`, this task file.

Out: multiple repositories, remote URL resolution, fetch/pull/push, forge access,
repo file browsing (M10-004 removes the rest of the forge path).

## Acceptance criteria

- [x] A folder page with no repo shows **Link repository**; the native folder picker
      accepts a folder that resolves to a git repository and writes only `repo:`.
- [x] A path inside the vault is stored relative to the vault root, outside stays
      absolute, and the value is quoted; no frontmatter gets a fresh block, an existing
      key is replaced, unknown keys and the body stay byte-identical, and Remove deletes
      only the key.
- [x] A non-git or missing folder is refused with an inline danger line and no file
      change; notes and tasks keep working.
- [x] Change and Remove are available from the repository row and palette while the
      page is open; the status reloads after each write.
- [x] The legacy page has no link, change or remove action.
- [x] Tests cover the setter (no frontmatter, existing key, unknown keys, quoting,
      removal), path storage and the refusal; `cargo test -p app-core`,
      `cargo test -p app-projects`, `cargo test -p app-ui --lib` and
      `./scripts/check.sh` pass.
- [x] UI evidence is recorded.

## Verification

```
nix develop -c cargo test -p app-core
nix develop -c cargo test -p app-projects
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M10-003-repository-link`. `frontmatter::set_string`
  inserts, replaces or removes one top-level scalar while keeping every other byte; it
  quotes values, escapes controls, keeps CRLF and adds a block when none exists.
- 2026-12-10 agent: `app_projects::repo_value` stores a picked path relative to the
  vault when possible and `.` for the vault root. `set_project_repo` validates with
  `app_git::snapshot`, refuses a dirty marker or non-git folder without writing, then
  reloads the project list; `load_projects` now refreshes the status line as well.
- 2026-12-10 agent: the repository row has **Link repository** when none, a
  Change/Remove context menu when linked, and an inline danger line for refusals. The
  palette lists the matching project actions while a folder page is open. Legacy pages
  keep a read-only repository row.
- 2026-12-10 agent: tests: app-core set_string (5 cases and a proptest), app-projects
  path storage, app-ui link/write/remove and non-git refusal.
- 2026-12-10 agent: X11 run on `:0` with `/tmp/opencode/sic-m10c-vault`; the Sic page
  showed `repo`, `main · clean`, `ac37174 initial`; the palette on that page offered
  `Change repository` and `Remove repository`; the Empty page showed `No repository
  linked` and a left-aligned `+ Link repository`. Screenshots:
  `/tmp/opencode/sic-m10c-page.png`, `/tmp/opencode/sic-m10c-palette2.png`,
  `/tmp/opencode/sic-m10c-link3.png`.
- 2026-12-10 agent: `./scripts/check.sh` green.

## Result

Done. A folder project links one local git repository from the native picker, stores a
quoted `repo:` with a vault-relative path when the repository lives under the vault, and
removes or rewrites only that key; unknown keys, comments and the body stay byte-identical.
The page shows branch, change counts, ahead/behind and the last commit, refuses a non-git
folder with an inline message and no write, and reloads the status after every change.
Change and Remove are on the repository row's context menu and in the palette. Legacy
pages keep a read-only repository row. Verification: app-core, app-projects and 207
app-ui tests pass, the full check is green, and the X11 screenshots above record the
linked status, the palette actions and the unlinked page.
