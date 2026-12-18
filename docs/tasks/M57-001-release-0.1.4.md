---
id: M57-001
title: Release 0.1.4-preview, themes
phase: M57
status: done
depends_on: [M56-001]
branch: task/M57-001-release-0.1.4
---

## Goal

Publish 0.1.4-preview: the 375 themes (M55-001) and the instant picker (M56-001), marked
Latest, with the README saying how many themes there are.

## Scope

In: version bump (workspace crates, `flake.nix`, `Cargo.lock` version lines only),
`docs/RELEASE.md`, the README theme count, re-measuring idle start and memory.
Out: any app change, new screenshots (no screenshot's content changed), new decisions.

## Acceptance

- [x] Idle numbers re-measured with `scripts/perf.sh` (61 ms, 9.9 MB, 6 wake-ups a second; PERFORMANCE.md Run 22); no headline moved, README table unchanged.
- [x] README states 375 themes.
- [x] `./scripts/check.sh` green.
- [x] Merged, pushed, tagged `v0.1.4-preview`; the release workflow attaches the Flatpak and the release is Latest.

## Log

- 2026-12-18 agent: branch `task/M57-001-release-0.1.4`. Version bumped in 8 manifests,
  `flake.nix` and the 8 workspace package lines of `Cargo.lock`; no pin changed.
  Uncommitted example-vault edits (`examples/vault/.ksic/*`, notes) are not part of the release.
- 2026-12-18 agent: `./scripts/check.sh` all checks passed. Tag `v0.1.4-preview`; the
  workflow creates the release with `--latest`.

## Result

0.1.4-preview: 375 themes (373 bundled + ksic dark/light), the instant picker, README and
release note updated. Idle start and memory unchanged within noise.
