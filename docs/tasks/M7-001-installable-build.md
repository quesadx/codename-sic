---
id: M7-001
title: Installable editor build
phase: M7
status: done
depends_on: []
branch: task/M7-001-installable-build
---

## Goal

Make the editor installable and launchable on this NixOS host: `nix build` produces a
`sic` binary with its runtime libraries, a desktop entry and an icon. No export,
updater or cross-platform installer work.

## Context

- Stack §12 chooses Nix for the dev shell and `cargo-packager` for installers; the
  installer path is deferred. This task uses the flake only.
- `flake.nix` currently exposes `devShells` and nothing else. The dev shell sets
  `LD_LIBRARY_PATH` for GPUI's dlopened Wayland/Vulkan/EGL libraries and reads
  `/run/opengl-driver` on NixOS; a packaged binary needs the same runtime path.
- The app takes a vault directory as its first argument and otherwise uses
  `settings.json`; it is not a file-open handler yet.

## Scope

In:

- `flake.nix`: add `packages.<system>.default` (Linux systems only) that builds
  `app-ui` in release mode through `rustPlatform.buildRustPackage`/`cargoLock`, installs
  the binary as `bin/sic`, and wraps it with the same runtime library path as the dev
  shell. `nix run .#` must work.
- `resources/sic.desktop` (`Type=Application`, `Exec=sic`, `Icon=sic`,
  `Categories=Utility;TextEditor;`, `Terminal=false`) and a small `resources/sic.svg`.
  Install both in the package output.
- `README.md`: a short "Run and install" section with `nix run .# -- <vault>`,
  `nix profile install .#`, and the absolute-path fallback.
- Keep the dev shell unchanged; no application behaviour changes.

Out:

- AppImage, cargo-packager, macOS/Windows installers, code signing, auto-update.
- File associations, desktop MIME handling, a tray icon or a second binary.
- Icon design work beyond a readable placeholder.

## Acceptance criteria

- [x] `nix build .#` produces `result/bin/sic` and the same binary stays alive when
      launched with a fixture vault on this Wayland host.
- [x] `nix run .# -- <fixture-vault>` opens the app without a dev shell.
- [x] `result/bin/sic` finds the Wayland/Vulkan/X11/font libraries from the package, not
      from the caller's environment; `/run/opengl-driver` is added on NixOS when present.
- [x] `desktop-file-validate` accepts `result/share/applications/sic.desktop`; the icon
      is installed at the path named there.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix build .#
nix run .# -- /tmp/opencode/sic-m7-001-vault
nix shell nixpkgs#desktop-file-utils -c \
  desktop-file-validate result/share/applications/sic.desktop
./scripts/check.sh
```

Record the build output path, the launch command, the process liveness/screenshot
evidence and the desktop validation result.

## Log

- 2026-12-07 agent: cut as the first M7 editor-v1 task after M6 closed.
- 2026-12-07 agent: added `packages.<system>.default` (Linux only) from
  `rustPlatform.buildRustPackage`, runtime libs extracted into a shared `runtimeLibs`
  so the dev shell and wrapper cannot drift, desktop entry and placeholder SVG, and the
  README "Run and install" section. `doCheck = false`: `scripts/check.sh` is the test
  gate and a Nix check would rebuild every test target in release.

## Result

Done. `nix build .#` produces `/nix/store/w2jq25r9y96mqrmippmmljfh616rsd4b-sic-0.0.0`
(`result/bin/sic`, release profile, 12m29s compile after vendoring). The wrapper prepends
the package runtime libraries to `LD_LIBRARY_PATH` and, on NixOS, prepends
`/run/opengl-driver/lib`, sets `LIBGL_DRIVERS_PATH` and fills `VK_ICD_FILENAMES` only
when unset.

Verification on this GNOME/Wayland host:

- `env -u LD_LIBRARY_PATH -u LD_PRELOAD ./result/bin/sic /tmp/opencode/sic-m7-001-vault`
  stayed alive; the log selected the AMD RADV Renoir Vulkan adapter, so the packaged
  loader and NixOS ICDs resolve without the dev shell.
- `env -u LD_LIBRARY_PATH -u LD_PRELOAD nix run .# -- /tmp/opencode/sic-m7-001-vault`
  stayed alive for 8s (`.sic-wrapped`, pid 128094) and stopped cleanly. `ldd` resolves
  `libxkbcommon` and its X11 variant from the package store paths.
- `desktop-file-validate result/share/applications/sic.desktop` passes; `Icon=sic`
  resolves to the installed `share/icons/hicolor/scalable/apps/sic.svg`.
- `nix develop -c ./scripts/check.sh` passes (the usual 10 allowed `cargo audit`
  unmaintained warnings).

Follow-ups: CI does not build the package yet; add a Linux packaging job when M7
closes. AppImage/cargo-packager stays deferred per scope and the post-v1 backlog.
