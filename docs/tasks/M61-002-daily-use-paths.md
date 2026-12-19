---
id: M61-002
title: The daily-use paths: editor, vault index and search, tree, tabs and windows
phase: M61
status: todo
depends_on: [M59-001]
branch: ""
---

## Goal

Everything touched every minute of use: typing and Live Preview, opening and searching a vault, the sidebar tree, tabs, split panes and windows. ULTRA, not tuning (see AGENTS.md "Main focus"): each part below is measured before
and after and held to a budget.

## How to run this task

One session, parts in the order below. Each part is finished (measured, optimised or
ruled out with its numbers) before the next starts. A part that runs long is not a reason
to hold the merge: record where it stopped and file the rest as a new `todo` task. If a
budget cannot be met in the current stack, measure a prototype and write a `proposed` ADR
for the user's sign-off instead of closing it.

## Parts

### 1. Editor: open, typing, scroll, Live Preview, find (was M61-002)

Opening a note, one typed character, scrolling and Live Preview repaint in notes from 20 KB to several MB, and `ctrl-f` over a large note.

**Context.** Runs 10 to 13, M51-001, M51-002, M52-001 to M52-003, `vendor/zorite-editor/PATCH.md`. Today a 1 MB note is 7.7 ms steady and 35 ms per keystroke.

**Work.**

- Profile the 1 MB and 10 MB cases (parse, shaping, layout, paint) and the Live Preview providers. Targets are keystroke and open time, then the memory per row. Any change to the vendored editor updates its `PATCH.md`.

### 2. Vault open, index and search at 5,000 and 50,000 notes (was M61-003)

Opening a vault, the first and incremental index, the file watcher, full-text and substring search, the quick switcher and the command palette.

**Context.** Run 1 to 5 data benchmarks (M8-008 fixture), `app-core` index, `app-runtime` watcher, `nucleo-matcher`. The vault must stay readable without the database.

**Work.**

- Extend the fixture to 50,000 notes, measure each stage (walk, parse, FTS write, first query, switcher keystroke), and fix the slowest. Keep the index disposable and every write atomic.

### 3. Sidebar tree, tabs, split panes and tear-off windows (was M61-004)

The vault tree with 5,000 and 50,000 entries (scroll, expand, drag), tab switching and restore, split pane open and drag, and tear-off windows.

**Context.** M44-001, M48-001, M49-001, M50-001, M50-002 (split tear-off and swap motion belongs here), `tree.rs`, `tabs.rs`, `strip.rs`, `split.rs`.

**Work.**

- Measure frame time while scrolling and dragging, tab switch cost with many tabs, and workspace save cost. Virtualise or cache what grows with the vault; motion stays on `motion.rs`.

## Common scope

In:

- Measure first with the PERFORMANCE.md method (release build, median of 5, host and versions noted) and the harness from [M59-001](M59-001-head-to-head-performance.md); record the starting numbers.
- Set a budget per metric: beat today's number by a stated margin, or give the reason it cannot be (no competitor benchmarks, M59-001).
- Optimise one change at a time, re-measuring each; keep only what the numbers support.
- A new PERFORMANCE.md run per part (and the README table if a headline moves).

Out: Features, behaviour, data formats and the non-negotiables do not change: no `unsafe`, atomic writes, `app_core::fs` only, wasm-safe paths, no new dependency without a reason, no pin or vendored-crate change without its decision record and `PATCH.md`.

## Acceptance criteria

- [ ] For every part: before and after numbers in a PERFORMANCE.md run (host, versions, median of 5).
- [ ] Every metric meets its budget, or the log says what was tried and why no more is possible (or points at the `proposed` ADR).
- [ ] No other surface regresses beyond noise; start, idle `RssAnon`, idle CPU and wake-ups are re-checked.
- [ ] Unfinished or newly found slow cases each have their own `todo` task.
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/perf.sh 5
nix develop -c ./scripts/check.sh
```

## Log

## Result
