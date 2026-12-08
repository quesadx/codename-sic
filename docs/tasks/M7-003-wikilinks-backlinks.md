---
id: M7-003
title: Wikilink navigation and backlinks
phase: M7
status: doing
depends_on: [M7-002]
branch: task/M7-003-wikilinks-backlinks
---

## Goal

Make Obsidian wikilinks useful in the editor: `ctrl-enter` opens or creates the
`[[target]]` under the cursor, and a compact Links pane shows the open note's backlinks.

## Context

- `app-core::markdown` already parses wikilinks (target, alias, byte ranges) and
  `Index` stores resolved links, exposes `outgoing(path)` and `backlinks(path)`, and
  resolves names case-insensitively.
- M7-002 adds the shared persistent index and rescan path in `app-ui`; reuse it.
- The editor is a `TextareaState`; `cursor()` and `value()` expose the caret and the
  live buffer. Saving and note switching already have atomic and dirty-buffer rules.

## Scope

In:

- A `note::OpenLink` action (`ctrl-enter`) in the editor: take the caret offset, find
  the enclosing `[[...]]` in the live buffer (aliases, `#heading` and `^block` open the
  note part only), and open the target through the normal selection path. A target that
  does not exist is created as an empty note without overwriting anything; a dirty
  buffer keeps the existing "save before switching" refusal.
- A fifth sidebar pane, `Links`, showing `Index::backlinks(open note)` as path rows;
  up/down + enter or click opens a backlink. Empty state "No backlinks"; index failure
  shows a clear notice and leaves editing usable.
- Refresh the pane when the open note changes, after save and on "Reload notes"; keep
  it off the UI thread with the existing generation-guard pattern.
- Tests: link under the caret opens an existing note; a missing target is created once;
  an alias and a heading suffix open the same note; caret outside any link shows a
  notice; a dirty note refuses the switch; backlinks list and click-through work;
  empty and index-error states render.

Out:

- Graph view, embeds/transclusion, hover previews, link autocomplete.
- Renaming or moving files when a link changes; heading/block-level navigation.
- Markdown-link (`[text](path)`) navigation and external URL handling.

## Acceptance criteria

- [ ] With the caret inside `[[target]]`, `ctrl-enter` opens the existing target; with
      no target note, it creates one and opens it without touching other files.
- [ ] Aliases and `#heading`/`^block` suffixes resolve to the note path; a caret outside
      a link produces a clear notice.
- [ ] The Links pane lists backlinks for the open note and opens one on enter/click;
      it refreshes after save/reload and never blocks editing.
- [ ] A dirty buffer is never switched or overwritten by link navigation.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core
nix develop -c cargo test -p app-ui
SIC_CONFIG_DIR=/tmp/opencode/sic-m7-003-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m7-003-vault
nix develop -c ./scripts/check.sh
```

Record the link target, created note bytes, backlink list and dirty-refusal evidence.

## Log

- 2026-12-07 agent: cut as the editor-v1 link task after M6 closed.

## Result

TBD.
