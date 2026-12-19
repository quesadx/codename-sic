---
id: M58-002
title: Drop Nextcloud from the plan, keep the web build
phase: M58
status: done
depends_on: [M58-001]
branch: task/M58-002-drop-nextcloud
---

## Goal

The plan holds only the WebAssembly web build and a possible, undecided sync. Nextcloud is
not planned.

## Scope

In: D-0072, PLAN, AGENTS.md, README wording, D-0034 and D-0058 status lines, M34-006 and
M34-007 shelved.
Out: any code, the `app-sync` WebDAV code, `run-web` and its pass-through, the
`task/M34-005-web-webdav-vault` branch and its task file (re-scoped when picked up).

## Acceptance

- [x] D-0072 accepted and indexed; D-0058 and D-0034 statuses point at it.
- [x] PLAN "Next" has only the web build; sync is a backlog item with no backend.
- [x] AGENTS.md says all remote sync is dormant.
- [x] `./scripts/check.sh` passes.

## Log

- 2026-12-19 agent: M34-006 and M34-007 set to `blocked` with a shelved note. M34-005 is
  untouched on `main` so the web branch merges cleanly; PLAN says to re-scope it first.

## Result

Nextcloud is out of the plan. Open: what the browser vault persists to, and whether and
how sync returns; each needs its own decision record.
