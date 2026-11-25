# D-0008: SQLite index, migrations and FTS5

- Status: accepted (user sign-off for the rusqlite version bump, 2026-11-25)
- Date: 2026-11-25
- Task: M1-004

## Context

`app-core` needs a derived index for links, backlinks, tags and full-text search.
Files remain the source of truth: the database can be deleted at any time and rebuilt
from a vault. Stack §5 names `rusqlite` `0.40.1` with bundled SQLite and FTS5, and
`rusqlite_migration` `2.6.0`.

`rusqlite` `0.40.x` resolves `libsqlite3-sys` `0.38.2`, which bundles SQLite `3.53.2`.
That version is affected by `RUSTSEC-2026-0459` / CVE-2026-119375 (uninitialized
page-cache memory when opening a database with a mismatched sibling `-wal`). The
advisory marks `rusqlite` `0.41` / `libsqlite3-sys` `0.39.0` (SQLite `3.54.0`) as the
fix. Vulnerability advisories fail `cargo deny`, so the stack pin cannot pass the
quality gate.

## Decision

Add these to `app-core`:

- `rusqlite` `0.41.1` instead of the stack's `0.40.1`, with
  `default-features = false` and `bundled`, so the workspace builds the shipped
  SQLite `3.54.1` with FTS5 and needs no system library. The default wasm fallback and
  `cache` features are not needed. The API used here is unchanged between 0.40 and
  0.41.
- `rusqlite_migration` `2.7.0` instead of `2.6.0`, the release that supports
  `rusqlite` `0.41`. One `M::up` migration for schema version 1. Reopening an index at
  the current version is a no-op.

This is the smallest upgrade that clears the advisory without ignoring it; the tests
and `cargo deny check advisories` pass on these versions.

`app-runtime` gains a direct `blake3` dependency (already in the tree through
`app-core`) so `AppPaths::index_path` can name one index per canonical vault root:
`<data>/index-<blake3-hex>.sqlite3`. Deleting that file only loses cache.

The schema is `notes`, `headings`, `links`, `tags` and `frontmatter`, plus two FTS5
tables. Markdown links and wikilinks share the `links` table with a `kind` discriminator
instead of separate tables; both carry raw target, optional display text, source range
and a precomputed `resolved_path`. Resolution strips `#fragment`/`^block` from wikilinks,
resolves Markdown destinations relative to the source note (or the vault root for `/`),
drops external URL schemes, and matches paths or file stems case-insensitively. Backlink
queries are then a plain lookup on `resolved_path`.

Search uses `notes_fts` with `unicode61 remove_diacritics 2` for word matches and
`notes_fts_trigram` for substrings inside identifiers. Both are regular contentful FTS5
tables: bodies are duplicated only inside the search index, and contentful storage is
required for `snippet()` and `bm25()` (contentless tables return `NULL` snippets).
Results are unicode61 hits ranked by `bm25`, then trigram-only hits; snippets are bounded
to 32 tokens. User terms are quoted and joined with `AND` so FTS syntax characters in a
query cannot raise errors.

`rebuild` reads `Vault::list_notes` (already sorted), inserts rows in that order inside
one transaction, and commits only after every note is indexed. A read or UTF-8 error
rolls the whole rebuild back. Invalid YAML loses only that note's frontmatter rows; the
body is still indexed. Ids follow path order, so dumps and FTS rowids are reproducible.
Frontmatter tags lose a leading `#` before indexing, matching body tags.

## Consequences

The index is fully disposable and deterministic. Incremental updates, watching and
query-time ranking beyond BM25 are later tasks. Link resolution deliberately ignores
URL-encoded paths, backslashes and ambiguous duplicate file stems (first sorted path
wins); upgrade when vaults hit those cases. `title` lookup uses SQLite `NOCASE`, which is
ASCII-only. Revisit the SQLite pin only in a dedicated upgrade task.
