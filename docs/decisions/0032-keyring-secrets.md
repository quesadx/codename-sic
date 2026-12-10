# D-0032: OS keyring storage for CalDAV, WebDAV and GitHub secrets

- Status: accepted; amended by D-0037 (GitHub secret removed)
- Date: 2026-11-26
- Task: M6-004

## Context

Stack §9 chooses `keyring-core` with platform stores; D-0025, D-0026 and D-0029 deferred
keyring storage until M6. Until now each action read an environment variable directly:
`SIC_CALDAV_PASSWORD`, `SIC_WEBDAV_PASSWORD` and `SIC_GITHUB_TOKEN`. Linux sessions may
have no Secret Service (stack risk 24), so a failed keyring may not panic or silently
fall back to plaintext.

## Decision

- `app-sync::secrets` owns the keyring boundary. `SecretKind` has exactly three values,
  `caldav`, `webdav` and `github`, stored under service `sic` with the kind string as the
  fixed keyring user name. Per-account names are a follow-up.
- Linux uses `zbus-secret-service-keyring-store = "=1.0.1"` with
  `default-features = false, features = ["rt-tokio-crypto-rust"]` through
  `keyring-core = "=1.0.1"`. No macOS or Windows store is built yet: those platforms
  return `Unavailable` until a licence-checked store exists.
- The store is initialized once per process on first use. If a default store is already
  installed (the keyring-core mock in tests), it is left in place. Initialization failure
  is cached and reported as a clear error; there is no retry within the process.
- Resolution for a run: a non-empty environment variable wins; otherwise the keyring is
  read. `Ok(None)` means neither source has a value, matching the old missing-variable
  behavior at the call sites. A keyring access error becomes `Unavailable` naming the
  environment variable, so the caller can show one actionable notice.
- Environment values are never imported into the keyring automatically. The enrollment
  paths are `sic secret set <caldav|webdav|github>` (one line from stdin), `delete` and
  `status` (present/absent only). Secrets are never printed by `Debug`, error messages or
  settings. `Secret` prints as `Secret(***)`.
- CalDAV sync, WebDAV vault sync and GitHub follow-up refresh use the resolver instead of
  reading the environment directly. The app does not prompt for secrets yet.

## Consequences

One keyring item per secret, usable from the app and the CLI. Headless runs and tests keep
working through the environment override, and a missing Secret Service degrades with a
message instead of a panic or plaintext file. Multiple accounts, secret prompts in the
window, automatic migration of existing environment secrets and OAuth token storage
(M6-005) remain out of scope. The fixed user names mean rotating to per-account names
later needs a small migration.
