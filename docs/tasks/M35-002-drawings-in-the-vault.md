---
id: M35-002
title: Drawings in the vault: list, create, rename, trash
phase: M35
status: done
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
- Rename, move and trash work on drawings (the rename keeps `.svg`; open tabs follow or close). Link
  rewriting waits for M35-008, when notes can embed a drawing.
- Tree rows, context menus, palette command and `Go to note` list drawings.

Out:

- Rotation, images inside drawings, real-time collaboration, diagram-as-code (Mermaid is a separate feature).

## Acceptance criteria

- [x] A plain `.svg` without the marker is never listed or touched.
- [x] Tests in app-core and the shell tree tests.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: built together with M35-003 on one branch (the tree cannot open a drawing without
  its tab). `VaultEntries.drawings` (512-byte sniff per `.svg`), `VaultView.drawings`,
  `TreeRow::Drawing`, `New drawing…` in the folder and root menus, the File menu and the palette,
  `create_drawing`, rename keeping `.svg`, trash closing the tab, tab paths following renames,
  workspace entry `{"view":"drawing","path":…}` (older builds read it as an unknown view and skip it).
  Lucide `pen-line` and the tool icons are bundled under the existing ISC notice.

## Result

Drawings are listed, created, renamed, moved and trashed like notes; a plain `.svg` is never listed or
touched. app-core: 2 new integration tests; app-ui: see M35-003.
