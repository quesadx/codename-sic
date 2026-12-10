---
id: M10-003
title: Repository link and status
phase: M10
status: doing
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
`app-ui/src/shell/{mod,projects,palette,panes,render,status_bar?,tests}.rs`, this task
file.

Out: multiple repositories, remote URL resolution, fetch/pull/push, forge access,
repo file browsing (M10-004 removes the rest of the forge path).

## Acceptance criteria

- [ ] A folder page with no repo shows **Link repository**; the native folder picker
      accepts a folder that resolves to a git repository and writes only `repo:`.
- [ ] A path inside the vault is stored relative to the vault root, outside stays
      absolute, and the value is quoted; no frontmatter gets a fresh block, an existing
      key is replaced, unknown keys and the body stay byte-identical, and Remove deletes
      only the key.
- [ ] A non-git or missing folder is refused with an inline danger line and no file
      change; notes and tasks keep working.
- [ ] Change and Remove are available from the repository row and palette while the
      page is open; the status reloads after each write.
- [ ] The legacy page has no link, change or remove action.
- [ ] Tests cover the setter (no frontmatter, existing key, unknown keys, quoting,
      removal), path storage and the refusal; `cargo test -p app-core`,
      `cargo test -p app-projects`, `cargo test -p app-ui --lib` and
      `./scripts/check.sh` pass.
- [ ] UI evidence is recorded.

## Verification

```
nix develop -c cargo test -p app-core
nix develop -c cargo test -p app-projects
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: cut from the tasks/projects plan; branch pending.

## Result
