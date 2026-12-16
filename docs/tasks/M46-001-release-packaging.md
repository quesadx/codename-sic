---
id: M46-001
title: Release packaging for non-NixOS hosts
phase: M46
status: done
depends_on: [M30-005]
branch: task/M46-001-release-packaging
---

## Goal

Friends on Arch and Fedora (with Nix) run the preview without GPU trouble, and anyone
without Nix gets a Flatpak, both attached to a GitHub release.

## Scope

In: `packages.<system>.gl` (ksic on nixGL's Mesa), a Flatpak manifest, a tag-triggered
release workflow, README install steps.

Out: AppImage (GPUI dlopens Vulkan/EGL; an AppImage cannot bundle the host GPU stack,
so it is less reliable than the Flatpak runtime), Flathub submission (needs offline
cargo sources, metainfo and screenshots; a later task), aarch64 Flatpak.

## Acceptance criteria

- [x] `nix build .#gl` builds (wrapper execs nixGLIntel then ksic); not launched on a non-NixOS host.
- [ ] The release workflow builds `ksic-x86_64.flatpak` and attaches it to the release.
- [x] README documents `#gl` and the Flatpak install.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-16 agent: branch created. Flatpak builds with network access and rustup
  (toolchain 1.100.0 is newer than the runtime's Rust extension); fine for a bundle,
  not for Flathub.

## Result

`nix run github:quesadx/ksic#gl` for Nix hosts, Flatpak bundle built by `release.yml` on a `v*` tag. The Flatpak CI build is unverified until the first tag run.
