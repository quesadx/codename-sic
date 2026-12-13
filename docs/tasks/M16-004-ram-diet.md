---
id: M16-004
title: RAM diet
phase: M16
status: doing
depends_on: [M16-003]
branch: task/M16-004-ram-diet
---

## Goal

Lower the app's resident memory (private heap and the shared pages it maps) with
measured changes only, and document each one in `RAM.md`.

## Scope

In: `Cargo.toml` release profile, a pinned patch of the `gpui-pre-wgpu` instance
creation, app-level caches found by measurement, `RAM.md`, this file.

Out: replacing the editor or preview renderer, changing the stack, features.

## Acceptance criteria

- [ ] Idle `RssAnon` and PSS measured before and after, same host, same vault.
- [ ] Every kept change has a measured number in `RAM.md`; rejected ideas are listed.
- [ ] `nix develop -c ./scripts/check.sh` green.

## Log

- 2026-12-13 agent: baseline (release, Wayland, 5 notes): RssAnon 27.3 MB, RssFile
  97.7 MB, PSS 96.9 MB, 33 threads.

## Result

(pending)
