---
id: M34-008
title: run-web, the web dev loop
phase: M34
status: done
depends_on: [M34-004]
branch: "task/M34-008-web-dev-shell"
---

## Goal

One dev-shell command builds the browser bundle and serves it, with `/dav/` forwarded to
the developer's own Nextcloud, and a rebuild that takes seconds.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md). Split out of M34-005 so the tooling is
on `main` before the Nextcloud client is.

## Scope

In:

- `run-web [--release]` in the dev shell, `scripts/dev-web.sh`, `scripts/dev-serve.py`.
- Web dev build without debug info and at `opt-level=1`, scoped to `build-web.sh`.
- README "Web build" section.

Out:

- The Nextcloud client (M34-005) and `ksic serve` (M34-006), which replaces the Python
  forwarder.

## Acceptance criteria

- [x] `nix develop -c run-web` builds and serves the page.
- [x] `/dav/` forwarding passes conditional writes (412) and ETags, and logs no credentials.
- [x] An incremental rebuild takes seconds.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c run-web
curl -u USER:PASS -X PROPFIND http://localhost:8765/dav/files/USER/
```

## Log

- 2026-12-15 agent: forwarding checked against a throwaway Nextcloud 34.0.7 (PROPFIND 207,
  create 201 then 412, bad `If-Match` 412, ETag passed through, no credentials in the log).
  Incremental rebuild 17 s to 6 s, wasm 187 MB to 58 MB; first build 4 minutes.

## Result

`run-web` works from any checkout of `main`. Set `KSIC_NEXTCLOUD_URL` to forward `/dav/`.
Not tested against a self-hosted server behind a reverse proxy; that happens with M34-005.
