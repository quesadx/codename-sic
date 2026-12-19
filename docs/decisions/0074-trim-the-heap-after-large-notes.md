# D-0074: Give freed heap back to the OS after a large note

- Status: proposed (needs the user's sign-off: it adds one `unsafe` call)
- Date: 2026-12-19
- Task: M61-009

## Context

After a large note is open and closed, `RssAnon` stays high: a 1 MB note with unique lines leaves
+35 MB (+86 MB before M61-009's first-frame work, [RAM.md](../RAM.md) Run 17), and heaptrack shows
nothing live at exit, so it is freed memory that glibc keeps in its free lists (fragmented small
blocks; only the top of the heap is ever trimmed). The goal row is "within 0.3 MB of idle after
closing any surface". Safe Rust and glibc tunables cannot do it: static `trim_threshold` /
`top_pad` returned most of it (+10.5 -> +3.5 MB after close) but made a 1 MB keystroke 65% slower,
because every frame's 14 MB of per-row vectors then mmap and fault (RAM.md Run 17, rejected).
`malloc_trim(0)` walks every arena and `madvise`s the free pages away; `AGENTS.md` forbids `unsafe`
in our crates, and no crate in the tree wraps it safely (`libc` only declares it).

Measured with an out-of-tree `LD_PRELOAD` shim that calls `malloc_trim(0)` every 20 ms (nothing in
the repository): a closed 1 MB unique-lines note left +35.2 MB without it and **+0 MB** with it;
the open peak is unchanged (it is live while open).

## Decision

Add one tiny crate, `app-trim`, the only place in the workspace with `unsafe`:

- `pub fn trim()` calls `libc::malloc_trim(0)` on `cfg(all(target_os = "linux", target_env = "gnu"))`
  and is a no-op elsewhere (musl, macOS, Windows, wasm). One `unsafe` block, a `// SAFETY:` line
  (the call takes no pointers and has no preconditions), `#![deny(unsafe_op_in_unsafe_fn)]`, a test
  that it returns.
- `app-ui` calls it once after a tab holding a note over 256 KB closes, after the frames that
  release its layouts (about 100 ms later, on the UI thread's idle). Not on a timer, not while
  typing, and not after the first frame: the shim's 20 ms trim did not lower the open note's own
  figure (+45.2 against +44.4 MB), only what stays after closing. A trim of a 100 MB heap should
  cost a few milliseconds; to be measured before acceptance.
- `scripts/check.sh` keeps `unsafe` out of every other crate (a grep for `unsafe` outside
  `app-trim` and the vendored directories).

## Consequences

- Closing a large note returns its memory (measured +35 -> +0 MB with the shim; to be re-measured
  with the real call before this is accepted).
- One exception to "unsafe is forbidden in our crates", scoped to one function that cannot violate
  memory safety. `libc` is already in the tree through other crates, so no new dependency
  version; the direct dependency is new.
- Alternatives rejected: the glibc tunables (speed, above); a different global allocator
  (mimalloc and jemalloc decommit on their own, but that is a dependency and a stack change for
  every allocation in the app); a helper process for large notes (a second process per tab).
- Revisit when the dense per-frame vectors go (M61-017): with fewer large per-frame allocations the
  tunables may become free, and this decision can be dropped.
