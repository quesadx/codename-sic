# D-0006: Vault dependencies and atomic note writes

- Status: accepted
- Date: 2026-11-25
- Task: M1-002

## Context

`app-core` needs to list a vault with `.gitignore` semantics (`ignore`), hash note bytes
for race detection (`blake3`), and report typed errors (`thiserror`). Atomic writes must
leave either the old or the new file, never a truncated one, and must not leave temp
files behind on success.

## Decision

Add `ignore` 0.4, `blake3` 1 and `thiserror` 2 to `app-core`, plus `tempfile` 3 for tests
only. All are permissively licensed and already named in the stack.

Listing uses `WalkBuilder` with `require_git(false)` so a vault's `.gitignore` applies
even when the vault is not a git checkout. Global git ignores and `.git/info/exclude`
are disabled so a user's machine config cannot hide notes. `.git`, `.obsidian` and
`target` are skipped explicitly; dotfiles elsewhere stay hidden, matching Obsidian.

Atomic write creates an exclusive temp file in the note's own directory with
`OpenOptions::create_new` (no `tempfile` runtime dependency), copies an existing file's
permissions, syncs, then renames over the target. The temp name is dot-prefixed and ends
in `.tmp`, so the walker never lists it. `write_note` returns the `blake3` hash of the
written bytes; callers compare it with a prior `read_note` hash to detect a concurrent
change.

Paths are exchanged as UTF-8 strings with `/` separators. Note names that are not valid
UTF-8 are omitted from listings.

## Consequences

Listing is deterministic and independent of the developer's global git config. Writes
require the note's parent directory to exist; creating folders (and conflict copies) is
left to the tasks that need them. Revisit the hash crate only if `blake3`'s C/assembly
build becomes a problem on a target platform.
