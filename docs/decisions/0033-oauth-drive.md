# D-0033: PKCE loopback OAuth, keyring tokens and the Google Drive backend

- Status: accepted
- Date: 2026-12-07
- Task: M6-005

## Context

M6 needs a second vault backend without an embedded browser. Stack §9 rejects
`oauth2` 5.0.0 and `tiny_http` for their 2026 CVEs and asks for a small PKCE +
loopback flow behind our own boundary, with a `reqwest` rustls/ring transport.
M6-001 already provides `RemoteStore`, M6-004 the keyring. Google's `drive.file` is
the non-sensitive scope; restricted scopes require app verification (stack risk 5).
OpenDAL 0.59.5 has a `gdrive` service, but Google Drive v3 exposes no ETag and
OpenDAL's gdrive capability has no conditional write.

## Decision

- `app-sync::oauth` owns the flow. `Pkce` uses a 32-byte system-random verifier and
  `ring` SHA-256 for the S256 challenge; the verifier/state are unpadded base64url from
  a small local encoder, so no base64 dependency is added. The RFC 7636 vector is a
  test. `OAuthToken` redacts both tokens in `Debug`; no log, error or settings type
  prints a token.
- `authorize`/`authorize_with` bind `127.0.0.1:0`, use `/callback` as the redirect path,
  and accept exactly one callback within 5 minutes. A callback must carry the matching
  `state`; `error=access_denied`, a wrong state and a timeout return typed errors and
  never exchange a code. Unrelated paths are answered 404 and ignored. The system
  browser is launched with `xdg-open`, `open` or `cmd /C start`; if that fails, the
  error carries the authorization URL. No embedded browser, deep links, device code
  or alternate providers are implemented.
- `GoogleOAuth` uses `https://accounts.google.com/o/oauth2/v2/auth` and
  `https://oauth2.googleapis.com/token`, scope
  `https://www.googleapis.com/auth/drive.file`, `access_type=offline` and
  `prompt=consent`. The client id is required in `sync.client_id`; the client secret is
  optional and comes from keyring `google-client-secret` (or
  `SIC_GOOGLE_CLIENT_SECRET` for a run). The refresh token is stored only in keyring
  `google-drive` under service `sic`; the access token and expiry stay in memory for
  the process. Refresh happens when the token expires or within 60 seconds; a rejected
  refresh token (`invalid_grant`) opens one fresh authorization.
- `GdriveStore` is `opendal-service-gdrive =0.59.5` behind `RemoteStore` with the same
  `opendal-http-transport-reqwest` + `rustls`/`ring` transport as WebDAV. Google Drive
  reports `modifiedTime` but no ETag, so the store uses that timestamp as its version
  string. Every write and delete first stats the path and compares that version, then
  performs the OpenDAL operation and re-stats after a write. This guard is not atomic:
  Google Drive v3 has no supported `If-Match` precondition and OpenDAL has no
  conditional gdrive write. `shortcut: modifiedTime guard before write, upgrade when
  Drive exposes an atomic precondition or OpenDAL implements conditional gdrive
  writes.` The rest of the sync engine is unchanged.
- Settings accept `provider: "gdrive"` with a non-empty `root` folder and `client_id`;
  WebDAV still requires its endpoint. A Drive sync that cannot refresh, authorize or
  store its refresh token fails before `sync_vault` runs, so no local or remote file is
  touched.

## Consequences

Nextcloud remains the M6 gate; Drive is opt-in and is exercised only against a local
fake token endpoint and the store's build/path tests. A real Drive run needs a Google
Cloud project, an OAuth desktop client, a test account and Google's scope review for
anything beyond `drive.file`; none were available here. The non-atomic Drive version
guard means a concurrent edit between the stat and the write can still be overwritten;
WebDAV remains the backend with true conditional writes. The manual authorization URL
returned when no browser opens cannot complete the loopback flow by itself; a future
flow could keep the listener alive while displaying the URL. A move to a different
cloud provider reuses the `OAuthProvider` and `RemoteStore` boundaries.
