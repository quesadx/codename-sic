---
id: M29-006
title: Palette key hints, window size, full screen and settings warnings
phase: M29
status: doing
depends_on: []
branch: "task/M29-006-shell-remaining"
---

## Goal

The rest of the audit's shell items: shortcuts are discoverable, the window comes back
where it was, and mistakes in settings and keymap files are reported.

## Context

Split from M29-005. D-0013 (settings), D-0046 (project registry).

## Scope

In:

- Palette rows show their key binding (gpui-kit `CommandItem` hint, else secondary text).
- Window size and position persist in the state directory and restore when they fit a
  display; F11 and View › Full screen.
- Settings and keymap mistakes (wrong value types, unknown keys or actions, a failed theme
  save) reach `Config::warnings` and the existing toast; the setup window shows a
  malformed `settings.json` instead of looping silently.
- Reveal a project folder in the file manager from its row and hub.
- CLI: `--vault` defaults to the configured vault; `--help` has no side effects; the
  dormant `secret` commands are hidden from help.

Out: a settings GUI, recent vaults.

## Acceptance criteria

- [ ] A palette command that has a key shows it.
- [ ] A resized window reopens at its size.
- [ ] `"theme": "Light"` shows a warning toast.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

## Result
