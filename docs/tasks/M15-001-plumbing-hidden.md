---
id: M15-001
title: Plumbing hidden
phase: M15
status: doing
depends_on: []
branch: task/M15-001-plumbing-hidden
---

## Goal

`calendar/` and `.ksic/` never surface as a note, folder, plant, search hit or tab title.

## Context

- `docs/plans/overhaul.md` ("Plumbing, made clean"): `calendar/` shows in the tree and
  `.ksic/` can reach the Garden and search. Events stay in `calendar/` (D-0048); only the
  view changes.
- `_project.md` is not filtered here. It keeps working as the project marker until
  M15-007 drops it, then it is an ordinary note.
- Project tabs are titled by the project name, not `_project.md`.

## Scope

In: the tree builder and the note walk filters, Garden/search inputs, project tab titles,
tests.

Out: moving `calendar/`, any `_project.md` change, the index schema.

## Acceptance criteria

- [ ] `calendar/` and `.ksic/` are absent from the vault tree.
- [ ] Neither appears as a Garden plant, a search hit or a quick-switcher row.
- [ ] A project tab is titled by the project name, never `_project.md`.
- [ ] Calendar events still load, write and delete in `calendar/`; no file moves.
- [ ] `_project.md` still marks projects and still opens (unchanged behaviour).
- [ ] Tests cover the filter in the tree, the note walk and the tab title.
- [ ] X11 screenshot of the tree on a vault with `calendar/` and `.ksic/` recorded in the log.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
