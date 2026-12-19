---
id: M34-005
title: The browser opens a Nextcloud vault over WebDAV
phase: M34
status: blocked
depends_on: [M34-004]
branch: ""
---

## Goal

The web build asks for a Nextcloud user, app password and vault folder, loads the vault
into memory, and writes each save back with a conditional PUT. Credentials stay in
memory.

## Context

[D-0058](../decisions/0058-web-build-nextcloud.md), [D-0030](../decisions/0030-remote-store-webdav.md),
[D-0031](../decisions/0031-vault-sync.md) (conflict-copy rules).

## Scope

In:

- An open-vault form on web.
- Load with PROPFIND + GET; write back with PUT using `If-Match` or `If-None-Match: *`;
  a 412 makes a conflict copy.
- A DAV base path on the same origin only.

Out:

- The proxy (M34-006).

## Acceptance criteria

- [ ] An edit in the browser shows up in Nextcloud, and an edit in Nextcloud shows up on the next open.
- [ ] A concurrent remote edit makes a conflict copy, never an overwrite.
- [ ] `./scripts/check.sh` passes.

## Verification

```
manual: Nextcloud on the same origin as the bundle; record the steps in the log
```

## Log

- 2026-12-19 agent: shelved by [D-0072](../decisions/0072-nextcloud-not-planned.md). The web build stays a demo on the sample vault; a later "connect to a remote vault" with options needs its own decision and task.

## Result
