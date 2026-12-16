---
id: M43-001
title: Dialog placeholders, required marks, disabled primaries and fixed errors
phase: M43
status: done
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
- The calendar event form put its error line inside the scrolling fields, so at larger
  zoom levels the reason for a refused save could sit out of view.
- Required state was carried by the placeholder word `Required` in the calendar title
  and setup name fields instead of a visible label mark.
- The calendar Save button and the one-line palette prompt rows committed even when
  required values were empty; the setup window and math form already disable theirs.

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

- [x] Labelled required fields show a danger-coloured `*` and their accessible names
      say required; placeholders describe values, never `Required`.
- [x] Calendar Save, math Insert/Save, setup Create vault and empty-required
      palette prompt rows stay disabled until filled; typing updates them.
- [x] Calendar and math errors sit in a fixed line above the footer, visible at high
      zoom without scrolling the fields.
- [x] Placeholder and validation copy is consistent across dialogs; errors are
      sentences in danger colour with `Role::Alert`.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

UI: launched under Xephyr at the app's 160% zoom with `/tmp/opencode/m43-vault2` and
captured `/tmp/opencode/m43-calendar-error.png` (new event: `Title *`, `Date *`,
`Event name`, disabled `Save`, fixed `An event needs a title.` line above the footer)
and `/tmp/opencode/m43-math-form.png` (placeholder `Type LaTeX or use the boxes above`,
disabled `Insert`, fixed `Type a formula.` line above the footer). Xephyr was started
directly from the store path because it is not in the dev shell PATH.

## Log

- 2026-12-16 agent: started; branch `task/M43-001-dialog-polish`.
- 2026-12-16 agent: added the shared required-mark and `sentence()` copy helper.
  Calendar Title and Date carry danger `*` marks, Title uses `Event name`, Save waits
  for a non-empty title, field/date/menu edits clear the old error, and the error line
  moved out of the scrolling fields above the footer with `Role::Alert`. Math form
  placeholder became `Type LaTeX or use the boxes above`, empty Ctrl+Enter reports
  `Type a formula.`, and its status line is fixed above the footer. Setup marks Vault
  name and Location required, disables Create until both exist, and normalizes its
  refusals. Palette prompt rows are disabled while a required value is missing (Move
  still allows empty for the vault root) and their footer errors pass through
  `sentence()`. Recorded the standard in `docs/DESIGN.md` and `AGENTS.md`.
- 2026-12-16 verification: `nix develop -c cargo test -p app-ui --lib` 438 passed,
  1 ignored; `nix develop -c ./scripts/check.sh` passed. Xephyr evidence captured for
  the calendar event form and math form at 160% zoom. `graphify . --update` could not
  run because no LLM API key is available for the doc corpus; code/docs win.

## Result

Done. All dialog forms now share one standard: labelled required fields carry a
danger-coloured `*` (and `(required)` accessible naming), placeholders describe values
instead of saying `Required`, required primaries stay disabled until filled, and errors
are single sentences in one fixed line above the footer, visible at high zoom without
scrolling. The rules live in `docs/DESIGN.md` and `AGENTS.md`. Tests and
`./scripts/check.sh` are green; follow-ups: none.
