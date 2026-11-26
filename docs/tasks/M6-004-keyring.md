---
id: M6-004
title: OS keyring for secrets
phase: M6
status: doing
depends_on: [M6-003]
branch: task/M6-004-keyring
---

## Goal

Store the CalDAV password, WebDAV password and GitHub token in the OS keyring instead of
the environment, with an explicit environment override for tests and headless use.
Secrets never enter settings, logs, screenshots or the repository.

## Context

- Stack §9: `keyring-core` 1.0.1 plus the platform stores; Linux uses Secret Service via
  `zbus-secret-service-keyring-store` with `crypto-rust`. Secrets never in config.
- D-0029 and D-0026 both defer keyring storage to M6. M5-005 reads
  `SIC_GITHUB_TOKEN`; M4-008/M4-009 read `SIC_CALDAV_PASSWORD`; M6-003 adds
  `SIC_WEBDAV_PASSWORD`.
- Stack §14 risk: a Linux session may have no Secret Service daemon. The app must
  degrade to the environment and say why; it must not panic or fall back to plaintext.
- `keyring-core` provides a mock credential store for tests.

## Scope

In:

- `app-sync::secrets`: fixed `SecretKind` values `caldav`, `webdav` and `github` stored
  under service `sic` (fixed user names now; per-account scoping is a follow-up).
  `set`, `get`, `delete` and `status`; `Debug` never prints a value.
- One-time keyring initialization. Linux uses the zbus Secret Service store with
  `default-features = false, features = ["rt-tokio-crypto-rust"]`; macOS and Windows
  stores are target-specific dependencies only if `cargo deny` accepts their licences
  (the Windows store licence is currently unverified, so it may ship as
  `unsupported platform` for now). Exact pins for `keyring-core = "=1.0.1"` and
  `zbus-secret-service-keyring-store = "=1.0.1"`.
- Resolution rule at the call sites: a non-empty environment variable wins for that
  run; otherwise read the keyring; if the keyring is unavailable, return a clear
  `Unavailable` reason. Environment values are never written to the keyring
  automatically.
- CLI: `sic secret set <caldav|webdav|github>` reads one line from stdin, `delete` and
  `status` (present/absent only). Bad names and unavailable stores exit non-zero with a
  clear message.
- App wiring: the CalDAV sync action, the WebDAV sync action and the forge refresh use
  the resolver instead of `std::env::var` directly. A missing secret produces the same
  actionable notice as a failed auth today.
- Tests: mock-store set/get/delete and absence; fixed account names; environment
  precedence; unavailable-store error text; CLI set/status/delete against the mock store;
  no secret appears in `Debug`, errors or log records.
- Real evidence: with the GNOME session keyring, store and retrieve a dummy value, then
  delete it; show `sic secret status` before/after. Record the environment fallback when
  the keyring is unavailable.
- D-0032 records the fixed account names, platform stores, environment precedence and the
  no-auto-import rule.

Out:

- Multiple accounts or per-vault secret names.
- Secret prompts inside the GPUI window; the CLI and environment are the enrollment
  paths for now.
- Migrating existing environment secrets automatically.
- OAuth token storage (M6-005 uses the same store).

## Acceptance criteria

- [ ] The three secrets round-trip through the OS keyring and can be deleted.
- [ ] A set environment variable takes precedence for that process and is never written
      to the keyring.
- [ ] An unavailable Secret Service yields a clear error and falls back to the
      environment without panicking or writing plaintext.
- [ ] CalDAV sync, WebDAV sync and GitHub follow-ups work with keyring-held secrets and
      with the environment override.
- [ ] No secret value appears in `Debug`, errors, logs or settings files.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-sync
nix develop -c cargo test -p app-cli
nix develop -c cargo test -p app-ui
printf 'test-secret\n' | nix develop -c cargo run -p app-cli -- secret set caldav
nix develop -c cargo run -p app-cli -- secret status
nix develop -c cargo run -p app-cli -- secret delete caldav
nix develop -c ./scripts/check.sh
```

Record the keyring store used, the status output, the fallback run and the commands.

## Log

- 2026-11-26 agent: cut from the PLAN M6 order as the keyring task.
- 2026-11-26 agent: started on `task/M6-004-keyring`.

## Result

TBD.
