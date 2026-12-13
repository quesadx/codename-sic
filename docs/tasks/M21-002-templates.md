---
id: M21-002
title: Notes from templates
phase: M21
status: done
depends_on: []
branch: task/M21-002-templates
---

## Goal

`New note from template` lists the notes in `Templates/`, then the normal new-note prompt
creates the note with `{{title}}` and `{{date}}` filled in.

## Scope

In: the palette command, a Templates mode, `{{title}}` (the new note's name) and
`{{date}}` (today, `YYYY-MM-DD`). Templates are ordinary `.md` files in the vault's
top-level `Templates/` folder. Out: scripting, other variables, a settings key for the
folder (YAGNI until someone keeps templates elsewhere), applying one to the daily note.

## Acceptance criteria

- [x] The command lists `Templates/*.md`; with none it says where to put them.
- [x] Choosing one opens the new-note prompt; Enter writes the note with the variables
      replaced and opens it. An existing note is opened, never overwritten.
- [x] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: `PaletteMode::Templates` lists top-level `Templates/*.md`; choosing one
  opens the ordinary new-note prompt with `Palette.template` set (it dies with the palette,
  so nothing stale), and `create_note` fills `{{title}}`/`{{date}}`. Tests:
  `a_note_from_a_template_fills_title_and_date_and_never_overwrites`,
  `new_from_template_without_templates_says_where_to_put_them`. `./scripts/check.sh` green.

## Result

`New note from template` works from the palette. Shortcut (commented in `tree.rs`): two
fixed variables, no escaping.
