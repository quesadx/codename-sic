---
id: M22-001
title: Gate dormant remote code behind features
phase: M22
status: done
depends_on: []
branch: task/M22-001-gate-dormant-sync
---

## Goal

A default build no longer compiles CalDAV, OpenDAL, reqwest or the sync engine, which no
setting, command or key can reach (D-0034). The code and its tests stay.

## Scope

In (user decision, 2026-12-13: keyring stays on): `app-calendar` feature `caldav` gates
`caldav.rs` and its dependencies; `app-sync` feature `remote` gates `webdav`, `gdrive`,
`oauth`, `remote`, `sync` and their dependencies, while `secrets` (keyring, used by
`ksic secret`) stays always on. `scripts/check.sh` runs tests and the dependency policy
with `--all-features` so gated code stays tested. Measure binary size and clean build
time before and after in RAM.md. Out: deleting the crates (the plan's v1.1 review).

## Acceptance criteria

- [x] Default `cargo build` of the workspace compiles none of libdav, hyper, opendal,
      reqwest.
- [x] `./scripts/check.sh` green; gated tests run under `--all-features`.
- [x] RAM.md has before/after binary size and clean-build time.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: features `caldav` (app-calendar) and `remote` (app-sync, `secrets`
  stays on); gated tests and `[[test]] required-features`; `scripts/check.sh` runs nextest,
  doctests and the openssl/aws-lc check with `--all-features`. `cargo tree` for `app-ui`
  and `app-cli` shows no libdav, hyper, opendal or reqwest. Measured in RAM.md: build
  -3%, binary unchanged. `./scripts/check.sh` green.

## Result

Dormant code is opt-in and still tested. The measured saving is small (RAM.md); the plan's
v1.1 review should decide whether to delete the crates instead.
