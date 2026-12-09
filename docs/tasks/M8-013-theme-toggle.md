---
id: M8-013
title: Theme toggle
phase: M8
status: done
depends_on: [M8-012]
branch: task/M8-013-theme-toggle
---

## Goal

Let the user switch between the dark and light theme while the app runs, from the
View menu, and remember the choice in `settings.json`.

## Context

- `app-runtime` already reads `theme` (`dark` default, `light`) and `theme::init`
  applies the matching palette at startup; until now the only way to change it was
  editing `settings.json` and restarting.
- The View menu already holds the persisted appearance toggles (Sidebar, Status bar,
  Sidebar on the right), so the theme switch belongs with them.

## Scope

In: `app-ui/src/theme.rs`, `app-ui/src/shell/top_bar.rs`,
`app-ui/src/shell/tests.rs`, `app-runtime/src/config.rs`, `app-runtime/src/lib.rs`,
`docs/DESIGN.md`, `docs/PLAN.md`, this task file.

Out: a full settings screen, following the OS appearance, additional themes,
re-theming the syntax highlighter beyond the existing mode palettes.

## Acceptance criteria

- [x] View has a checkable "Dark theme" row; clicking it switches the palette to light
      or dark immediately and updates the check.
- [x] The choice is written to `theme` in `settings.json` without disturbing other
      fields, and a malformed file is still refused rather than replaced.
- [x] A zoomed window keeps its font size after the switch.
- [x] `nix develop -c cargo test -p app-ui -p app-runtime` and
      `nix develop -c ./scripts/check.sh` pass.
- [x] X11 evidence of both themes recorded.

## Verification

```
nix develop -c cargo test -p app-ui -p app-runtime
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-013-theme-toggle`.
- 2026-12-09 agent: `app-runtime` gained `AppPaths::save_theme`; `save_vault` and
  `save_theme` share one read-modify-write helper and the refused-write error is now
  `SaveSettingsError`. `theme::init` split into font loading plus `theme::apply`, which
  the View menu's new checkable "Dark theme" row calls; the toggle re-applies the
  zoomed font sizes because a mode change reloads the registered theme, then writes
  `theme` back to `settings.json` (a failed write only logs, like the layout).
- 2026-12-09 agent: X11 evidence under Xvfb (`:99`, lavapipe): `dark.png` (startup
  default), `menu-dark.png` (checked row), `light.png` (after the click, palette and
  syntax colours swapped), `light-restart.png` (relaunched; `settings.json` held
  `{"theme": "light"}` and the app opened light). Files:
  `/tmp/opencode/theme-run/`.
- 2026-12-09 agent: `scripts/check.sh` green (fmt, clippy, nextest, doctests, machete,
  deny, audit, board, dependency policy); the final test-only zoom assertion was rerun
  on its own and passed.

## Result

Done. The View menu gains a checkable **Dark theme** row beside the other appearance
toggles; clicking it switches the palette and syntax colours immediately and writes
`theme` back to `settings.json`, so the next launch opens in that mode. `theme::init`
now only loads the bundled fonts before delegating to `theme::apply`, which the toggle
calls; because a kit mode change reloads the registered theme, the toggle re-applies
the zoomed font sizes. Persistence reuses the vault path's read-modify-write helper
(now `save_setting` behind `save_vault`/`save_theme`, with `SaveSettingsError`), so
other fields and unknown keys survive and a malformed file is still refused instead of
replaced. A failed theme write only logs, matching the layout preference. Accepted
limit: the app does not follow the OS appearance and has no theme row in the command
palette, so the switch is pointer-only for now.
