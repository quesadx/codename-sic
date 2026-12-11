---
id: M13-001
title: Rewrite note links on rename and move
phase: M13
status: done
depends_on: []
branch: task/M13-001-rename-rewrites-links
---

## Goal

Renaming or moving a note or folder keeps the vault's links working: every `[[wikilink]]`
and local Markdown link that resolved to the old path is rewritten to the new one, with
aliases, headings, blocks, embeds and relative paths preserved.

## Context

- `app-core::index::Resolver` already owns link resolution: case-insensitive vault path
  or file stem, `#heading`/`^block` stripped from wikilinks, Markdown destinations
  resolved relative to the source note and `/` treated as the vault root.
- `app-core::markdown::parse` reports wikilinks and Markdown links with byte ranges, so a
  rewrite can splice only the target text and keep every other byte.
- `app-ui::shell::tree::{rename_entry,move_entry}` call `Vault::rename`, remap tabs and
  reload the tree. They currently leave links untouched (D-0040 records that limit).
- The index is derived; the rewrite must work from the vault file list and note bytes,
  not from a possibly stale SQLite database.

## Scope

In:

- `Resolver::rewrite_links`: rewrite wikilinks and local Markdown links that resolve to
  a renamed path, keeping alias/heading/block suffixes, `.md` style, root-absolute
  Markdown links and relative Markdown links relative to the source note's new folder.
- Rename and move of a note or folder in the Notes tree: refuse before touching disk
  when an affected note has an unsaved tab; after the rename write the rewritten notes,
  update matching clean tabs and show one notice. Failures are reported, never silent.
- Tests for notes, folders, aliases/headings/embeds, relative Markdown links, ambiguous
  stems, dirty refusal and tab refresh.
- Decision record D-0042; update the stale "no rewrite" lines.

Out:

- Calendar event `X-SIC-LINK` paths; stale event links stay recoverable as D-0040 says.
- Link rewriting from external editors or the file watcher.
- Markdown reference-style definitions, images and non-UTF-8 notes.

## Acceptance criteria

- [x] Renaming a note rewrites `[[old]]`, `[[old|alias]]`, `[[old#H]]`, `![[old]]`,
      `[text](old.md)` and `[text](/old.md)` in every vault note; unrelated links and
      non-note text stay byte-identical.
- [x] Renaming a folder rewrites path links to notes under it, leaves bare-stem links
      that still resolve, and keeps relative Markdown links relative to moved notes.
- [x] Moving a note or folder rewrites the same links.
- [x] An affected note with unsaved changes refuses the rename/move before any file is
      written, with a save-first message.
- [x] A clean open tab for a rewritten note shows the new text; the tree, tabs and
      notice match the new path.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core rewrite_links
nix develop -c cargo test -p app-ui rename
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: cut from the user request; note and folder rename plus move share
  one rewrite pass.
- 2026-12-10 agent: implemented `Resolver::rewrite_links` on `app-core`; it parses the
  note once, splices only the link target, keeps alias/heading/block/embed/extension
  style, re-bases relative Markdown links after a move, and keeps a bare wikilink only
  while the new stem still resolves to the same note. `rename_entry` and `move_entry`
  share `retarget_entry`, which rewrites before the filesystem change, refuses affected
  dirty buffers, writes each changed note atomically, updates clean open tabs and shows
  one notice (a danger notice when a link write failed).
- 2026-12-10 verification: `cargo test -p app-core rewrite_links` 2/2;
  `cargo test -p app-ui rename` 5/5 plus `move_rewrites_links_to_the_new_path`;
  `./scripts/check.sh` green. X11 on `/tmp/opencode/sic-m13-vault` with
  `SIC_CONFIG_DIR=/tmp/opencode/sic-m13-config`: renaming `alpha.md` to `renamed.md`
  from File > Rename note updated `folder/beta.md` from `[[alpha]]`/`[link](../alpha.md)`
  to `[[renamed]]`/`[link](../renamed.md)` and `gamma.md` from `[[alpha|the alpha]]` to
  `[[renamed|the alpha]]`, with the tab, tree and toast following. Right-clicking the
  `folder` row and renaming it to `archive` moved the notes and kept `beta.md`'s
  `../renamed.md` correct. Screenshots: `/tmp/opencode/sic-m13-before.png`,
  `sic-m13-rename-prompt.png`, `sic-m13-after.png`, `sic-m13-folder-menu.png`,
  `sic-m13-folder-after.png`.

## Result

Done. A rename or move of a note or folder now rewrites every vault `[[wikilink]]` and
local Markdown link that resolved to an old path. The rewrite is file-based, preserves
the link's alias/heading/block, embed, `.md` style and relative/root form, re-bases
relative links in moved notes, and refuses before touching disk when an affected note has
unsaved edits. Clean open tabs receive the new text; the tree, tab path and one toast
follow the change. Event `X-SIC-LINK` paths remain stale per D-0040; parser shapes it
cannot locate byte-for-byte (reference definitions, escaped or angle-bracket
destinations) are left untouched. Decision: D-0042.

Known limit: the pass reads and parses every note on the UI thread; the shortcut comment
in `tree.rs` names the upgrade condition.
