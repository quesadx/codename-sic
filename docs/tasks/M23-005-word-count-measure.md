---
id: M23-005
title: Per-frame word count measurement
phase: M23
status: done
depends_on: []
branch: task/M23-005-word-count-measure
---

## Goal

Settle the `shortcut:` on `refresh_word_counts` with a number (`hardening.md`).

## Scope

In: measure the per-frame work (`text != saved`, `split_whitespace().count()`,
`chars().count()`) on a 400 KB buffer. Out: any editor revision counter.

## Acceptance criteria

- [x] p95 under 50 ms, or a fix. The comment says which.

## Log

- 2026-12-13 agent: a standalone release micro-benchmark of exactly those three
  operations over 400,002 bytes of mixed-Unicode prose, 500 runs: p50 0.512 ms,
  p95 0.523 ms, max 0.763 ms. It is not a full typing frame (no paint), but the scan is
  the only cost the comment worried about; 100x under the gate.

## Result

Done. The "upgrade if" wording is gone from the comment; the measurement is in its place.
