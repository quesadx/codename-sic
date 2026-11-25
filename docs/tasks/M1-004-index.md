---
id: M1-004
title: SQLite index and FTS5
phase: M1
status: doing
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

- [ ] Migrations run on an empty file and on an existing index version.
- [ ] Full rebuild of the fixture vault is deterministic and transactional.
- [ ] FTS5 unicode61 and trigram queries return expected notes; snippets are bounded.
- [ ] Backlinks and tag queries agree with the parser output.
- [ ] Deleting the DB and rebuilding yields the same index contents.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core index
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.

## Result
