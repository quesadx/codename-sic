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

- [ ] A fixture vault lists only the expected notes and ignores the configured paths.
- [ ] Read/write round-trips bytes exactly, including CRLF and no trailing newline.
- [ ] A write leaves no temp file behind and preserves the existing file mode.
- [ ] Traversal attempts fail with a typed error; the vault root is never modified
      outside it.
- [ ] Tests cover a missing vault, a file instead of a directory, invalid UTF-8 and a
      permission-denied write (where the platform allows the setup).
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-core vault
nix develop -c ./scripts/check.sh
```

## Log

- 2026-11-25 agent: task created at the M0/M1 boundary.

## Result
