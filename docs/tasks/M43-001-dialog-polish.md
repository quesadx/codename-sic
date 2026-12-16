---
id: M43-001
title: Dialog placeholders, required marks, disabled primaries and fixed errors
phase: M43
status: doing
depends_on: []
branch: task/M43-001-dialog-polish
---

## Goal

Every dialog and one-line prompt follows one form standard: placeholders describe
the value, required labelled fields wear a danger-coloured `*`, the primary action
stays disabled until required fields are filled, and validation errors render as
sentences in one fixed line above the footer, outside the scrolling fields.

## Context

- `docs/DESIGN.md` Rules already fix placeholder copy and the flat dialog anatomy.
- The calendar event form put its error line inside the scrolling fields, so at
  larger zoom levels the reason for a refused save could sit out of view.
- Required state is currently carried by the placeholder word `Required` in the
  calendar title and setup name fields instead of a visible label mark.
- The calendar Save button and the one-line palette prompt rows commit even when
  required values are empty; the setup window and math form already disable theirs.

## Scope

In:

- Calendar event form, math form, setup window and one-line palette prompts.
- Required markers on labelled form fields, disabled primaries, normalized
  placeholders and sentence-case errors.
- `docs/DESIGN.md` and `AGENTS.md` rules for future work.

Out:

- New fields, dialogs, layouts or keybindings; decision dialogs without inputs
  keep their existing anatomy.

## Acceptance criteria

- [ ] Labelled required fields show a danger-coloured `*` and their accessible
      names say required; placeholders describe values, never `Required`.
- [ ] Calendar Save, math Insert/Save, setup Create vault and empty-required
      palette prompt rows stay disabled until filled; typing updates them.
- [ ] Calendar and math errors sit in a fixed line above the footer, visible at
      high zoom without scrolling the fields.
- [ ] Placeholder and validation copy is consistent across dialogs; errors are
      sentences in danger colour with `Role::Alert`.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-16 agent: started; branch `task/M43-001-dialog-polish`.

## Result

Filled when done.
