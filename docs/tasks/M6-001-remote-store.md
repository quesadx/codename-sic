---
id: M6-001
title: RemoteStore and WebDAV backend
phase: M6
status: done
depends_on: []
branch: task/M6-001-remote-store
---

## Goal

A `RemoteStore` boundary in a new `app-sync` crate and a working OpenDAL WebDAV
implementation: list, stat, read, conditionally write and conditionally delete vault
files on a real WebDAV server. No sync engine, settings or UI yet; this is the remote
I/O M6-002 builds on.

## Context

- Stack §9: Tier 1 sync engine over Apache OpenDAL (`opendal-core` +
  `opendal-service-webdav`) `0.59.5`, exact-pinned, behind our own `RemoteStore` trait,
  with the rustls/ring HTTP transport.
- Stack §1: exact pins for OpenDAL, one crypto provider (ring), no `openssl-sys` or
  `aws-lc-sys`.
- Stack §13: `app-sync` owns `RemoteStore`, the OpenDAL engine, conflict handling,
  OAuth and keyring.
- AGENTS.md: files are the source of truth; never overwrite silently; no secrets in
  config; domain crates exchange plain strings and byte ranges.
- M4-008's CalDAV writer already uses conditional ETags; file sync needs the same
  guarantee through OpenDAL, not a second hand-rolled WebDAV client.
- D-0030 records the OpenDAL pins, transport/TLS choice and trait design.

## Scope

In:

- New workspace crate `app-sync`, no GPUI dependency, with exact pins
  `opendal-core = "=0.59.5"`, `opendal-service-webdav = "=0.59.5"` and
  `opendal-http-transport-reqwest = "=0.59.5"` (default features off).
  `reqwest` with `default-features = false, features = ["rustls-no-provider", "stream"]`
  and `rustls` with `ring`, `std`, `tls12`; a process-wide `Once` installs the ring
  provider before the client is built.
