---
id: M13-001
title: Rewrite note links on rename and move
phase: M13
status: doing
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

- [ ] Renaming a note rewrites `[[old]]`, `[[old|alias]]`, `[[old#H]]`, `![[old]]`,
      `[text](old.md)` and `[text](/old.md)` in every vault note; unrelated links and
      non-note text stay byte-identical.
- [ ] Renaming a folder rewrites path links to notes under it, leaves bare-stem links
      that still resolve, and keeps relative Markdown links relative to moved notes.
- [ ] Moving a note or folder rewrites the same links.
- [ ] An affected note with unsaved changes refuses the rename/move before any file is
      written, with a save-first message.
- [ ] A clean open tab for a rewritten note shows the new text; the tree, tabs and
      notice match the new path.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core rewrite_links
nix develop -c cargo test -p app-ui rename
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: cut from the user request; note and folder rename plus move share
  one rewrite pass.

## Result
