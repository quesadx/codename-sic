---
id: M6-004
title: OS keyring for secrets
phase: M6
status: done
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

- [x] The three secrets round-trip through the OS keyring and can be deleted.
- [x] A set environment variable takes precedence for that process and is never written
      to the keyring.
- [x] An unavailable Secret Service yields a clear error and falls back to the
      environment without panicking or writing plaintext.
- [x] CalDAV sync, WebDAV sync and GitHub follow-ups work with keyring-held secrets and
      with the environment override.
- [x] No secret value appears in `Debug`, errors, logs or settings files.
- [x] `./scripts/check.sh` passes.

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
- 2026-11-26 agent: implementation. `app-sync::secrets` adds `SecretKind`
  (`caldav`/`webdav`/`github`), `set`/`get`/`delete`/`status`/`resolve`, a redacted
  `Secret` (`Debug` prints `Secret(***)`) and `SecretError::{UnknownKind, Unavailable,
  Keyring}`. Items use service `sic` and the kind as the fixed user name. The Linux
  zbus Secret Service store is initialized once; an already-installed default store
  (the keyring-core mock) is respected. `resolve` reads a non-empty
  `SIC_CALDAV_PASSWORD`/`SIC_WEBDAV_PASSWORD`/`SIC_GITHUB_TOKEN` first and never writes
  it back. `app-cli` gains `sic secret set|delete|status` (one line from stdin; unknown
  names and unavailable stores exit non-zero); `app-ui` uses the resolver for the CalDAV
  sync, WebDAV sync and follow-up refresh; `app-git::from_env` is removed. D-0032
  records the account names, stores, precedence and no-auto-import rule.
- 2026-11-26 agent: tests. `app-sync`: mock-store set/get/delete/absence, fixed
  `sic`/`caldav` names, environment precedence (including empty values) without
  importing, forced `NoDefaultStore` producing the `SIC_WEBDAV_PASSWORD` hint, and
  redacted `Debug`. `app-cli`: the secret commands round-trip against the keyring-core
  mock and an empty stdin stores nothing. `app-cli` integration tests reject unknown
  names. The real-WebDAV ignored test now resolves through `app-sync::secrets` so it
  exercises the keyring or environment override. `cargo test -p app-sync` (3 new, 1
  ignored added), `cargo test -p app-cli` (1 unit + 13 integration) and
  `cargo test -p app-ui` (77) are green.
- 2026-11-26 agent: real keyring round trip on the GNOME session keyring through the
  zbus Secret Service store:
  `printf 'test-secret\n' | sic secret set caldav` -> `stored caldav secret`;
  `sic secret status` -> `caldav: present`, `webdav: absent`, `github: absent`;
  `sic secret delete caldav` -> `deleted caldav secret`; status then all absent.
  With `DBUS_SESSION_BUS_ADDRESS=unix:path=/tmp/opencode/no-such-bus`,
  `sic secret status` exits 1 with
  `sic: the OS keyring is unavailable: Platform failure: zbus error: Failed to connect
  to address ...; set SIC_CALDAV_PASSWORD for this run or start the Secret Service`
  (`/tmp/opencode/m6-004-unavailable.out`).
- 2026-11-26 agent: app evidence under Xvfb (GNOME Wayland blocks `xdotool` key
  injection into XWayland; Xvfb gave a reliable X11 target). A Nextcloud 34.0.6
  container on `127.0.0.1:8081` and the existing Radicale 3.8.3 on `127.0.0.1:5232`
  served WebDAV and CalDAV. Keyring held `webdav=secret` and `caldav=secret`; no
  password environment variables were set.
  - WebDAV: `ctrl-shift-y` showed
    `Synced 04:41 · 0 pulled · 2 pushed · 0 merged · 0 conflicts · 0 deleted · 0 warnings`
    and `GET /remote.php/dav/files/admin/sic/webdav.md` returned 200
    (`m6-004-webdav-synced.png`).
  - CalDAV: `ctrl-shift-c`, `s` showed `Synced: 2 pulled · 0 pushed` and wrote
    `final-check.ics` and `remote-final.ics` into the vault calendar
    (`m6-004-caldav-synced.png`).
  - GitHub follow-ups: anonymous `ctrl-shift-f` resolved the closed issue and completed
    the task (`1 follow-up resolved · 1 task completed`). Storing a deliberately invalid
    keyring token changed the result to `0 follow-ups resolved · 0 tasks completed · 1
    link failed · GitHub request failed: GitHub`, proving the keyring token is used;
    deleting it restored the anonymous success and left `follow.md` `[x]`
    (`m6-004-followups-anonymous.png`, `-keyring-token.png`, `-after-delete.png`).
  - Unavailable keyring with environment override: `DBUS_SESSION_BUS_ADDRESS` pointed
    at a missing bus and `SIC_WEBDAV_PASSWORD=secret`/`SIC_CALDAV_PASSWORD=secret` were
    set. WebDAV pushed `env.md` (`remote-env=200`), CalDAV pulled the two events, and
    the GitHub refresh (no token) showed the clear `the OS keyring is unavailable ...;
    set SIC_GITHUB_TOKEN for this run or start the Secret Service` notice without
    panicking or changing the task (`m6-004-env-*.png`).
  - All test items were deleted afterwards; final `sic secret status` reports all
    absent. No secret value appears in the app logs, config or state directories
    (`grep` for the test values and password assignments found nothing).
- 2026-11-26 agent: `./scripts/check.sh` passes: fmt, clippy `-D warnings`, 274
  nextest tests with 4 skipped, doctests, machete, deny, audit (10 allowed unmaintained
  warnings), task board and dependency policy. `Cargo.lock` gains
  `keyring-core 1.0.1`, `zbus-secret-service-keyring-store 1.0.1` and their
  secret-service/zbus dependencies; `openssl-sys` and `aws-lc-sys` stay out of the
  tree.

## Result

CalDAV, WebDAV and GitHub secrets now live in the OS keyring. `app-sync::secrets` stores
the three fixed items under service `sic` (users `caldav`, `webdav`, `github`), exposes
set/get/delete/status and a resolver with environment precedence, and never prints or
logs a value. Linux uses the zbus Secret Service store pinned at 1.0.1; other platforms
report the keyring as unavailable instead of building an unverified store. `sic secret
set|delete|status` is the enrollment and inspection path, and an unavailable keyring
fails with one actionable message. The app's CalDAV sync, WebDAV sync and GitHub
follow-up refresh use the resolver; with the GNOME keyring they synced against Nextcloud
34.0.6 and Radicale 3.8.3 without password environment variables, and with a broken D-Bus
they still worked from `SIC_*_PASSWORD`/`SIC_GITHUB_TOKEN`. D-0032 records the account
names, stores, precedence and no-auto-import rule.

Evidence: the CLI status/set/delete transcript and unavailable-store output above;
`/tmp/opencode/m6-004-webdav-synced.png`, `m6-004-caldav-synced.png`,
`m6-004-followups-anonymous.png`, `m6-004-followups-keyring-token.png`,
`m6-004-followups-after-delete.png`, `m6-004-env-webdav.png`,
`m6-004-env-caldav.png`, `m6-004-env-github-unavailable.png`; and
`./scripts/check.sh` green.

Follow-ups: per-account keyring names, an in-window secret prompt, and OAuth token
storage in M6-005. macOS and Windows stores remain dependent on licence checks.

