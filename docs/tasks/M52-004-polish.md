---
id: M52-004
title: Polish the M52 changes (stale comments and docs)
phase: M52
status: done
depends_on: [M52-003]
branch: task/M52-004-polish
---

## Goal

Leave no stale comment or doc behind the M52 work.

## Scope

In: comments in `vendor/zorite-editor/src/element.rs` that still said only image and math
providers are replayed; `AGENTS.md` vendor lines that said one or two patches; the
PERFORMANCE.md header. Out: behaviour (none changed).

## Acceptance

- [x] No code change beyond comments; `scripts/check.sh` green.

## Result

Docs and comments match the code after M52-001 to M52-003.
