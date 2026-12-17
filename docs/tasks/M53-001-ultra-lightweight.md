---
id: M53-001
title: Ultra-lightweight pass, single-digit idle memory and near-zero idle wake-ups
phase: M53
status: done
depends_on: [M52-004]
branch: task/M53-001-ultra-lightweight
---

## Goal

Take idle private memory (`RssAnon`) below 10 MB and idle wake-ups to the floor the
dependencies allow, by deleting work and relocation cost rather than adding code.

## Scope

In: link mode of the desktop binary, `vendor/wgpu-hal` batch size, the vault-watcher wake path,
the debouncer tick, measurements and docs. Candidates needing sign-off (a vendored
`gpui-pre-linux`) are written up as proposals, not merged.
Out: new dependencies, changes to pinned versions, anything in the GPU driver stack.

## Acceptance

- [x] Idle `RssAnon` measured before and after with the same method (A/B, alternating runs): 13,204 -> 9,812 KiB, fat LTO, 5 runs each.
- [x] Idle wake-ups measured before and after (context switches per second by thread): 32.6 -> 6.0 a second.
- [x] New logic (wake channel, re-exec plan) has tests; `scripts/check.sh` green.
- [x] RAM.md and PERFORMANCE.md updated append-only; README table updated (headline moved).
- [x] Non-PIE link recorded in a `proposed` ADR (D-0070; it reverses a rejection in RAM.md Run 2); the worker cap in D-0071.

## Log

- 2026-12-17: started on branch `task/M53-001-ultra-lightweight`; not merged to `main`.
- 2026-12-17: the first measurements ran against the host's own display because the sway socket path
  was over 108 bytes; the harness now uses a short `XDG_RUNTIME_DIR` and unsets `DISPLAY`.
- 2026-12-17: `VK_ICD_FILENAMES` set in the shell skips the Vulkan pin and reads +1 MB; the harness
  unsets it. A build naming `-p app-ui -p app-cli` unifies features and starts a 12-thread tokio
  runtime, so the LTO builds name `-p app-ui` alone.
- 2026-12-17: an LTO build kept a stale `app-runtime` (the debouncer still ticked every 125 ms)
  until its sources were touched; confirmed with `strace -e clock_nanosleep` before trusting a number.
- 2026-12-17: tried and rejected with numbers in RAM.md Run 14: `tcache_count=0`, fixed mmap/trim
  thresholds, jiff features, SQLite cache bulk, dropping the D-Bus listeners.

## Result

Idle `RssAnon` 13.2 -> 9.8 MB (-26%), total resident 89.4 -> 83.5 MB, threads 29 -> 21, idle
wake-ups 32.6 -> 6.0 a second (-82%), first render 63 -> 58 ms, stripped binary -3.1 MB. Method and
every number: RAM.md Run 14, PERFORMANCE.md Run 14.

Changes: `app-ui/build.rs` (fixed-address link, -3.4 MB), `vendor/wgpu-hal` (batch of 1, -0.09 MB),
`app-ui/src/wake.rs` and `Shell::start_watch` (channel instead of a 250 ms poll),
`app-runtime/src/watch.rs` (debouncer tick), `vendor/gpui-pre-linux` (4 workers, -0.36 MB),
`app-ui/src/vulkan_pin.rs` (glibc tcache tunables on the existing re-exec, -0.21 MB).

Needs the user before merging to `main`: D-0070 (gives up ASLR of the main image; `KSIC_PIE=1`
keeps a PIE build) and D-0071 (new vendored crate; a burst of many PDF pages at four workers was not
measured). Dropping either is one commit.

Follow-ups: the AT-SPI and power-mode D-Bus listeners cost about 0.4 MB and 4 wake-ups a second
(product features, left alone); lazy `ksic-reminders` thread and a synchronous log writer would each
save about 0.05-0.1 MB; a tiny-zoom PDF burst probe at 4 against 12 workers.
