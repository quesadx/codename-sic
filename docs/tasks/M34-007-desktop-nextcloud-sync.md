---
id: M34-007
title: Desktop syncs a vault with Nextcloud
phase: M34
status: blocked
depends_on: [M34-001]
branch: ""
---

## Goal

The desktop app syncs the open vault with a Nextcloud folder through the dormant
`app-sync` mirror, with settings, a keyring secret, a palette command and a status
line.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md), [D-0030](../decisions/0030-remote-store-webdav.md),
[D-0031](../decisions/0031-vault-sync.md), [D-0032](../decisions/0032-keyring-secrets.md).
D-0034 says to re-read those, not redesign.

## Scope

In:

- `settings.json` accepts `sync` again, for WebDAV/Nextcloud only.
- A "Sync with Nextcloud" palette row and a status line.
- Verification against a real server.

Out:

- CalDAV and Google Drive (still dormant).

## Acceptance criteria

- [ ] A sync round trip and a conflict copy against a real Nextcloud, recorded in the log.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-sync --all-features
```

## Log

- 2026-12-19 agent: shelved by [D-0072](../decisions/0072-nextcloud-not-planned.md); Nextcloud is not planned. Reopen only if a sync backend is chosen.

## Result
