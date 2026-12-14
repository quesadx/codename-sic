---
id: M2-001
title: App shell and theme
phase: M2
status: done
depends_on: [M0-002, M1-001]
branch: task/M2-001-shell-theme
---

## Goal

Replace the GPUI smoke view with the real walking-skeleton shell: start through
`app-runtime` (paths and logging), apply a quiet dark theme with one accent, and open a
sidebar + content + status-bar window with empty states. No vault or note features yet.

## Context

- Stack §3 (gpui-kit, gpui-component theme), §12 (UI tests), D-0003.
- `docs/archive/spikes/gpui-smoke.md` for the proven GPUI API, launch and screenshot path.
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

- [x] `nix develop -c cargo run -p app-ui` opens the shell on Wayland; sidebar, content
      and status bar are visible with the empty states.
- [x] Startup writes its line under `SIC_STATE_DIR`; a failed runtime init exits 1 with
      one `sic: ...` message.
- [x] Headless test asserts dark mode, the accent colour and the shell regions.
- [x] No `gpui` dependency outside `app-ui`; `./scripts/check.sh` passes.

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

- 2026-11-25 agent: task created at the M1/M2 boundary; branch
  `task/M2-001-shell-theme` from main after cutting the M2 task files.
- 2026-11-25 agent: `app-ui` now initializes `app-runtime` before GPUI and keeps its
  logging guard in a GPUI global. `theme.rs` switches gpui-component to dark and sets
  `primary`, `accent` and `sidebar_primary` to `0x5b9dff`; `shell.rs` replaces the smoke
  view with a 240px sidebar, flexible content pane and component `StatusBar`. The window
  is 1200x800, titled `sic`, native decorations. Decision recorded in D-0010.
- 2026-11-25 agent: headless tests pass 2/2. `theme_is_dark_with_the_single_accent`
  checks the dark mode and the three accent fields; `shell_renders_its_regions_and_empty_state`
  renders an 800x600 window and checks the sidebar/content/status labels and a non-zero
  sidebar width.
- 2026-11-25 agent: Wayland launch with `SIC_STATE_DIR` in a temp dir stayed alive until
  killed by `timeout` (exit 124), selected the RADV Renoir Vulkan adapter, and wrote
  `sic starting version="0.0.0"` to `state/logs/sic.log.2026-11-25`. For a visual check
  under XWayland, the frame captured with ImageMagick shows the title `sic`, the `sic`
  brand and `No vault open` in the sidebar, `Open a vault to begin` centered, and the
  status bar with `No vault open` / `sic 0.0.0`.
- 2026-11-25 agent: failure path checked with `SIC_STATE_DIR=/proc/sic-nope`; the app
  printed `sic: failed to create state directory /proc/sic-nope: No such file or
  directory (os error 2)` once and exited 1 without opening a window.
- 2026-11-25 agent: `cargo machete`, `cargo deny`, `cargo audit` (9 unmaintained warnings,
  no vulnerabilities) and the dependency policy pass; `./scripts/check.sh` is green.

## Result

The walking-skeleton frame is in place. `app-ui` starts through `app-runtime`, owns the
only GPUI dependency, opens a dark shell with one accent, and exposes stable region ids
for UI tests. `gpui-component`'s theme is the single colour source (D-0010), so M2-002 can
add the vault list without introducing tokens or layout wrappers. Follow-ups: M2-002 adds
vault/note state to this shell; M2-008 will make the theme mode configurable.
