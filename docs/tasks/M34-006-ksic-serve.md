---
id: M34-006
title: ksic serve hosts the bundle and proxies Nextcloud
phase: M34
status: blocked
depends_on: [M34-005]
branch: ""
---

## Goal

`ksic serve --nextcloud <url>` serves the web bundle and forwards `/dav/` to Nextcloud,
so the web build works with a hosted Nextcloud the user cannot configure, with no CORS.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md).

## Scope

In:

- A `serve` subcommand in `app-cli`: static files plus a pass-through proxy that keeps
  no state and never logs `Authorization`.

Out:

- TLS termination (put a reverse proxy in front).

## Acceptance criteria

- [ ] A browser vault round trip through `ksic serve` against a hosted Nextcloud.
- [ ] A test proves `Authorization` never reaches the logs.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-cli
```

## Log

- 2026-12-19 agent: shelved by [D-0072](../decisions/0072-nextcloud-not-planned.md); Nextcloud is not planned. Reopen only if a sync backend is chosen.

## Result
