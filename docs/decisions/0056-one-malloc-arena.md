# D-0056: One glibc malloc arena for the packaged app

- Status: accepted (requested by the user, 2026-12-14)
- Date: 2026-12-14
- Task: M32-002

## Context

Measured in `RAM.md` Run 2: background loads (the task list, index rescans, search) run on
GPUI's worker threads, and glibc gives each thread its own malloc arena. Each arena kept a
peak-sized copy of whatever ran on it, so private memory crept while you switched views:
27 MB → 52-60 MB after six Tasks ↔ Home switches on a 5,000-note vault, with
`malloc_trim` showing the growth was freed memory, not live data. Setting the limit from
inside the app needs `mallopt` (`unsafe`, forbidden in our crates), and glibc reads
`MALLOC_ARENA_MAX` before `main`.

## Decision

The Nix wrapper sets `MALLOC_ARENA_MAX=1` with `--set-default`, so a user's own value
wins. `nix run`, `nix profile` and `scripts/install.sh` all launch through it.

## Consequences

- Same scenario: 32-33 MB instead of 52-60 MB; idle and first render unchanged (about
  170 ms either way). Background loads share one arena lock: process CPU over the
  scenario measured 333-367 ticks against 310-331, inside the run-to-run spread; frames are
  not affected. `MALLOC_ARENA_MAX=2` measured 36-37 MB with the same CPU.
- A binary started without the wrapper (`cargo run`, a hand-copied binary) keeps glibc's
  default. macOS and Windows do not use glibc and are unaffected.
- Revisit if a measured frame or load regression points at malloc contention.
