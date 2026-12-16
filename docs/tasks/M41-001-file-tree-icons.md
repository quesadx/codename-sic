---
id: M41-001
title: File tree icons and unsupported file tabs
phase: M41
status: done
depends_on: []
branch: task/M41-001-file-tree-icons
---

## Goal

The Notes tree reads quickly at a glance: folders, notes, drawings and the vault's other
files each carry a quiet Lucide icon, with icons for common file types even when ksic
cannot open them. Opening an unsupported file opens a tab whose body says the file type
is not supported.

## Context

Design tokens and rules: [DESIGN.md](../DESIGN.md) (flat square chrome, muted 12px tree
icons, ` - ` separators, sentence-case copy). Vault discovery: `app-core/src/vault.rs`;
tree and tab model: `app-ui/src/shell/{tree,tabs,content}.rs`.

## Scope

In:

- `VaultEntries.files`: every other non-hidden, non-ignored file; notes and drawings stay
  in their own lists so the index, links and Garden never see unsupported files.
- Tree rows for those files after drawings, with full file name and a type icon; folder,
  note and drawing rows gain muted 12px icons aligned with them.
- Lucide file-type icons bundled under the existing ISC notice for images, code,
  config/data, audio, video, archives, spreadsheets, keys, fonts and text, plus generic
  file; case-insensitive extension matching.
- Clicking an unsupported file opens a tab (persisted as `{"view":"file","path":…}`) whose
  content area says the file type is not supported; close, restore, rename/move path
  remapping and trash closing follow drawings.
- File context menu: Open, Reveal in file manager, Move to trash.
- Tests in `app-core` and `app-ui`; docs in `DESIGN.md`/`ARCHITECTURE.md`/`PRODUCT.md`.
- `./scripts/check.sh` passes.

Out:

- Previewing or editing unsupported files; indexing/searching them; renaming them from
  the tree menu; changing the quick switcher or search results.

## Acceptance criteria

- [x] The tree lists notes, drawings and other vault files with distinct muted 12px icons;
      folder, note, drawing and file labels align at every depth.
- [x] Common file types map to a fitting Lucide icon; unknown types use the generic file
      icon.
- [x] Unsupported files appear with their extension, open in their own tab, and their
      body states that the file type is not supported.
- [x] Notes, drawings, indexing, links and sync are unchanged by extra files in the vault.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

UI under Xephyr on a vault with a folder, note, drawing and several other file types:
observe the aligned icons and the unsupported message opening a non-Markdown file.

## Log

- 2026-12-16 agent: started; branch created.
- 2026-12-16 agent: added `VaultEntries::files`, tree `File` rows with type icons,
  muted 12px folder/note/drawing icons aligned on one label inset, unsupported-file
  tabs and workspace `file` entries, the file context menu, and bundled Lucide icons
  for document, image, code, config, audio, video, archive, spreadsheet, key and font
  files. Tests cover vault discovery, extension mapping (case-insensitive), icon
  bundling, tree order, opening, restoring and closing an unsupported-file tab.
- 2026-12-16 agent: Xephyr `:105` (1200x800 window, private config/data/state, vault
  `/tmp/opencode/vault-m41` with folders, notes, a drawing, pdf/json/csv/rs/svg/mp3/
  zip/bin files): the tree showed aligned folder, file-text note, pen-line drawing and
  typed file icons; clicking `report.pdf` opened a `report.pdf` tab whose centred body
  read `This file type is not supported yet.` while Home stayed open behind it.
  Screenshots `/tmp/opencode/m41-tree.png` and `/tmp/opencode/m41-report.png`. App and
  Xephyr stopped.
- 2026-12-16 agent: `nix develop -c ./scripts/check.sh` passed (820 tests, 6 skipped);
  graphify graph updated after the doc edits.

## Result

The Notes tree shows muted 12px Lucide icons for folders (open while expanded), notes,
drawings and every other non-hidden, non-ignored vault file; all row labels share one
inset. Unsupported files keep their extension, get a type icon with a generic `file`
fallback, and open a persisted tab whose body says `This file type is not supported
yet.`. Notes, drawings, index, links and sync still see only their own lists.
