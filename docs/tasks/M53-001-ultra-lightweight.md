---
id: M53-001
title: Ultra-lightweight pass, single-digit idle memory and near-zero idle wake-ups
phase: M53
status: doing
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

- [ ] Idle `RssAnon` measured before and after with the same method (A/B, alternating runs).
- [ ] Idle wake-ups measured before and after (context switches per second by thread).
- [ ] New logic (wake channel) has a test; `scripts/check.sh` green.
- [ ] RAM.md and PERFORMANCE.md updated append-only; README table updated if a headline moved.
- [ ] Non-PIE link recorded in a `proposed` ADR (it reverses a rejection in RAM.md Run 2).

## Log

- 2026-12-17: started on branch `task/M53-001-ultra-lightweight`; not merged to `main`.

## Result

(pending)
