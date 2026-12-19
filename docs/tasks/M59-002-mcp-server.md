---
id: M59-002
title: ksic mcp, the vault as a local MCP server
phase: M59
status: todo
depends_on: []
branch: ""
---

## Goal

`ksic mcp` serves the open vault over stdio as an MCP server, so AI agents (Claude Code,
Cursor and others) can search and read notes and read and create calendar events, with
every write as safe as the app's own.

## Context

`app-cli` (vault and search commands, M1-006), `app-core::vault` atomic writes, the index,
D-0052 (link renames), D-0065 (`event:` links). No telemetry, no account, no network.

## Scope

In:

- A `docs/decisions/` record first (proposed, then the user's sign-off): the tool list, the
  transport (stdio only), and the safety rules.
- Read tools: `search`, `read_note`, `list_notes`, `backlinks`, `list_events`.
- Write tools: `create_note`, `append_to_note`, `create_event`. All go through
  `app_core::fs` and the atomic write; an existing file is never overwritten (an unresolvable
  clash becomes a conflict copy); no delete tool, trash only.
- A hand-written JSON-RPC loop over `serde_json` (already a dependency); a new dependency
  needs a clear reason in the ADR.
- Tests: protocol round-trip with `proptest` on message framing, a write that hits an
  existing file, and the vault staying readable without the database.

Out: HTTP or SSE transport, authentication, remote access, a plugin runtime.

## Acceptance criteria

- [ ] ADR accepted.
- [ ] An MCP client lists the tools and each one works against the example vault.
- [ ] No write overwrites or deletes a user file.
- [ ] README documents the config snippet for an MCP client.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-cli
```

Plus a recorded session with a real MCP client.

## Log

## Result
