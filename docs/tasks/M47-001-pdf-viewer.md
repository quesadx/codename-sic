---
id: M47-001
title: Fast PDF viewer
phase: M47
status: doing
depends_on: []
branch: task/M47-001-pdf-viewer
---

## Goal

`.pdf` files open in a native ksic tab and show crisp pages quickly, without a
webview, native PDF library or UI-thread stalls. A PDF is read lazily: only the
visible pages are rasterised, off the UI thread, into a bounded page cache.

## Context

Design tokens and rules: [DESIGN.md](../DESIGN.md); file tabs and tree:
`app-ui/src/shell/{tabs,tree,content}.rs`; background work pattern:
`app-ui/src/shell/background.rs`; raster cache precedent:
`app-ui/src/shell/drawing_tiles.rs`. Dependency choice: [D-0068](../decisions/0068-pdf-rendering.md).

## Scope

In:

- `hayro = "=0.10.0"` in `app-ui` (pure Rust CPU rasteriser, MIT OR Apache-2.0).
- Opening a `.pdf` file (from the tree, a restored file tab, or `open_file`) opens a
  viewer surface in the existing file tab; other unsupported files keep their message.
- Page layout comes from PDF page dimensions only; pages render on demand off the UI
  thread in a batch per parse, at a quantised render scale, into an LRU page cache with
  a 64 MB / page-count budget. Only visible pages are requested; one job per document
  at a time; stale/completed zoom generations are ignored.
- Continuous vertical fit-width viewer with a 32 px toolbar (zoom out, zoom percent,
  zoom in, Fit width, page x of n), Ctrl/Cmd+wheel zoom at pointer width, keyboard
  `-`/`=`/`0` while the viewer is in front, and the shell's smooth-wheel scroll.
- Loading, error (Retry) and empty-page states following DESIGN; PDFs never block the
  UI thread on parse or raster. Tests for the cache, scale buckets, layout, opening,
  restoring, closing and error handling.

Out:

- Text selection/search, annotations, forms, password entry, printing, exporting or
  editing PDFs; embedded PDF previews in notes; split view (another task owns it).

## Acceptance criteria

- [ ] `.pdf` files open in a viewer tab, persist in `.ksic/workspace.json` file tabs,
      and close/remap like other file tabs; unsupported non-PDF files are unchanged.
- [ ] Only visible pages are rasterised; raster work runs off the UI thread, one batch
      per document, with a bounded LRU cache and stale results dropped.
- [ ] Fit-width layout, zoom controls/keys, page indicator and smooth scrolling work;
      toolbar and states follow DESIGN.
- [ ] Tests cover rendering, cache, layout, open/restore/close and errors.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace --all-features
nix develop -c ./scripts/check.sh
```

UI under private Xephyr with a multi-page PDF and a malformed PDF: open both, scroll,
zoom, check the page indicator and error/Retry state.

## Log

- 2026-12-16 agent: started; branch created.

## Result

Filled when done: what shipped, evidence, follow-up task IDs.
