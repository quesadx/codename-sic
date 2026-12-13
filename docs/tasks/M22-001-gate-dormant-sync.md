---
id: M22-001
title: Gate dormant remote code behind features
phase: M22
status: doing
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

- [ ] Default `cargo build` of the workspace compiles none of libdav, hyper, opendal,
      reqwest.
- [ ] `./scripts/check.sh` green; gated tests run under `--all-features`.
- [ ] RAM.md has before/after binary size and clean-build time.

## Log

- 2026-12-13 agent: started.
