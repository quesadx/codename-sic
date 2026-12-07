---
id: M6-005
title: PKCE loopback OAuth and Google Drive
phase: M6
status: doing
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

- [ ] The PKCE challenge matches the RFC vector and verifiers/state use system
      randomness.
- [ ] A local fake provider completes authorize → callback → exchange → refresh; a
      state mismatch, denial and timeout leave no token.
- [ ] Tokens are stored only in the keyring and never printed.
- [ ] `sync.provider = "gdrive"` builds a Drive store with a fresh access token and the
      sync action treats WebDAV and Drive the same.
- [ ] The real Google limitation is recorded honestly (setup needed, or evidence).
- [ ] `./scripts/check.sh` passes.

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

## Result

TBD.
