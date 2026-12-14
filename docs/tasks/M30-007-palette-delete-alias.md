---
id: M30-007
title: Palette finds trash commands by "delete"
phase: M30
status: done
depends_on: []
branch: "task/M30-007-palette-delete-alias"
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

- [x] "delete" lists "Move note to trash" while a note tab is in front.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run -p app-ui palette
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: `command_item` adds the search keyword "delete" to commands whose
  label says trash or starts with Remove (gpui-kit `CommandItem::keywords`). Test:
  `the_palette_finds_trash_commands_by_delete`, which fails without the change.

## Result

Done. "delete" finds Move note to trash, Remove project and Remove repository.
