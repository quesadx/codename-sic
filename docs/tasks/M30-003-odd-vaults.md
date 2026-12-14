---
id: M30-003
title: Large and odd vaults
phase: M30
status: todo
depends_on: [M30-006]
branch: ""
---

## Goal

Large vaults and odd files never crash, hang the UI or get rewritten unprompted.

## Context

Preview plan ([plans/preview.md](../plans/preview.md)), Step 2.

## Scope

In: thousands of notes, non-UTF-8 and CRLF files, symlinks, a read-only file, broken frontmatter. Out: performance work beyond fixing a hang.

## Acceptance criteria

- [ ] Each odd case opens or is skipped with a message, and no file changes on disk without an edit.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
