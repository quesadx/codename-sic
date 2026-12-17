---
id: M51-002
title: Cut the editor's per-row memory
phase: M51
status: done
depends_on: [M51-001]
branch: task/M51-002-editor-memory
---

## Goal

Lower the private memory a large note costs (docs/RAM.md called it the largest unbounded
cost), without changing what is painted.

## Scope

In: `vendor/zorite-editor` per-row layout vectors, an ignored memory probe
(`open_note_memory`), RAM.md and PERFORMANCE.md entries.
Out: the shape loop, `saved: String`, GPU and driver memory.

## Acceptance

- [x] Baseline and after measured with the same ignored test (`RssAnon`, `MALLOC_ARENA_MAX=1`).
- [x] Peak heap attributed with massif before and after.
- [x] Patches listed in `vendor/zorite-editor/PATCH.md`.
- [x] `scripts/check.sh` green.

## Log

- 2026-12-16: 1 MB note +114-122 MiB, 200 KB +20.9 MiB. massif: 66% of the peak was the
  per-row parallel vectors (Option<TableRow> 152 B, Option<Block> 104 B, RtlRow slots 112 B),
  grown by doubling to 131,072 slots for 66,000 rows.
- 2026-12-16: exact capacity (+72.7 MiB), box TableRow (+53.0), box RtlRow and Block (+40.7).

## Result

See RAM.md "Large-note memory" and PERFORMANCE.md Run 10.
