---
id: M8-020
title: Match the top-bar vault name to the UI text size
phase: M8
status: done
depends_on: []
branch: task/M8-020-top-bar-font
---

## Goal

The top bar mixes text sizes: File/View/Settings and Go to note use the UI size
(`text_sm`, 0.875 rem), but the vault name at the far right is `text_xs` (0.75 rem).
Make the vault name the same size as the rest of the top bar and the sidebar/tab text.

## Context

- `Shell::top_bar` (`app-ui/src/shell/top_bar.rs`) renders the vault name in a
  `#vault-name` div with `.text_xs().text_color(muted)`.
- The menu and jump buttons go through `gpui-kit`'s `Button::small()`, whose
  `button_text_size` is `text_sm`; the sidebar tree rows and tab labels also use
  `text_sm`.
- The muted colour stays: the name is secondary, only the size is inconsistent.

## Scope

In: `app-ui/src/shell/top_bar.rs`, this task file.

Out: colours, font family, menu row sizes, the status bar, layout of the bar.

## Acceptance criteria

- [x] The vault name renders at `text_sm`, the same size as the top-bar menus, Go to
      note, sidebar rows and tab labels.
- [x] X11 evidence: the top bar at zoom 1.0 shows the vault name at the UI text size.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-020-top-bar-font` off `main` (`2aa4c50`).
- 2026-12-09 agent: only the vault name differed: the menus and Go to note already use
  `Button::small()` → `text_sm`, while `#vault-name` used `text_xs`. It now uses
  `text_sm`; the muted colour is unchanged.
- 2026-12-09 agent: `cargo test -p app-ui --lib`: 194 passed.
- 2026-12-09 agent: X11 evidence at zoom 1.0 (`DISPLAY=:0`,
  `env -u WAYLAND_DISPLAY`), vault `sic-m8-019-vault`:
  `/tmp/opencode/sic-m8-020-run/top-bar-font.png`; the before/after crops
  `/tmp/opencode/m8-020-before-x3.png` and `/tmp/opencode/m8-020-after-x3.png` show the
  name stepping from 12 px to the 14 px menu size.
- 2026-12-09 agent: `./scripts/check.sh` green (fmt, clippy, nextest, doctests,
  machete, deny, audit, board, dependency policy).

## Result

Done. The vault name in the top bar now renders at `text_sm`, matching the File/View/
Settings menus, Go to note, sidebar rows and tab labels instead of the smaller
`text_xs`. The muted colour stays, so the name remains secondary; nothing else in the
bar changed.
