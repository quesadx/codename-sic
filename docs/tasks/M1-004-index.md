---
id: M1-004
title: SQLite index and FTS5
phase: M1
status: done
depends_on: [M1-003]
branch: task/M1-004-index
---

## Goal

A rebuildable SQLite index of notes, headings, links, wikilinks, tags and FTS5 content,
with migrations and a deterministic full rebuild. Deleting the database loses no data.

## Context

- Stack §1 rule 1, §5 (rusqlite bundled, FTS5 unicode61/trigram), §14 risk 13.
- Index lives under the app data directory in `app-runtime`; tests use temp DBs.

## Scope

In:

- `app-index` or `app-core` index module: connection setup, WAL, migrations via
  `rusqlite_migration`.
- Schema for notes (path, blake3, mtime, size), headings, links, wikilinks, tags,
  frontmatter, plus FTS5 tables with unicode61 and trigram tokenizers.
- Full rebuild from a vault: deterministic row contents, transaction per batch.
- Query API: exact path, title, tag, outgoing/backlinks, FTS search with snippets.
- Tests: rebuild twice produces identical dumps; search finds code identifiers and
  substrings; deleted notes disappear.

Out:

- Incremental updates and watching (M1-005), ranking beyond FTS, UI.
- Storing note bodies outside the search index.

## Acceptance criteria

- [x] Migrations run on an empty file and on an existing index version.
- [x] Full rebuild of the fixture vault is deterministic and transactional.
- [x] FTS5 unicode61 and trigram queries return expected notes; snippets are bounded.
- [x] Backlinks and tag queries agree with the parser output.
- [x] Deleting the DB and rebuilding yields the same index contents.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core index
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.
- 2026-11-25 agent: started; branch `task/M1-004-index` from main.
- 2026-11-25 agent: added `app-core/src/index.rs` with one `rusqlite_migration`
  migration, the notes/headings/links/tags/frontmatter schema, two FTS5 tables
  (unicode61 and trigram), deterministic full rebuild in one transaction, and path,
  title, tag, outgoing/backlinks and search queries. `AppPaths::index_path` names one
  index per canonical vault under the data directory. Design in D-0008.
- 2026-11-25 agent: stack §5 named rusqlite 0.40.1, whose bundled SQLite 3.53.2 fails
  `cargo deny` on RUSTSEC-2026-0459 (CVE-2026-119375). With user sign-off, moved to
  rusqlite 0.41.1 + rusqlite_migration 2.7.0 (bundled SQLite 3.54.1); recorded in
  D-0008.
- 2026-11-25 agent: `cargo test -p app-core index` passes 6/6 (migrations, deterministic
  rebuild across deletion, parser-agreeing tags/backlinks, word/identifier/substring
  search with bounded snippets, deleted notes, rollback on an unreadable note).
  `./scripts/check.sh` is green.

## Result

`app-core` now builds a disposable SQLite index from a vault. `Index::open` runs
`rusqlite_migration` on empty and existing files; `rebuild` re-reads every listed note
in sorted path order, parses frontmatter and Markdown facts, and commits the whole
vault in one transaction, so a read error leaves the previous index intact. Bodies live
only in two contentful FTS5 tables so `snippet()` and `bm25()` work: unicode61 first,
then trigram matches for substrings inside identifiers. Queries cover exact path,
case-insensitive title, tags (frontmatter and body, with or without `#`), outgoing
Markdown/wiki links with pre-resolved targets, and backlinks. Deleting the DB and
rebuilding produces an identical dump; row ids follow sorted paths.

Follow-ups: M1-005 reuses `rebuild` as the rescan fallback before adding incremental
updates and watching; M1-006 opens the index through `AppPaths::index_path` from the
CLI.
