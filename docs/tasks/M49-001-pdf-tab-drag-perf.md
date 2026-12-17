---
id: M49-001
title: PDF viewer and tab drag performance pass
phase: M49
status: doing
depends_on: []
branch: task/M49-001-pdf-tab-drag-perf
---

## Goal

Make the new PDF viewer (M47) and tab dragging / tear-off (M48) as fast, quiet in
resources and smooth as the rest of the app: pages appear sooner while scrolling,
background raster work is not wasted on stale zoom or scroll positions, hidden PDFs
do not hold page memory, tab drag frames stay cheap, and tearing off a tab (including
an open PDF) is instant.

## Context

[ARCHITECTURE.md](../ARCHITECTURE.md) PDF viewer, split view and windows;
[DESIGN.md](../DESIGN.md) Splits and tab drag, Motion; `app-ui/src/shell/pdf.rs`,
`tabs.rs`, `split.rs`, `content.rs`, `motion.rs`; [PERFORMANCE.md](../PERFORMANCE.md),
[RAM.md](../RAM.md). D-0068 PDF rendering.

## Scope

In:

- Measure PDF open/first-page latency, raster time, scroll/zoom frame cost, page-cache
  memory, tab-drag per-move frame cost and tear-off latency before changing code.
- Stream/progress rasterised pages so the first visible page paints without waiting
  for the whole batch; terminate obsolete raster work when zoom or visible pages
  change; reuse parsed documents/caches where possible.
- Keep PDF memory bounded across open tabs (hidden documents release page images).
- Keep tab-drag pointer moves cheap (no per-move shell/state churn) and keep drag/drop
  motion on `motion.rs` with no stutter.
- Tear-off carries an open PDF's parsed document and rendered pages into the new window
  instead of re-reading and re-rasterising it; guard failure restore.
- Record before/after evidence in `docs/PERFORMANCE.md` and `docs/RAM.md`, add tests
  for any new cache/queue/cancellation logic.

Out:

- New user-facing PDF features or tab-drag features; changes to D-0068 pins or stack.
- Relayouting split panes during drag.

## Acceptance criteria

- [x] First visible PDF page paints without waiting for other visible pages.
- [x] Zoom/scroll changes drop stale raster work and requests render closest-first.
- [x] Hidden PDF tabs release page images; bounded cache still covered by tests.
- [x] Tearing off an open PDF transfers its loaded document and cached pages.
- [x] Tab drag pointer moves stay at idle-frame cost; drop/drag motion stays on
      `motion.rs`.
- [x] Before/after numbers recorded for PDF and tab drag in PERFORMANCE.md and RAM.md.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace --all-features
nix develop -c ./scripts/check.sh
```

Benchmarks: release timing harness over the PDF fixture and a headless tab-drag
frame probe; record the exact commands and medians in the docs.

## Log

- 2026-12-16 agent: started; branch created from origin/main (M48).
- 2026-12-16 agent: baseline measured with release probes (LTO off, 16 codegen
  units) on `/tmp/opencode/m49/slides.pdf` (11 pages, 1,260,259 B) and `dbs.pdf`
  (41 pages, 503,332 B): 6-page raster batch 71.8 ms / 41.0 ms; hidden PDF tab kept
  4,147,200 B of page rasters; tab-drag frame 0.74-0.76 ms (same as idle) with
  `TabDrag` cloned per move; synchronous `Workspace::save` in drop calls p50
  0.92-1.01 ms, p90 14.1-16.2 ms, max 14.6-17.0 ms; 2,000-note `open_vault` walk
  1.68 ms p50.
- 2026-12-16 agent: implemented per-page background raster jobs (max two per
  document, closest first, immediate next-page settle, stale page/level results
  dropped), hidden-document cache and job release, tear-off of a PDF carrying its
  parsed document and cache, torn-off windows reusing the cloned `VaultView` listing,
  coalesced background atomic workspace saves, swap-only BGRA conversion (verified
  0 non-opaque pixels on both fixtures), and removed the per-move `TabDrag` clone.
  Added tests for hidden cache release, stale zoom result drop, zoomed-out multi-page
  raster, PDF tear-off cache transfer, and cache/job release; existing bounded-LRU
  cache test still passes.
- 2026-12-16 agent: after re-measuring with the identical commands: 6-page raster
  68.9 ms (slides) / 29.9 ms (dbs) with page 0 ready in one job (5.2 / 6.3 ms
  median); hidden cache 4,147,200 -> 0 B; tear-off drop call p50 3.4-6.0 µs, p90
  7.7-9.4 µs, max 11-20 µs; `VaultView` clone 34 µs vs `open_vault` 1.68 ms; PDF
  tear-off call 20.7 µs carrying 4,147,200 B; tab-drag/PDF frames unchanged within
  noise (0.74-0.86 ms). Headless sway release run with `slides.pdf` restored:
  page 0 ready 11.7-12.3 ms after raster launch and both visible pages requested;
  `RssAnon` 38.4 MB. Recorded in `docs/PERFORMANCE.md` Run 9 and `docs/RAM.md`.
- 2026-12-16 agent: tried a post-draw deferred first settle: loaded-to-job time
  stayed 57-58 ms under the inactive headless frame throttle, so reverted. Tried
  shared `RenderCache` batches and byte-swizzle unrolling: no measurable gain
  (recorded in Run 9 rejected table). `nix develop -c ./scripts/check.sh` passed
  (fmt, clippy including wasm, nextest, doctests, machete, deny, audit warnings,
  task board, dependency and file-seam checks); the first run hit the known flaky
  `app-core index::tests::concurrent_first_opens_do_not_report_a_locked_database`
  (M39-002) and the rerun passed.

## Result

Shipped M49-001. The PDF viewer requests visible pages as individual background
raster jobs (up to two concurrent per document, closest-first, next page starts
immediately when one finishes) and drops stale zoom/scroll jobs instead of waiting
on them; a hidden PDF tab releases its page cache and pending jobs while keeping
its parsed document, and tearing off an open PDF carries the document and rasters
into the new window. Torn-off windows reuse the source window's vault listing, and
workspace saves coalesce into one background atomic write so tab drops and tear-offs
never block on fsync. Tab-drag frames stay at idle cost and all motion stays in
`motion.rs`. Evidence: release timing probes (`pdf_pipeline_timing`, `perf_m49`),
headless sway run with a real 11-page PDF, new regression tests, and full
`./scripts/check.sh` green. No follow-up tasks needed; parsed PDF bytes staying
resident for open hidden tabs is the deliberate ceiling recorded in `docs/RAM.md`.
