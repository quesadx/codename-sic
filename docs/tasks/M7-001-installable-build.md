---
id: M7-001
title: Installable editor build
phase: M7
status: doing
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

- [ ] `nix build .#` produces `result/bin/sic` and the same binary stays alive when
      launched with a fixture vault on this Wayland host.
- [ ] `nix run .# -- <fixture-vault>` opens the app without a dev shell.
- [ ] `result/bin/sic` finds the Wayland/Vulkan/X11/font libraries from the package, not
      from the caller's environment; `/run/opengl-driver` is added on NixOS when present.
- [ ] `desktop-file-validate` accepts `result/share/applications/sic.desktop`; the icon
      is installed at the path named there.
- [ ] `./scripts/check.sh` passes.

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

## Result

TBD.
