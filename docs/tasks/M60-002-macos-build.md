---
id: M60-002
title: macOS build
phase: M60
status: todo
depends_on: []
branch: ""
---

## Goal

ksic builds, passes its tests and runs on macOS (Apple silicon first), with a release
artifact.

## Context

Same CI note as M60-001. GPUI uses Metal on macOS; the vendored Vulkan-only `gpui-pre-wgpu`
and `wgpu-hal` patches must stay Linux-gated (re-check `PATCH.md`). Keyring store, menus and
the vault picker differ from Linux.

## Scope

In: fix what fails on `aarch64-apple-darwin`, gate Linux-only patches and linker flags,
add `macos-latest` to CI, an `.app` bundle or archive as the release artifact, a perf run on
a Mac. Out: notarisation and signing (separate task and cost), Intel builds, auto update.

## Acceptance criteria

- [ ] CI green on `macos-latest`.
- [ ] A real Mac opens a vault, edits, saves and shows the Garden.
- [ ] README states macOS support and the unsigned-app limit honestly.
- [ ] `./scripts/check.sh` passes on Linux.

## Verification

CI run link in the log, plus a recorded manual run.

## Log

## Result
