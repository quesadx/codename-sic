---
id: M6-005
title: PKCE loopback OAuth and Google Drive
phase: M6
status: done
depends_on: [M6-001, M6-004]
branch: task/M6-005-oauth-drive
---

## Goal

Authorize Google Drive without an embedded browser: a small PKCE + loopback flow behind
an `OAuthProvider` trait, tokens in the keyring, and a Drive backend behind
`RemoteStore` so the same vault sync can run against it. Nextcloud remains the M6 gate;
real Google verification depends on app credentials.

## Context

- Stack §9: custom PKCE + refresh-token + loopback (`hyper` 1 / Tokio `TcpListener`) flow
  behind `OAuthProvider` in `app-sync`; avoid `oauth2` 5.0.0 and `tiny_http` (two 2026
  CVEs). `reqwest 0.13` with rustls and ring. `keyring-core` holds refresh tokens.
- Stack §14 risk 5: `drive.file` is the non-sensitive scope; restricted scopes need
  Google verification. Real Drive sync cannot be claimed without an app client.
- OpenDAL `opendal-service-gdrive` `0.59.5` accepts an access token or a refresh token +
  client id/secret. Prefer our own refresh so token lifetime and keyring stay in
  `app-sync`.
- M6-001 provides `RemoteStore`; M6-003 the `provider` setting; M6-004 the secret store.

## Scope

In:

- `app-sync::oauth`: `OAuthProvider` trait (`authorize_url`, `exchange`, `refresh`) and
  `OAuthToken { access_token, refresh_token, expires_at }`.
- `Pkce` with S256 (ring SHA-256 and system randomness), a random `state`, and
  `base64url` with no padding. Tests use the RFC 7636 vector.
- Loopback flow: bind `127.0.0.1:0`, use the resulting port in the redirect URI, open
  the system browser without a new dependency (`xdg-open`, `open`, `cmd /C start`), and
  accept exactly one callback with a 5-minute timeout. The callback must match `state`;
  errors (`error=access_denied`, wrong state, timeout) are clear and leave no token.
  If the browser cannot be opened, return the authorization URL so the user can open it.
- `GoogleOAuth`: authorization and token endpoints, `drive.file` scope, optional
  client secret from the keyring (`google-client-secret`) for token exchange/refresh,
  and `offline` access. No client secret is required in settings.
- `GdriveStore::open(root, token)`: OpenDAL `opendal-service-gdrive = "=0.59.5"` with
  the same reqwest/ring transport as M6-001, implementing `RemoteStore`. Access tokens
  are refreshed through the provider when expired (or within 60 s of expiry), then the
  store is rebuilt; a refresh failure is reported without touching files.
- Settings: `sync.provider` gains `gdrive` with `root` and `client_id`; WebDAV-only
  fields are validated per provider. The refresh token lives only in the keyring, keyed
  to the provider (fixed `google-drive` account).
- UI: the sync action uses the Drive store when configured; token expiry opens the
  browser flow once and then continues the sync. A failed authorization shows the
  reason and does not write anything.
- Tests: PKCE vector and verifier properties; state mismatch, denial, duplicate
  callback and timeout; token exchange and refresh against a local fake token endpoint;
  expiry handling; settings for both providers; a fake `RemoteStore` proves the sync
  action is backend-agnostic; Gdrive store build/path mapping with a fake token.
- Real evidence: the local fake endpoint flow end to end; a real Google run only if
  `SIC_GOOGLE_CLIENT_ID` and a test account are available, otherwise the task records
  exactly what remains blocked and why. D-0033 records the flow, scopes and token
  policy.

Out:

- Microsoft/Dropbox providers, OneDrive, device-code flow, deep links.
- A browser UI, an account picker or multiple Google accounts.
- Drive-specific sharing, permissions or file pickers.
- Claiming real Drive sync without the app credentials and a verification plan.

## Acceptance criteria

- [x] The PKCE challenge matches the RFC vector and verifiers/state use system
      randomness.
- [x] A local fake provider completes authorize → callback → exchange → refresh; a
      state mismatch, denial and timeout leave no token.
- [x] Tokens are stored only in the keyring and never printed.
- [x] `sync.provider = "gdrive"` builds a Drive store with a fresh access token and the
      sync action treats WebDAV and Drive the same.
- [x] The real Google limitation is recorded honestly (setup needed, or evidence).
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-sync
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

Record the PKCE vector, the fake-flow request/response, the keyring status and the
Google setup or the exact blocker in the log.

## Log

- 2026-11-26 agent: cut from the PLAN M6 order as the OAuth and Drive task.
- 2026-12-07 agent: started on branch `task/M6-005-oauth-drive`; status `doing`.
- 2026-12-07 agent: `app-sync::oauth` adds the `OAuthProvider` trait, `OAuthToken`,
  `Pkce` and `GoogleOAuth`. `Pkce` takes a 32-byte system-random verifier and computes
  S256 with ring SHA-256; verifier and state are unpadded base64url from a local
  encoder, so no base64 crate is added. The RFC 7636 vector
  `dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk` →
  `E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM` is a test. `OAuthToken` prints both
  tokens as `***`.
