---
id: M8-013
title: Theme toggle
phase: M8
status: doing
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

- [ ] View has a checkable "Dark theme" row; clicking it switches the palette to light
      or dark immediately and updates the check.
- [ ] The choice is written to `theme` in `settings.json` without disturbing other
      fields, and a malformed file is still refused rather than replaced.
- [ ] A zoomed window keeps its font size after the switch.
- [ ] `nix develop -c cargo test -p app-ui -p app-runtime` and
      `nix develop -c ./scripts/check.sh` pass.
- [ ] X11 evidence of both themes recorded.

## Verification

```
nix develop -c cargo test -p app-ui -p app-runtime
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-013-theme-toggle`.
