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

- [ ] First visible PDF page paints without waiting for other visible pages.
- [ ] Zoom/scroll changes drop stale raster work and requests render closest-first.
- [ ] Hidden PDF tabs release page images; bounded cache still covered by tests.
- [ ] Tearing off an open PDF transfers its loaded document and cached pages.
- [ ] Tab drag pointer moves do not rebuild unnecessary shell work; drop/drag motion
      stays on `motion.rs`.
- [ ] Before/after numbers recorded for PDF and tab drag in PERFORMANCE.md and RAM.md.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace --all-features
nix develop -c ./scripts/check.sh
```

Benchmarks: release timing harness over the PDF fixture and a headless tab-drag
frame probe; record the exact commands and medians in the docs.

## Log

- 2026-12-16 agent: started; branch created from origin/main (M48).

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
