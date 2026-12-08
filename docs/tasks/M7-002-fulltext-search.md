---
id: M7-002
title: Full-text search pane
phase: M7
status: doing
depends_on: []
branch: task/M7-002-fulltext-search
---

## Goal

A keyboard-first full-text search over the vault index: `ctrl-shift-f`, type, see the
matching notes and snippets, press enter to open a note at its first match. No regex,
replace or saved searches.

## Context

- `app-core::Index::search(query, limit)` already returns `SearchHit { path, title,
  snippet }` from the FTS5 and trigram tables; `Index::open`/`rescan` maintain the
  per-vault index at `AppPaths::index_path(vault)`.
- `app-ui` currently rebuilds a throwaway in-memory index for tasks and projects and
  keeps only the sync-state index path (`sync_index`). Search and M7-003 need one shared
  persistent index instead.
- The palette, `Shell::select`, dirty-buffer refusal and background `load_id` patterns
  are the model to reuse. `TextareaState::set_cursor_position` can place the caret at
  the first match after a note loads.

## Scope

In:

- Rename the shell's `sync_index` path to a general `index_path` and use it for search
  as well as sync. On search open, `Index::open` + `app_runtime::rescan` run off the UI
  thread; a missing or empty index is built in the same step. The existing "Reload
  notes" action re-runs the rescan.
- A search mode in the shell/palette: `ctrl-shift-f` opens it, typing runs
  `Index::search(query, 50)` off the UI thread with a short debounce and a generation
  guard, up/down moves the selection, enter opens, escape closes. Empty query clears
  results.
- Results show the note path, title and the `[...]` snippet; a status line shows the
  hit count or "No matches".
- Opening a hit runs the normal selection path (dirty-buffer refusal) and moves the
  caret to the first case-insensitive occurrence of the query in the opened buffer.
- A palette command "Search notes" with the same action and a configurable keymap entry.
- Tests: an index-backed query returns a hit and snippet; enter opens the note and
  places the caret; empty query; no matches; missing index is rebuilt; a dirty buffer
  refuses the switch; a stale background result cannot replace a newer query.

Out:

- Regex, case/whole-word toggles, replace, saved searches, cross-vault search.
- Search-result highlighting beyond the initial caret position or editor scroll.
- Fuzzy ranking changes to the FTS query; `Index::search` stays as it is.

## Acceptance criteria

- [ ] `ctrl-shift-f` opens a usable search surface and escape restores the previous
      focus without editing a note.
- [ ] Typing finds title and body matches with snippets; the list cannot be displaced
      by an older query result.
- [ ] Enter opens the hit through the existing dirty-buffer rule and puts the caret on
      the first match; nothing is written to disk by searching.
- [ ] A missing/stale index is rebuilt off the UI thread; "Reload notes" refreshes it.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo test -p app-core
SIC_CONFIG_DIR=/tmp/opencode/sic-m7-002-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m7-002-vault
nix develop -c ./scripts/check.sh
```

Record the query, result snippet, opened note/caret and the dirty-refusal evidence.

## Log

- 2026-12-07 agent: cut as the editor-v1 search task after M6 closed.
- 2026-12-07 agent: started. `ctrl-shift-f` was the follow-up refresh default, so
  follow-ups moves to `ctrl-shift-r` (D-0029 updated); search takes `ctrl-shift-f`.

## Result

TBD.