- 2026-12-07 agent: the loopback flow binds `127.0.0.1:0`, uses
  `http://127.0.0.1:<port>/callback`, accepts one matching callback within five minutes
  and answers unrelated paths with 404. Wrong state, `error=access_denied` and timeout
  return typed errors before any exchange. The browser is opened with `xdg-open`,
  `open` or `cmd /C start`; a failed launch returns the authorization URL in the error.
- 2026-12-07 agent: `GoogleOAuth` uses the Google authorization/token endpoints,
  `drive.file`, `access_type=offline` and `prompt=consent`. The client id is required in
  `sync.client_id`; the optional client secret comes from keyring
  `google-client-secret`/`SIC_GOOGLE_CLIENT_SECRET`. The refresh token is keyring-only
  (`google-drive`); the access token and expiry stay in memory. A token within 60 s of
  expiry refreshes; `invalid_grant` falls through to one fresh browser authorization.
- 2026-12-07 agent: `GdriveStore` uses `opendal-service-gdrive =0.59.5` with the same
  reqwest/rustls/ring transport as WebDAV. Drive v3 has no ETag and OpenDAL has no
  conditional gdrive write, so the store uses `modifiedTime` as its version string,
  checks it immediately before a write/delete and re-stats after a write. The check is
  not atomic; D-0033 records the `shortcut` and the upgrade path. A token or keyring
  failure happens before `sync_vault`, so nothing is written.
- 2026-12-07 agent: `app-runtime` adds `SyncProvider::Gdrive` and `Sync.client_id`.
  `gdrive` requires a non-empty root folder and client id; WebDAV still requires its
  endpoint. `SecretKind` gains `google-drive` (keyring only, no environment override)
  and `google-client-secret` (environment fallback). `app-ui` reuses a fresh cached
  access token, refreshes in the background, or opens the browser once; the sidebar
  shows the authorization wait and every failure. The fake-store UI test now runs once
  with a WebDAV config and once with a gdrive config, proving the action is
  backend-agnostic.
- 2026-12-07 agent: tests. `app-sync` 32 passed, 1 ignored (real WebDAV); `app-runtime`
  19 passed, 1 ignored; `app-ui` 84 passed. OAuth coverage: base64url RFC 4648 vectors,
  the RFC 7636 PKCE vector, generated verifier properties, authorize URL parameters,
  the full loopback → callback → local token endpoint → exchange flow, request form
  (`grant_type=authorization_code`, `code`, `redirect_uri`, `client_id`,
  `code_verifier`, `client_secret`), refresh (`grant_type=refresh_token`), rejected
  `invalid_grant`, the 60 s expiry margin, state mismatch, denial, unrelated request,
  duplicate callback (one exchange), timeout and browser-launch failure. Store coverage:
  build with a fake token, no token/root leakage, relative-root validation, empty token
  rejection and missing `modifiedTime`. Settings coverage: valid gdrive, missing
  root/client id/blank client id, and the WebDAV cases. Keyring status at the end of
  the task:
  `caldav: absent`, `webdav: absent`, `github: absent`, `google-drive: absent`,
  `google-client-secret: absent`; no `SIC_GOOGLE_*` variable was set.
- 2026-12-07 agent: real Google run is blocked: this machine has no
  `SIC_GOOGLE_CLIENT_ID` and no Google Cloud project/desktop OAuth client or test
  account. A real run needs a project with the Drive API enabled, an OAuth desktop
  client id (the optional client secret in the keyring), a test account, and Google's
  verification plan for anything beyond `drive.file`. Drive v3 also has no atomic
  If-Match, so the backend's pre-write version check can lose a concurrent edit; no
  real Drive sync is claimed. D-0033 records the setup, scope and token policy.
- 2026-12-07 agent: two lockfile advisories blocked the gate and were fixed without
  changing a stack pin: `serde_json 1.0.154 → 1.0.157` (RUSTSEC-2026-0649) and
  `pin-project-lite 0.2.18 → 0.2.19` (yanked crate). The date-sensitive calendar UI
  test was anchored to today so it does not expire with the month.
- 2026-12-07 agent: `./scripts/check.sh` passes: fmt, clippy `-D warnings`, 317
  nextest tests passed with 4 skipped, doctests, machete, deny, audit (10 allowed
  unmaintained warnings), task board and dependency policy. No `openssl-sys` or
  `aws-lc-sys` in the tree.

## Result

PKCE loopback OAuth and the Google Drive backend are implemented behind the existing
`OAuthProvider` and `RemoteStore` boundaries. Authorization runs without an embedded
browser, tokens stay in the keyring (refresh token) or memory (access token), and
`sync.provider = "gdrive"` builds a Drive store that the unchanged sync action treats
like WebDAV. The local fake endpoint proves the whole flow; a real Google run remains
blocked by app credentials and Drive v3's missing atomic preconditions, recorded in
D-0033. The Nextcloud M6 gate is unchanged and was already met by M6-003.

Evidence: the `app-sync`, `app-runtime` and `app-ui` tests above; the keyring status
transcript; D-0033; and `./scripts/check.sh` green.

Follow-ups: a real Google account run when credentials exist; an atomic Drive
precondition when Google or OpenDAL provides one; a manual authorization-URL flow that
keeps the loopback listener alive; multiple Google accounts and other OAuth providers
remain out of scope.
