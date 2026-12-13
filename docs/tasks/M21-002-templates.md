---
id: M21-002
title: Notes from templates
phase: M21
status: doing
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

- [ ] The command lists `Templates/*.md`; with none it says where to put them.
- [ ] Choosing one opens the new-note prompt; Enter writes the note with the variables
      replaced and opens it. An existing note is opened, never overwritten.
- [ ] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
