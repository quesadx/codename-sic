---
id: M37-005
title: Editor font size controls
phase: M37
status: done
depends_on: []
branch: task/M37-005-editor-font-size
---

## Goal

Change the editor's text size separately from the whole-window zoom, from View or
the keyboard, and remember it in the vault's settings.

## Scope

In: View > Increase/Decrease/Reset editor font size; `ctrl-shift-=`,
`ctrl-shift--` and `ctrl-shift-0`; `editor_font_size` in `settings.json`
(8–32 px, default 14); editor, reading view and typeset math follow it.

Out: whole-window zoom bindings and storage.

## Acceptance criteria

- [x] View has Increase/Decrease/Reset editor font size rows with bounds and reset
      enabled state.
- [x] The shifted zoom keys change/reset editor text size without moving the window
      zoom.
- [x] `editor_font_size` loads from `.ksic/settings.json` with validation and warning,
      saves through the settings file in effect, and applies when switching vaults.
- [x] `nix develop -c cargo test -p app-runtime -p app-ui --lib` and clippy pass.

## Log

- 2026-12-15 agent: implemented in worktree `task/M37-005-editor-font-size`; unit
  tests and clippy pass.

## Result

Editor text size is its own setting and View group; the window zoom is unchanged.
`editor_font_size` is stored in `settings.json` (vault `.ksic/` when present, else the
config directory fallback).
