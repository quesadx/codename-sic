---
id: M2-001
title: App shell and theme
phase: M2
status: doing
depends_on: [M0-002, M1-001]
branch: task/M2-001-shell-theme
---

## Goal

Replace the GPUI smoke view with the real walking-skeleton shell: start through
`app-runtime` (paths and logging), apply a quiet dark theme with one accent, and open a
sidebar + content + status-bar window with empty states. No vault or note features yet.

## Context

- Stack §3 (gpui-kit, gpui-component theme), §12 (UI tests), D-0003.
- `docs/spikes/gpui-smoke.md` for the proven GPUI API, launch and screenshot path.
- `gpui_kit::init` initializes gpui-component, including its theme registry.

## Scope

In:

- `app-ui` depends on `app-runtime`; `run()` initializes paths/logging first and reports a
  startup failure once with exit code 1, no panic.
- A small `theme` module: dark mode by default, one blue accent applied through
  `Theme::update`. No theme file and no settings yet.
- `Shell` view: fixed sidebar (brand + "No vault open"), flexible content pane ("Open a
  vault to begin"), and gpui-component `StatusBar` with the app version. Window 1200x800,
  titled `sic`, native title bar.
- Headless `#[gpui_kit::test]` coverage for the theme mode/accent and the rendered
  regions/empty state.

Out:

- Vault open, note list, palette, editor, settings/keymap.
- Custom title bar, dock/resizable panes, icons and assets.
- Light theme or theme switching.

## Acceptance criteria

- [ ] `nix develop -c cargo run -p app-ui` opens the shell on Wayland; sidebar, content
      and status bar are visible with the empty states.
- [ ] Startup writes its line under `SIC_STATE_DIR`; a failed runtime init exits 1 with
      one `sic: ...` message.
- [ ] Headless test asserts dark mode, the accent colour and the shell regions.
- [ ] No `gpui` dependency outside `app-ui`; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
SIC_STATE_DIR=$(mktemp -d) timeout 10 nix develop -c cargo run -p app-ui
nix develop -c ./scripts/check.sh
```

Wayland runs are verified by process liveness and logs. For a captured frame, run under
X11 (`env -u WAYLAND_DISPLAY`), find the window with `xdotool search --name '^sic$'`, and
capture with `nix shell nixpkgs#imagemagick -c import -window <frame-id> /tmp/sic.png`.

## Log

- 2026-11-25 agent: task created at the M1/M2 boundary.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
