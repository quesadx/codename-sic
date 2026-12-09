---
id: M8-008
title: Open-path and index performance
phase: M8
status: done
depends_on: [M8-001]
branch: task/M8-008-open-path-perf
---

## Goal

Open a vault and open a note with less work, and stop a rescan from reading every
note. Measured on a 5,000-note, 20 MB vault. No behaviour change for a user, no
schema change, no new feature.

## Context

- The user asked for a full polishing pass with maximum speed when opening files.
  This task owns the measured open path; the rest of that pass is the findings list
  in the Result.
- The open path was: two directory walks per vault open (`list_notes` +
  `list_folders`), one stat per note read on top of the read itself, a full
  read-and-hash of every note on each rescan, and one SQL parse per indexed row.
- `rescan` runs on every save and before a search (`editor.rs`, `palette.rs`), so
  its cost was paid while the user was typing.

## Scope

In:

- `Vault::list_entries` lists notes and folders in one walk; `list_notes` and
  `list_folders` are thin filters over it. `open_vault` and `reload_tree` use it.
- `Vault::read_note_with_metadata` reads bytes and metadata from one open file;
  `read_note` delegates to it.
- `Index::apply` skips a note whose size and mtime still match the indexed row, and
  `Index::sync_paths` (watcher events) forces the read instead.
- Index statements run through rusqlite's statement cache (`cache` feature), so a
  rebuild parses each SQL string once instead of once per row.
- The sidebar's selected-note lookup is a binary search over the sorted note list.
- A note only renders its Markdown preview when the tab is in reading mode.

Out:

- Schema, search design, virtualized tree, dirty-state semantics (see Result).

## Acceptance criteria

- [x] A vault open walks the tree once.
- [x] A note read costs one open, not one open plus one stat.
- [x] A rescan of an unchanged vault reads no note bytes, and a watcher event still
      reads its path.
- [x] Rebuild and rescan are measurably faster on a 5,000-note vault.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

Timings: a throwaway release-mode example over `/tmp/sic-bench/vault` (5,000 notes,
50 folders, 20 MB, warm cache, best of three). The harness was deleted after use.

## Log

- 2026-12-08 agent: audited the open path, measured the baseline, made the changes
  above. Baseline: `list_notes` 9.3 ms + `list_folders` 5.2 ms, `rebuild` 2,772 ms,
  rescan 180 ms, 100 reads 2.1 ms. After: `list_entries` 9.1 ms, `rebuild`
  2,212 ms, rescan 42.8 ms, 100 reads 2.3 ms.
- 2026-12-08 agent: measured the split inside `rebuild`: reading, hashing and
  parsing the whole vault with no SQLite is 308 ms of the 2,212 ms. The remaining
  ~1.9 s is SQLite, mostly FTS5 indexing into two tables. Parallelising the parse
  phase could win at most ~250 ms there, so it was not done.
- 2026-12-08 agent: added a regression test that a rescan trusts mtime and size
  while `sync_paths` re-reads the same path, plus coverage for `list_entries` and
  `read_note_with_metadata`.

## Result

Landed on `main`. `cargo nextest run --workspace` and `./scripts/check.sh` are
green.

| Operation (5,000 notes, 20 MB) | Before | After |
|---|---|---|
| Vault open (walk) | 14.5 ms | 9.1 ms |
| Index rebuild | 2,772 ms | 2,212 ms |
| Rescan, nothing changed | 180 ms | 42.8 ms |
| Read one note | 21 µs | 23 µs |

Findings from the same pass, not fixed here, in priority order:

1. ~~**The vault tree rebuilds and renders every row every frame**~~ — fixed in
   `M8-009` (below). The tree is now flattened only when the note list, folding or
   zoom changes, and a virtual list renders just the rows in view.
2. **`NoteView::is_dirty` compares the whole buffer with the loaded text**
   (`app-ui/src/shell/mod.rs:765`). The tab strip and the status bar call it per tab
   per frame, so a 100 KB note pays a full-text compare at frame rate. A dirty flag fed
   by `InputEvent::Change` would fix it, but it changes undo-to-clean behaviour, which
   M8-002 owns; coordinate with that task. Modest win, cheap fix.
3. **`rebuild` is dominated by FTS5**, not by parsing (~1.9 s of 2.2 s). The trigram
   table doubles the write cost to buy substring search. Worth a product decision
   before optimising further.
4. **`Shell` is a 54-field god struct** (`app-ui/src/shell/mod.rs:353`) split across 24
   modules that all borrow `super::*`. Every pane reaches every other pane's state.
   Grouping per-pane state into sub-structs is the scalable move; it is a large,
   mechanical refactor with no user-visible outcome, so it should be its own task.
5. **`app-ui/src/shell/tests.rs` is 5,361 lines.** Splitting it per pane would make
   review and navigation easier.
6. **`Index::open` runs on every backlink query** (`app-ui/src/shell/sidebar.rs:46`),
   including the migration check, per note activation. Low cost today; keep one index
   handle on the shell if it ever shows.

Considered and deliberately not changed:

- `Vault::resolve` canonicalizes every path before a read or write (1–3 syscalls).
  That is the symlink-escape boundary; the cost is noise next to reading the file.
- Parallel indexing: see the 308 ms finding above.
