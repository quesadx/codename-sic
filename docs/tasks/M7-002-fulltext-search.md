---
id: M7-002
title: Full-text search pane
phase: M7
status: done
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

- [x] `ctrl-shift-f` opens a usable search surface and escape restores the previous
      focus without editing a note.
- [x] Typing finds title and body matches with snippets; the list cannot be displaced
      by an older query result.
- [x] Enter opens the hit through the existing dirty-buffer rule and puts the caret on
      the first match; nothing is written to disk by searching.
- [x] A missing/stale index is rebuilt off the UI thread; "Reload notes" refreshes it.
- [x] `./scripts/check.sh` passes.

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
- 2026-12-07 agent: renamed the shell's `sync_index` to `index_path`; search now opens
  and rescans it off the UI thread (and "Reload notes" rescans again). Added the
  debounced `PaletteMode::Search` with a generation guard, title/path/snippet rows,
  hit-count status, and enter-through-`select` with a caret on the first
  case-insensitive match. Added six app-ui tests and moved the command list index for
  "Search notes" (command #1). `cargo test -p app-ui` 90 passed; `./scripts/check.sh`
  green.
- 2026-12-07 agent: desktop evidence on X11/Xwayland. Query `needle` showed `Alpha` /
  `alpha.md` / `the [needle] sits here in the alpha note` and `1 match`; enter opened
  `alpha.md` with the caret before `needle`; with a dirty buffer the switch was refused
  ("Unsaved changes: save before switching.") and the buffer survived. The note bytes
  on disk were unchanged by search.

## Result

Done. Full-text search reuses the persistent vault index (the former `sync_index`):
opening search and "Reload notes" run `app_runtime::rescan` off the UI thread, typing
runs `Index::search(query, 50)` after a 120 ms debounce with a generation guard, and
enter follows `Shell::select` (dirty-buffer refusal included) before placing the caret
at the first case-insensitive occurrence of the query. Rows show title, path and the
`[...]` snippet; the status line shows the hit count or "No matches". The palette
command "Search notes" and a configurable `search::OpenSearch` action use the same path.
Follow-ups moved from `ctrl-shift-f` to `ctrl-shift-r` to free the search key (D-0029).

Verification: `nix develop -c cargo test -p app-ui` (90 passed, six new search tests
covering body/title hits and snippets, missing-index rebuild, reload refresh, caret and
unchanged bytes, empty query, no matches, dirty refusal, stale-result guard);
`nix develop -c ./scripts/check.sh` green.

Known cosmetic follow-up: the Command palette's search icon logs "renders blank" because
the app does not install `gpui_kit::assets::Assets`; it does not affect search behavior.
