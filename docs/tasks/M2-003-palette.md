---
id: M2-003
title: Quick switcher and command palette
phase: M2
status: doing
depends_on: [M2-002]
branch: "task/M2-003-palette"
---

## Goal

Keyboard-first navigation: one overlay that fuzzy-finds notes and runs a small command
set. This is the app's main jump path until the editor exists.

## Context

- Stack §3 (`gpui-component` command palette), §5 (`nucleo-matcher`).
- `gpui-component`'s `command::Command` filters by case-insensitive substring; notes need
  fuzzy ranking, so `nucleo-matcher` scores the note mode.
- Default keybindings are hard-coded here; user overrides arrive with M2-008.

## Scope

In:

- One overlay with two modes: notes (default `ctrl-p`) and commands (default
  `ctrl-shift-p`), opened and closed from any focus.
- Note mode: fuzzy match on the vault-relative path via `nucleo-matcher`, ranked results,
  up/down/Enter/Escape, selecting a note updates the sidebar selection.
- Command mode: a fixed list of real commands only — reload notes, switch to note mode,
  quit. Enter runs the command; no placeholder commands.
- Reuse `gpui_component::command` for the overlay list/input if it fits; otherwise document
  why not and keep the replacement small.
- A decision record for `nucleo-matcher` (new dependency) and the default keymap.
- Headless tests: `hme` ranks `Home.md` above unrelated paths, Enter selects it, Escape
  closes, and the command set executes reload/quit actions through callbacks.

Out:

- User-editable keymaps or settings (M2-008), arbitrary command registration, previews.
- Index/FTS search and scope prefixes.

## Acceptance criteria

- [ ] `ctrl-p` opens the note switcher, typing filters live and Enter selects the note.
- [ ] `ctrl-shift-p` opens the command palette; reload and quit work from the keyboard.
- [ ] `nucleo-matcher` is the only new external dependency and passes `cargo deny`.
- [ ] Headless tests cover matching order, confirm, cancel and command dispatch.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo run -p app-ui -- /tmp/sic-fixture
nix develop -c ./scripts/check.sh
```

Record the typed queries and the observed ranked rows in the log.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.
- 2026-11-25 agent: branch `task/M2-003-palette`; started.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
