# D-0030: RemoteStore and the OpenDAL WebDAV backend

- Status: accepted
- Date: 2026-11-26
- Task: M6-001

## Context

Stack §9 chooses the built-in sync tier over Apache OpenDAL (`opendal-core` plus
`opendal-service-webdav` 0.59.5, exact-pinned) behind our own `RemoteStore` trait, with
the rustls HTTP transport using `ring`. Sync must never overwrite a remote file without
an ETag condition, and credentials must not enter settings. The M6 gate is Nextcloud.

## Decision

- New crate `app-sync` (no GPUI) owns `RemoteStore`. The trait is object-safe and
  blocking: `list`, `stat`, `read`, `write` with `CreateOnly` or `IfMatch`, and
  `delete` with `IfMatch`. There is no unconditional write variant. The WebDAV
  implementation drives one private current-thread Tokio runtime, matching
  `app-calendar`'s CalDAV boundary and the app's `background_spawn` usage.
- Pins: `opendal-core =0.59.5`, `opendal-service-webdav =0.59.5` and
  `opendal-http-transport-reqwest =0.59.5` with default features off. `reqwest 0.13`
  uses `rustls-no-provider` plus `stream`; `rustls 0.23` enables `ring`, `std` and
  `tls12`. One process-wide `Once` installs the ring provider before the first client is
  built, because reqwest 0.13 registers its client with the reactor at build time and
  reqwest's default feature would select `aws-lc-rs`. reqwest's rustls transport pulls
  `rustls-platform-verifier`, which bundles Mozilla root certificate data as
  `webpki-root-certs` under CDLA-Permissive-2.0; that is permissive data, not code, and
  `deny.toml` scopes the exception to that exact crate and version.
- OpenDAL 0.59.5's WebDAV service supports list, stat and conditional GET, but its
  `webdav_put` and `webdav_delete` do not send `If-Match`/`If-None-Match`; its
  capability correctly omits conditional writes. PUT and DELETE are therefore sent by
  the same store through the same reqwest client with `If-None-Match: *`, `If-Match`,
  and the ring-backed client. List, stat and read still go through OpenDAL. This keeps
  the OpenDAL boundary while preserving the no-silent-overwrite rule; Nextcloud 34.0.6
  was verified to honour both headers (412 on a mismatch). When OpenDAL gains
  conditional PUT/DELETE, the direct path can be removed without changing
  `RemoteStore`.
- Paths are relative, `/`-separated and validated before every operation: no leading or
  trailing `/`, no empty/`.`/`..` segments, no backslash or control characters. URL
  segments are percent-encoded individually. This stops a remote listing from escaping
  the vault later.
- Endpoints must be absolute `http://` or `https://` with a host and no userinfo.
  Passwords are a separate argument; no config type, `Debug` output, error or log line
  carries one. Anonymous access is allowed. Credentials for failures are never echoed.
- Reads and writes are capped at 32 MiB and use 10 s connect / 60 s request timeouts.
  The cap is a deliberate shortcut: notes fit; attachments need streaming later.
- The store returns typed `NotFound`, `ConditionFailed`, `Unsupported`, `InvalidPath`,
  `InvalidEndpoint` and `Request` errors. A missing ETag is `Unsupported`; it is never
  replaced by an unconditional write.

## Consequences

The remote I/O half of vault sync is testable without GPUI and can be swapped by an
in-memory store. WebDAV traffic uses one crypto provider and no OpenSSL or AWS-LC. The
conditional PUT/DELETE duplication is the part to delete first when OpenDAL catches up;
an upgrade task should re-run the real WebDAV test and remove it. Directory entries,
empty directories, attachments and streaming are not represented yet; M6-002 syncs
Markdown notes only.
