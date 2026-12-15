---
id: M35-002
title: Drawings in the vault: list, create, rename, trash
phase: M35
status: doing
depends_on: [M35-001]
branch: "task/M35-002-drawings-in-the-vault"
---

## Goal

A drawing is an ordinary `.svg` in the vault. The vault walk lists the ones ksic wrote (marker sniff of the first
512 bytes), and create, rename, move and trash work on them. The sidebar shows them with an icon and the tree
and the palette offer "New drawing…".

## Context

[D-0059](../decisions/0059-drawing-format.md). Phase M35: draw, save, close, reopen and edit a flowchart; the
same file opens in a browser and Inkscape.

## Scope

In:

- `VaultEntries.drawings`; `Vault::create_note` etc. already take any path.
- Rename and trash keep working; links to a drawing (`![[x.svg]]`) follow renames.
- Tree rows, context menus, palette command and `Go to note` list drawings.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [ ] A plain `.svg` without the marker is never listed or touched.
- [ ] Tests in app-core and the shell tree tests.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
