---
id: M16-006
title: RAM diet
phase: M16
status: done
depends_on: [M16-005]
branch: task/M16-006-ram-diet
---

## Goal

Lower the app's resident memory (private heap and the shared pages it maps) with
measured changes only, and document each one in `RAM.md`.

## Scope

In: `Cargo.toml` release profile, a pinned patch of the `gpui-pre-wgpu` instance
creation, app-level caches found by measurement, `RAM.md`, this file.

Out: replacing the editor or preview renderer, changing the stack, features.

## Acceptance criteria

- [x] Idle `RssAnon` and `RssFile` measured before and after, same host, same vaults.
- [x] Every kept change has a measured number in `RAM.md`; rejected ideas are listed.
- [x] `nix develop -c ./scripts/check.sh` green.

## Log

- 2026-12-13 agent: baseline (release, Wayland, 5 notes): RssAnon 27.3 MB, RssFile
  97.7 MB, PSS 96.9 MB, 33 threads.

- 2026-12-13 agent: heaptrack found a 4.1 MB log queue; wgpu always loads the GL stack;
  no release profile. Fixed all three (see `RAM.md` RAM-001 to RAM-004).
- 2026-12-13 agent: renamed from M16-004 (another session landed that ID on `main`).
- 2026-12-13 agent: final, same host (release, two runs each): small vault
  `RssAnon` 27.5 -> 16.5 MB, `RssFile` 101.8 -> 77.6 MB; 5,000-note vault `RssAnon`
  34.9 -> 24.3 MB. Binary 77.1 -> 56.9 MB.
- 2026-12-13 agent: `./scripts/check.sh` green (677 tests). `/graphify . --update` not run
  (doc-only changes besides code the git hook rebuilds).

## Result

Idle private memory is 40% lower and total resident 27% lower on the measured host. Three
fixes: a Vulkan-only wgpu instance through a vendored one-function patch (D-0050,
`proposed`), a 1,024-line log queue, and a fat-LTO release profile. Rejected with numbers:
`mimalloc`, `jemalloc`, `opt-level = "s"`, `panic = "abort"`. UI-session memory (tabs
opened and closed over time) and non-AMD drivers are unmeasured; both are listed in
`RAM.md`.
