---
id: M0-001
title: Dev shell and repo hygiene
phase: M0
status: done
depends_on: []
branch: main
---

## Goal

A reproducible Nix dev shell on this NixOS machine provides Rust 1.99.1, the cargo
tools, and every native library GPUI needs. The repository has ignore rules and a short
README so a new agent can start from a clean clone.

## Context

- [Stack §2](../PLAN.md#spec-map) (toolchain), [§3](../PLAN.md#spec-map) (GPUI platform
  requirements), [§12](../PLAN.md#spec-map) (build and test), [§14](../PLAN.md#spec-map)
  risks 11, 17, 24, 25.
- Environment: NixOS 26.11, Wayland + Mesa Vulkan, no Rust installed, no remote.

## Scope

In:

- `flake.nix`, `flake.lock`, `rust-toolchain.toml`.
- Linux native libraries for GPUI: Wayland/X11, xkbcommon, Vulkan loader, OpenGL,
  fontconfig/freetype/expat.
- Build tools: gcc, cmake, pkg-config, make.
- Cargo tools: nextest, deny, audit, machete; plus git, ripgrep, jq.
- Repair/screenshot tooling (`grim`, `wayland-utils`) for UI smoke tests.
- `.gitignore`, `README.md`.
- A short ADR recording the toolchain source.

Out:

- CI (M0-004), workspace crates (M0-003), GPUI code (M0-002).
- Windows/macOS shell support beyond evaluation.

## Acceptance criteria

- [x] `nix develop -c rustc --version` reports 1.99.1 and `cargo --version` reports
      1.99.0 (the nixpkgs pairing; see Result).
- [x] `nix develop -c cargo nextest --version`, `cargo deny --version`, and
      `cargo machete --version` work.
- [x] The dev shell carries the Linux GPUI libraries; evaluation succeeds on all
      declared systems.
- [x] `flake.lock` is committed; `rust-toolchain.toml` pins the same version.
- [x] `.gitignore` excludes `target/`, Nix results, local databases and OS noise.
- [x] README explains the dev shell and the docs.

## Verification

```
nix flake check
nix develop -c rustc --version
nix develop -c cargo --version
nix develop -c cargo nextest --version
nix develop -c cargo deny --version
nix develop -c cargo machete --version
```

Record the exact versions and the first-entry build time in the log.

## Log

- 2026-11-25 agent: started during the bootstrap session.
- 2026-11-25 agent: `nixos-26.11` has no branch yet (only `nixos-26.11-small`), so the
  flake pins `nixos-unstable` at rev `2786a2a72088ecf32aea5b3ec52099e6a7cff78f`
  (2026-11-21). nixpkgs 26.11 also dropped x86_64-darwin; declared systems are
  x86_64-linux, aarch64-linux and aarch64-darwin.
- 2026-11-25 agent: first shell entry took ~67 s (downloads + shell env); later entries
  are seconds. Versions: rustc 1.99.1, cargo 1.99.0, cargo-nextest 0.9.149,
  cargo-deny 0.21.0, cargo-machete 0.10.0, cmake 4.4.4, pkg-config 0.29.2.
- 2026-11-25 agent: `nix flake check --all-systems` passes for all three declared
  systems. Removed deprecated `stdenv.isLinux`/`xorg.*` names while testing.
- 2026-11-25 agent (follow-up from M0-002): GPUI `dlopen`s Vulkan/EGL, so the shellHook
  now exports `LD_LIBRARY_PATH` from the dev-shell libraries and, on NixOS, adds the
  Mesa DRI path plus `VK_ICD_FILENAMES`. Without this the app failed with "Failed to
  create surface for any enabled backend". Added `xdotool` for UI input tests;
  ImageMagick for screenshots is invoked ad hoc via `nix shell`, not baked into the
  shell closure.

## Result

Dev shell and repo hygiene are in place. The flake provides Rust 1.99.1 (cargo 1.99.0,
the nixpkgs pairing), nextest/deny/audit/machete, gcc/cmake/pkg-config, and the Linux
Wayland/X11/Vulkan/font libraries GPUI needs, including the runtime loader paths.
`flake.lock` is committed, `README.md` and `.gitignore` exist, and D-0001 records the
toolchain choice. No follow-ups.
