---
id: M0-004
title: Quality gates and CI
phase: M0
status: done
depends_on: [M0-001, M0-003]
branch: main
---

## Goal

One command (`./scripts/check.sh`) enforces formatting, lints, tests, licence/advisory
policy and the no-OpenSSL/no-aws-lc rule locally and in CI. Task status is derived from
task files, never hand-maintained.

## Context

- Stack §1 rule 7 (licences, advisories), §12 (tests, cargo-deny, CI matrix), §14 risks
  17, 19, 20, 23.
- Policy: vulnerabilities and yanked crates fail; unmaintained advisories warn with
  justified, expiring ignores.

## Scope

In:

- `deny.toml`: permissive allow-list, advisory policy, wildcard/source bans.
- `scripts/check.sh`: fmt, clippy `-D warnings`, nextest, doctests, cargo-deny, task
  frontmatter validation, dependency-tree guards.
- `scripts/status.sh`: prints and validates the task board from frontmatter.
- `.github/workflows/ci.yml`: Linux/macOS/Windows matrix running the same script.
- `rustfmt.toml` only if defaults need changing (default otherwise).

Out:

- Fixing advisories that only appear once dependencies are added; record time-boxed
  ignores when they do.
- Packaging and release jobs.

## Acceptance criteria

- [x] `./scripts/check.sh` passes from the dev shell on the skeleton workspace.
- [x] `./scripts/status.sh` prints all task files with phase, status and title; it exits
      non-zero if frontmatter is missing or a status is invalid.
- [x] `deny.toml` parses (`cargo deny check`) with no dependencies and is ready for
      additions; unmaintained advisories are warn-only via `cargo audit` (D-0002).
- [x] CI workflow is committed and invokes `./scripts/check.sh` on Linux, macOS and
      Windows. It has not run yet because the repository has no remote.
- [x] The dependency-tree guard fails if `openssl-sys` or `aws-lc-sys` is present
      (verify with a temporary dependency, then remove it).

## Verification

```
nix develop -c ./scripts/check.sh
nix develop -c ./scripts/status.sh
nix develop -c cargo deny check
nix develop -c cargo audit
```

Record the output summary and the temporary-dependency guard test in the log.

## Log

- 2026-11-25 agent: started during the bootstrap session.
- 2026-11-25 agent: cargo-deny 0.21 removed the `warn` level for unmaintained
  advisories, so the policy split into `cargo deny` (licences, vulnerabilities, yanked,
  bans) and `cargo audit` (unmaintained warnings). Recorded in D-0002.
- 2026-11-25 agent: guard test added `openssl-sys 0.9.118` to `app-core`; `cargo tree -i
  openssl-sys` found it and `cargo deny check bans` failed on the explicit ban. Removed
  it and regenerated `Cargo.lock` (0 openssl references).
- 2026-11-25 agent: `status.sh` correctly exits 1 for an invalid status and for a
  missing `title`. Full check green; cargo-audit loaded 1568 advisories.
- 2026-11-25 agent (follow-up after M0-002): GPUI adds 855 packages. The licence gate
  found three unavoidable MPL-2.0 crates; user-approved per-crate exceptions are in
  D-0004. Zlib is allowed globally and NCSA only for the all-features `libfuzzer-sys`
  artifact. Re-ran the full check green; cargo-audit reports 9 unmaintained warnings
  and no vulnerabilities.
- 2026-11-25 agent: added `cargo machete` to `check.sh` and the CI install list so the
  unused-dependency check from stack §12 actually runs.

## Result

`./scripts/check.sh` is the single local gate: fmt, clippy `-D warnings`, nextest,
doctests, cargo-deny, cargo-audit (warn-only for unmaintained), task-board validation
and an OpenSSL/aws-lc tree guard. `deny.toml` allows only the spec's licences plus
Zlib, denies wildcards, unknown registries/git and both forbidden crypto crates, and
carries D-0004's three version-pinned MPL-2.0 exceptions. CI runs the same script on the
three OSes once a remote exists. Follow-up: re-check the MPL exceptions at each GPUI
upgrade.
