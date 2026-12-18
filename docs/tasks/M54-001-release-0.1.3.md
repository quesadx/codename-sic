---
id: M54-001
title: Release 0.1.3-preview, performance first
phase: M54
status: done
depends_on: [M53-001]
branch: task/M54-001-release-0.1.3
---

## Goal

Publish 0.1.3-preview with a README that leads with measured performance, fresh screenshots and
a script for each of the two things that used to be done by hand.

## Scope

In: version bump, `docs/RELEASE.md`, the README Performance section and screenshots,
`scripts/ui.sh` (drive the app on a private Xephyr), `scripts/screenshots.sh` (regenerate the
README shots), `scripts/perf.sh` (the README performance table), removing hand-testing leftovers
from `examples/vault`, re-measuring.
Out: any app change, new decisions, the web screenshot, Garden re-measurement.

## Acceptance

- [x] Idle numbers re-measured with one method, A/B against the Run 14 commit: 60 ms, 9.8 MB, 21
  threads, 6 wake-ups a second, unchanged (PERFORMANCE.md Run 20, RAM.md Run 15).
- [x] Large-note probes re-run (1 MB: 7.2 ms frame, 33 ms keystroke).
- [x] README Performance section updated, with how it got fast and how to reproduce.
- [x] Ten screenshots regenerated at 1920x1080 by `scripts/screenshots.sh`; two runs byte-identical.
- [x] Junk removed from the example vault (`asdfasdf.svg`, `hi.svg`, `hi!.svg`, `Hi!.svg`, one stray event).
- [x] `./scripts/check.sh` green (2026-12-17, all checks passed).
- [ ] Merged, pushed, tagged `v0.1.3-preview`; the release workflow attaches the Flatpak.

## Log

- 2026-12-17 agent: the first perf pass read 10.9 MB and 83 ms. The shell exports
  `VK_ICD_FILENAMES`, which skips the one-vendor Vulkan pin; `perf.sh` now unsets it. An A/B build of
  `ecd2f59` confirmed `HEAD` equals Run 14 (no regression).
- 2026-12-17 agent: user decision: round the idle memory in prose to about 10 MB; the table keeps 9.8.
- 2026-12-17 agent: the first Flatpak build failed on the runner (`Invalid cross-device link` while
  installing the SDK); a re-run of the failed job passed. At the user's request the release was set
  to Latest (`gh release edit --prerelease=false --latest`) and `release.yml` now creates releases with
  `--latest` instead of `--prerelease`.

## Result

See PERFORMANCE.md Run 20. Release notes in `docs/RELEASE.md`.
