---
id: M29-005
title: Settings, window and app basics
phase: M29
status: doing
depends_on: []
branch: "task/M29-005-shell-settings"
---

## Goal

The app behaves like a finished desktop app: settings can always be opened, mistakes in
them are reported, the window says what is open and comes back where it was, shortcuts
are discoverable, and destructive project actions ask first.

## Context

D-0013 (settings), D-0046 (project registry), D-0048 (`.ksic/` storage), the UI
conventions in AGENTS.md (dialogs). Release audit 2026-12-14.

## Scope

In:

- Settings › Open settings.json / keymap.json create a commented starter file in the
  vault's `.ksic/` when none exists, then open it.
- An About row (version) in the Settings menu and the palette.
- Palette rows show their key binding.
- Window title: note name, a dirty marker, the vault name.
- Window size and position persist; F11 / View › Full screen.
- Remove project asks first through the standard dialog.
- Settings and keymap mistakes (wrong value types, unknown keys or actions, a failed
  theme save) reach the existing warning toast; the setup window shows a malformed
  settings file instead of looping.
- `ksic --help` / `--version` print and exit instead of opening a vault named `--help`.
- `note::FindInNote` is a configurable action.
- Reveal a project folder in the file manager from its row and hub.
- CLI: `--vault` defaults to the configured vault; `--help` works without creating
  directories.

Out: a settings GUI, recent vaults, per-vault keymap reload on vault switch.

## Acceptance criteria

- [ ] On a fresh config, Open keymap.json creates and opens a file.
- [ ] The window title names the note and the vault and marks unsaved changes.
- [ ] Remove project opens a dialog; Cancel keeps the registry entry.
- [ ] `ksic --version` prints the version and exits 0.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

## Result
