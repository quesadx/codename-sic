---
id: M30-007
title: Palette finds trash commands by "delete"
phase: M30
status: todo
depends_on: []
branch: ""
---

## Goal

Typing "delete" in the command palette finds "Move note to trash" (and the other trash
commands), since that is the word most people try first.

## Context

Seen in the M30-001 walk. The command label follows the copy rule (name the result), so
the fix is a search alias, not a new label.

## Scope

In: palette matching for trash commands. Out: a trash browser, undo.

## Acceptance criteria

- [ ] "delete" lists "Move note to trash" while a note tab is in front.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-ui palette
nix develop -c ./scripts/check.sh
```

## Log

## Result
