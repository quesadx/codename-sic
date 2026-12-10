---
id: M10-001
title: Project folder model
phase: M10
status: doing
depends_on: []
branch: task/M10-001-project-folders
---

## Goal

A project is a vault folder containing `_project.md`. The folder path is the identity,
the folder name is the title, and every Markdown note under it belongs to the project.
The marker reads one optional `repo:` string. Existing `type: project` notes outside a
project folder stay readable as legacy single-note projects. Nested markers are reported
and ignored.

## Context

- Today `app-projects` only finds notes with `type: project` frontmatter and parses
  status, owners, `repos:` and milestones (D-0027). That model has no place for a
  folder, so tasks can only attach through an invisible `project:` tag.
- The vault walk already skips dot-directories (`Vault::list_notes`), and the index
  stores sorted note paths, so no new directory walk is needed.
- The UI still renders the old project page until M10-002; this task adds the folder
  model beside the legacy one so the workspace stays green.

## Scope

In: `app-projects/src/lib.rs`, `docs/decisions/0036-project-folders.md`,
`docs/decisions/0027-project-frontmatter.md` (status line), this task file.

Out: the project page and Projects pane (M10-002), the repo picker and frontmatter
writer (M10-003), deleting the old project fields and forge code (M10-004), task
metadata and the Tasks pane (M10-005), docs and release note (M10-006).

## Acceptance criteria

- [ ] A folder with `_project.md` is discovered through one index query; the folder path
      is the identity, the folder name is the title, and every indexed `.md` under it
      (including the marker) is a project note, sorted.
- [ ] The marker parses only `repo:`; missing, empty or null is no repo, a non-string
      value or invalid YAML is a per-file error, and other keys are ignored.
- [ ] A vault-root marker is a project whose title is the vault folder name.
- [ ] Legacy `type: project` notes outside project folders still load; inside a folder
      project the folder wins; the legacy repo is the first `repos:` entry.
- [ ] A marker below another project is reported as nested, ignored, and its files stay
      with the nearest ancestor project.
- [ ] `create` makes the folder chain and `# <folder name>` marker, moves no notes,
      and refuses an existing marker, a nested folder and an invalid name.
- [ ] Folder projects sort by title case-insensitively, then path.
- [ ] D-0036 is accepted and D-0027 is marked superseded; tests cover discovery, repo
      parsing, creation, legacy fallback, nesting and note counts.
- [ ] `nix develop -c cargo test -p app-projects` and `./scripts/check.sh` pass.

## Verification

```
nix develop -c cargo test -p app-projects
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: branch `task/M10-001-project-folders`.
