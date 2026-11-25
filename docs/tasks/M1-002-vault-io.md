---
id: M1-002
title: Vault discovery and safe note I/O
phase: M1
status: doing
depends_on: [M1-001]
branch: task/M1-002-vault-io
---

## Goal

`app-core` can open a vault folder, list its Markdown notes while respecting ignore
rules, read a note exactly, and write it atomically without ever escaping the vault or
clobbering a concurrent change.

## Context

- Stack §1 rule 1 (files are truth), §5 (vault, ignore), §14 risk 16 (synced folders).
- `.obsidian/` and `.git/` are preserved but ignored for listing.

## Scope

In:

- `Vault` type: open an existing folder, create a folder, canonical root path.
- Note listing: `.md` files, skip `.git`, `.obsidian`, `target`, and `.gitignore`
  matches via the `ignore` crate; stable relative paths.
- Read note as bytes/UTF-8 with a clear error for invalid UTF-8.
- Atomic write: same-directory temp file, flush/sync, rename; keep a content hash
  result so callers can detect races.
- Path safety: reject `..`, absolute paths and symlink escapes for note operations.
- Tests with `tempfile`, a fixture vault and a `.gitignore`; byte-exact round-trip.

Out:

- Indexing, parsing, editor state, file watching, conflict copies (M1-005/M2).
- Creating `.obsidian/` or modifying user config.

## Acceptance criteria

- [x] A fixture vault lists only the expected notes and ignores the configured paths.
- [x] Read/write round-trips bytes exactly, including CRLF and no trailing newline.
- [x] A write leaves no temp file behind and preserves the existing file mode.
- [x] Traversal attempts fail with a typed error; the vault root is never modified
      outside it.
- [x] Tests cover a missing vault, a file instead of a directory, invalid UTF-8 and a
      permission-denied write (where the platform allows the setup).
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core --test vault
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.
- 2026-11-25 agent: started; branch `task/M1-002-vault-io` from main.
- 2026-11-25 agent: added `app-core/src/vault.rs` with `Vault::open`/`create`,
  `list_notes`, `read_note` and `write_note`. Listing uses `ignore` with
  `require_git(false)` and no global git ignores, skips `.git`, `.obsidian` and `target`,
  and returns sorted `/`-separated relative paths. Paths are validated by component
  (no absolute, no `..`) and then canonicalized so symlinks escaping the root are
  rejected. Writes use an exclusive dot-prefixed temp file in the note's directory,
  copy an existing mode, sync, rename, and return the written content hash. Dependencies
  and limits recorded in D-0006.
- 2026-11-25 agent: 12 integration tests in `app-core/tests/vault.rs` cover the fixture
  vault, CRLF/no-final-newline round trip, temp-file cleanup, mode preservation,
  traversal, symlink escapes, missing vault, file-as-vault, invalid UTF-8 and
  permission-denied writes. `cargo test -p app-core --test vault` passes 12/12.
- 2026-11-25 agent: full `./scripts/check.sh` green (fmt, clippy, nextest, doctests,
  machete, deny, audit warnings, board, dependency policy).

## Result

`app-core` now owns vault discovery and safe note I/O. `Vault` canonicalizes its root,
lists Markdown notes deterministically while honoring `.gitignore`, reads exact UTF-8
bytes with a content hash, and replaces notes atomically without leaving temp files or
losing the file mode. Traversal and symlink escapes are typed errors.

Follow-ups: M1-003 consumes `read_note`; M1-004 stores the returned hash. Writing into a
missing subdirectory and conflict copies are deliberately out of scope (M1-005/M2).

