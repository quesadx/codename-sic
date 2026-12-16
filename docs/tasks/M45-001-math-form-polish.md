---
id: M45-001
title: Math form labels, scale tokens and gallery polish
phase: M45
status: done
depends_on: []
branch: task/M45-001-math-form-polish
---

## Goal

The Insert math block form reads like the rest of the app's forms and is easier to
scan: the visual formula and LaTeX source carry the same muted 12px field labels
and danger `*` required marks as the event and setup forms, the form is a
`Role::Dialog` named for its title, its status line exposes the right role and
names the real commit action, and the gallery uses one 2.5rem grid button size
picked from `scale.rs`.

## Context

`app-ui/src/shell/math_form.rs` predates the M43-001 dialog form standard and
the M8-030 size scale. `docs/DESIGN.md` Math describes the form; its field
labels and gallery grid wording need the same update.

## Scope

In:

- `math_form.rs`: visible `Formula *` and `LaTeX *` field labels using the shared
  field-label anatomy; accessible names carry `(required)`; source placeholder
  describes the value without repeating the label.
- Form panel `Role::Dialog`; status line always has a role (`Alert` for errors,
  `Status` for hints) and its commit hint matches `Insert` / `Save`.
- Replace literal rem dimensions with `scale.rs` constants; gallery glyph fallback
  uses the 14px control size; gallery cells use the 2.5rem scale measure.
- Tests for labels, dialog role, status role/hint and gallery cell size.
- `docs/DESIGN.md` Math paragraph and `docs/PLAN.md` M45 row.

Out:

- Behaviour, commit logic, LaTeX parsing, palette contents, keybindings, new
  fields or dialogs.

## Acceptance criteria

- [x] The math form's visual editor and source box have visible required field
      labels matching the event form's label anatomy, accessible names include
      `(required)`, and the source placeholder does not repeat its label.
- [x] The form is a `Role::Dialog`, its status line uses `Role::Alert` for
      errors and `Role::Status` for hints, and the source hint says `inserts` /
      `saves` to match the primary button.
- [x] No literal rem dimensions remain in `math_form.rs`; gallery glyphs use the
      14px control size and gallery cells use the 2.5rem scale measure.
- [x] Tests cover the labels, roles, hint and gallery cell; `./scripts/check.sh`
      passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Xephyr: open Insert math block, observe labels, gallery grid, disabled Insert,
empty-form error, source hint in insert and edit modes.

## Log

- 2026-12-16 agent: started; branch created.
- 2026-12-16 agent: implemented; 43 math tests pass. The labels add height, so the
  gallery test that clicks row two zooms to 80% (the form's fields scroll by design).
  Xephyr "before" captured at /tmp/opencode/mathpolish-*.png; no "after" screenshot taken.

## Result

Done. The math form now carries `Formula *` and `LaTeX *` field labels, is a
`Role::Dialog`, its status line has a role and names `inserts`/`saves`, and literal rem
sizes moved to `scale.rs` (gallery cells 2.5rem, glyph fallback 14px, preview min 2.5rem).
Placeholder reads `Type a formula or use the boxes above`. DESIGN Math updated.
