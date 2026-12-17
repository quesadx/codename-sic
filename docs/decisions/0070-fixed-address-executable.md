# D-0070: Link the desktop binary at a fixed address

- Status: proposed (needs the user's sign-off before it reaches `main`)
- Date: 2026-12-17
- Task: M53-001

## Context

A position-independent executable (PIE) is patched by the loader at every start: each
pointer in `.data.rel.ro` (vtables, `&str` constants, trait-object tables) is rewritten, so
each of those pages becomes private memory. For the ksic binary that is 3.7 MB of the
14.2 MB idle `RssAnon` (`/proc/<pid>/smaps`, the read-only-after-relocation mapping of
`app-ui`). [RAM.md Run 2](../RAM.md) rejected a non-PIE build because it gives up ASLR for
the main image of an app that parses untrusted files.

## Decision

`app-ui/build.rs` links the desktop binary with `-no-pie` on Linux (`gnu`). Full RELRO
(`-z relro -z now`) stays, so the relocated tables are still read-only after start-up.
`KSIC_PIE=1` at build time restores the PIE link for a hardened package.

## Consequences

- Idle `RssAnon` 14.2 -> 10.7 MB (-3.5 MB, -25%), alternating runs on one host. The same
  relocations disappear from start-up work.
- The executable's own code and data sit at a fixed address. Libraries, the heap, the
  stack and the mmap area are still randomised, so an attacker needs one address leak for
  the main image instead of none. A memory-corruption bug in a parser is the exposure;
  ksic has no network listener and `unsafe` is forbidden in its crates.
- Rejected: `-C relocation-model=static` for every crate (same saving, rebuilds the whole
  tree and breaks proc-macro hosts without `--target`); `RELR` packed relocations (smaller
  file, same dirtied pages); a prelinked image (not portable).
- Reverting is one build variable, so a distribution that requires PIE can keep it at the
  cost of 3.5 MB.