- `RemoteStore` trait (object-safe, blocking; the WebDAV implementation drives one
  private current-thread Tokio runtime, matching `app-calendar`'s sync boundary):
  - `list() -> Result<Vec<RemoteEntry>, RemoteError>`: every file under the configured
    root, recursively, `/`-separated paths relative to the root.
  - `stat(path) -> Result<Option<RemoteMeta>, RemoteError>`.
  - `read(path) -> Result<RemoteFile, RemoteError>` with bytes and the ETag read.
  - `write(path, bytes, WriteCondition) -> Result<RemoteMeta, RemoteError>` where the
    condition is `CreateOnly` (fails if anything exists) or `IfMatch(&str)` (fails on a
    missing file or a different ETag).
  - `delete(path, if_match: &str) -> Result<(), RemoteError>`; a mismatch is a conflict,
    a missing file is an error the caller can distinguish from a condition failure.
- Types: `RemoteEntry { path, size, etag: Option<String> }`,
  `RemoteMeta { path, size, etag }`, `RemoteFile { bytes, etag }`. ETags are kept
  verbatim (quotes and weak prefixes included). A file operation with no usable ETag is
  an `Unsupported` error, never an unconditional write.
- Path validation shared by callers: non-empty, relative, `/`-separated, no leading or
  trailing `/`, no empty, `.` or `..` segments, no `\`, no control characters. This is
  what stops a crafted remote listing from escaping the vault later.
- `WebDavStore::open(endpoint, root, username, password)`: endpoint must be `http://`
  or `https://` with a non-empty host; root is passed to OpenDAL as-is. Password is a
  separate argument with no field in settings or `Debug` output; empty/absent means
  anonymous. `check()` performs a root list to prove connectivity and auth.
- OpenDAL errors map to `RemoteError`: `NotFound`, `ConditionFailed`, `Unsupported`,
  `InvalidPath`, `InvalidConfig`, and `Request { action, path, message }`; messages name
  the action and path but never credentials.
- Tests: path validation; endpoint validation; a small fake implementing the trait to
  prove object safety; error mapping (OpenDAL kinds to `RemoteError`); a real WebDAV
  round trip behind `#[ignore]` using `SIC_WEBDAV_URL`, `SIC_WEBDAV_ROOT`,
  `SIC_WEBDAV_USERNAME` and `SIC_WEBDAV_PASSWORD` (list, read, create-only write,
  if-match update, stale-etag refusal, if-match delete).
- Real evidence against a local Nextcloud WebDAV folder: record the container/setup,
  the files created and read, the stale-ETag refusal and the delete.
- D-0030 records the dependency pins, ring install, blocking trait, conditional-write
  rule and the no-secrets-in-config policy.

Out:

- Vault scanning, sync state, merging, conflict copies and deletion policy (M6-002).
- Settings, the sync action, notices and Nextcloud end-to-end gate (M6-003).
- Keyring (M6-004); OAuth and Google Drive (M6-005).
- Directory entries, empty directories, streaming or files over 32 MiB (the store
  returns `Unsupported` above that cap), retries, cache layers and presigned URLs.
- Bearer-token WebDAV auth; basic auth and anonymous only.

## Acceptance criteria

- [x] `app-sync` builds with the exact OpenDAL pins and the WebDAV store implements
      `RemoteStore`.
- [x] A real WebDAV server round-trips list, read, create-only write, if-match update
      and if-match delete; a stale ETag changes nothing.
- [x] Path and endpoint validation rejects traversal, absolute paths, empty segments and
      non-HTTP endpoints before any request.
- [x] Credentials never appear in `Debug`, errors or logs; no secret field exists in a
      config type.
- [x] `cargo tree -p app-sync` has no `openssl-sys` or `aws-lc-sys`; `./scripts/check.sh`
      passes.

## Verification

```
nix develop -c cargo test -p app-sync
SIC_WEBDAV_URL=http://127.0.0.1:8080/remote.php/dav/files/admin \
SIC_WEBDAV_ROOT=sic-test SIC_WEBDAV_USERNAME=admin SIC_WEBDAV_PASSWORD=secret \
  nix develop -c cargo test -p app-sync -- --ignored
nix develop -c cargo tree -p app-sync | grep -E 'opendal|reqwest|rustls'
nix develop -c ./scripts/check.sh
```

Record the fake-trait test, the real WebDAV files and ETags, the stale-ETag result and
the dependency tree in the log.

## Log

- 2026-11-26 agent: cut from the PLAN M6 order as the remote I/O foundation.
- 2026-11-26 agent: started on branch `task/M6-001-remote-store`.
- 2026-11-26 agent: added `app-sync` with the blocking object-safe `RemoteStore`
  (`list`, `stat`, `read`, conditional `write`, conditional `delete`), path/endpoint
  validation, a 32 MiB file cap and typed errors. Exact pins `opendal-core`,
  `opendal-service-webdav` and `opendal-http-transport-reqwest` at 0.59.5; reqwest
  0.13 with `rustls-no-provider`, rustls 0.23 with ring, one process-wide ring install.
- 2026-11-26 agent: OpenDAL 0.59.5's WebDAV `webdav_put`/`webdav_delete` do not send
  `If-Match`/`If-None-Match`, so a conditional write through OpenDAL returned
  `Unsupported` against Nextcloud. PUT and DELETE now use the same reqwest client and
  ring transport directly, while list/stat/read stay on OpenDAL. Nextcloud 34.0.6
  confirmed `If-None-Match: *`, `If-Match` and conditional DELETE (412 on a mismatch).
  D-0030 records the split and the removal trigger.
- 2026-11-26 agent: reqwest's rustls transport pulled `webpki-root-certs 1.0.12`
  (CDLA-Permissive-2.0 data). `deny.toml` allows it only for that exact crate and
  version; `cargo deny check` passes. This needs a second look at the next reqwest or
  rustls-platform-verifier update.
- 2026-11-26 agent: tests. `cargo test -p app-sync` 8/8: trait object safety, path and
  endpoint validation, per-segment URL encoding, root validation, OpenDAL error mapping,
  and `Debug` not leaking the endpoint or password. The ignored real test passed against
  a local Nextcloud 34.0.6.2 Docker container (`127.0.0.1:8080`, root `sic-test`):
  `app-sync-test-2776805.md` created with ETag
  `"9e560242ba4b6c79ba4d173a35549138"`, updated with ETag
  `"f0e4f7161c2f9ee5e65446425e59cd89"`; create-existing, stale update and stale delete
  were refused without changing bytes, then the file was deleted and the collection was
  left empty.
- 2026-11-26 agent: `./scripts/check.sh` passes (fmt, clippy, 246 nextest tests with 3
  skipped, doctests, machete, deny, audit, task board and dependency policy). `cargo
  tree -p app-sync` shows `opendal-* 0.59.5`, `reqwest 0.13.5`, `rustls 0.23.46`; no
  `openssl-sys` or `aws-lc-sys`.

## Result

`app-sync` is the M6 remote boundary. `RemoteStore` lists, stats, reads, creates only
when absent, updates only by ETag and deletes only by ETag; there is no unconditional
write. `WebDavStore` uses OpenDAL 0.59.5 for list/stat/conditional read and the same
ring-backed reqwest client for conditional PUT/DELETE because OpenDAL's WebDAV service
does not yet send those headers. Paths are validated per segment and percent-encoded;
endpoints reject userinfo; passwords live only in the store and never in config, `Debug`
or errors. Files are capped at 32 MiB. D-0030 records the pins, TLS choice, conditional
write split and the scoped CDLA exception for Mozilla root-certificate data.

Follow-ups: M6-002 consumes `RemoteStore` for the three-way vault sync; an OpenDAL
upgrade that adds conditional PUT/DELETE should remove the direct HTTP path; the
`webpki-root-certs` CDLA exception should be re-checked when reqwest or
`rustls-platform-verifier` changes. Attachments and streaming remain out of scope.
