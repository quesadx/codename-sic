---
id: M60-001
title: Windows build
phase: M60
status: todo
depends_on: []
branch: ""
---

## Goal

ksic builds, passes its tests and runs on Windows, with a release artifact.

## Context

CI is Ubuntu only by choice (`ci.yml`: "add macos-latest and windows-latest back when a
release targets them"). Vendored `gpui-pre-wgpu` is patched to Vulkan-only (D-0050); the
fixed-address link (D-0070) is Linux-specific. All file access goes through `app_core::fs`.

## Scope

In: find what fails on `x86_64-pc-windows-msvc` (patches, `build.rs`, paths, keyring store),
decide the GPU backend there with a note or ADR, add `windows-latest` to CI, a release
artifact (zip or installer) with the version in About, and a perf run on Windows.
Out: code signing, auto update, ARM.

## Acceptance criteria

- [ ] CI green on `windows-latest`.
- [ ] The app opens a vault, edits, saves and shows the Garden on a Windows machine.
- [ ] README states Windows support and its limits honestly.
- [ ] `./scripts/check.sh` passes on Linux.

## Verification

CI run link in the log, plus a recorded manual run.

## Log

## Result
