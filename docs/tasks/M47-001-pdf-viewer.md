---
id: M47-001
title: Fast PDF viewer
phase: M47
status: done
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

- `hayro = "=0.10.0"` in `app-ui` (pure Rust CPU rasteriser, MIT OR Apache-2.0, default
  embedded standard fonts/CMaps for compatibility).
- Opening a `.pdf` file (from the tree, a restored file tab, or `open_file`) opens a
  viewer surface in the existing file tab; other unsupported files keep their message.
- Page layout comes from PDF page dimensions only; pages render on demand off the UI
  thread, one parse per document and one background batch at a time, at a quantised
  render scale, into an LRU page cache with a 64 MB / page-count budget. Only visible
  pages are requested; stale document loads are ignored, and a neighbouring zoom
  level's page stays painted scaled until the exact level renders.
- Continuous vertical fit-width viewer with a 32 px toolbar (zoom out, zoom percent,
  zoom in, Fit width, page x of n), Ctrl/Cmd+wheel zoom around the pointer, keyboard
  `-`/`=`/`0` and paging/arrow keys while the viewer is in front, and the shell's
  smooth-wheel scroll.
- Loading, error (Retry) and empty-page states following DESIGN; PDFs never block the
  UI thread on parse or raster. Tests for the cache, scale buckets, layout, opening,
  restoring, closing and error handling.

Out:

- Text selection/search, annotations, forms, password entry, printing, exporting or
  editing PDFs; embedded PDF previews in notes; split view (another task owns it).

## Acceptance criteria

- [x] `.pdf` files open in a viewer tab, persist in `.ksic/workspace.json` file tabs,
      and close/remap like other file tabs; unsupported non-PDF files are unchanged.
- [x] Only visible pages are rasterised; raster work runs off the UI thread, one batch
      per document, with a bounded LRU cache and stale document results dropped.
- [x] Fit-width layout, zoom controls/keys, page indicator and smooth scrolling work;
      toolbar and states follow DESIGN.
- [x] Tests cover rendering, cache, layout, open/restore/close and errors.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace --all-features
nix develop -c ./scripts/check.sh
```

UI under private Xephyr with a multi-page PDF and a malformed PDF: open both, scroll,
zoom, check the page indicator and error/Retry state.

## Log

- 2026-12-16 agent: started; branch created.
- 2026-12-16 agent: added `hayro = "=0.10.0"` (D-0068) and the PDF viewer in
  `app-ui/src/shell/pdf.rs`: visible-page background batches, 1.5× render scale buckets
  capped by page pixels/dimensions, a 64 MB / 32-page LRU, virtualised fit-width page
  layout, the 32px toolbar with zoom controls and page indicator, Ctrl/Cmd+wheel zoom,
  keyboard zoom/paging, smooth wheel scrolling, and loading/empty/error states. PDF file
  tabs keep the existing `Tab::File` persistence, path remap and close paths;
  unsupported non-PDF files keep their message. Tests, D-0068 and docs updated.
- 2026-12-16 agent: takeover pass: `Pdf` is parsed once per open document and reused by
  each render batch (no reparse per batch); password-protected and unsupported-encryption
  PDFs report clear sentences; added the empty-PDF UI state test. `cargo test -p app-ui
  pdf` passed (10 tests); app-ui and wasm app-web clippy passed; `cargo deny check` and
  `cargo machete` passed.
- 2026-12-16 agent: Xephyr `:147` (1200×800, private config/data/state, vault
  `/tmp/opencode/vault-m47` with a 3-page `course-notes.pdf`, malformed `broken.pdf` and
  `welcome.md`): clicking `course-notes.pdf` opened a file tab with `- 100% + Fit width`
  and `Page 1 of 3`; page 1 rendered its Helvetica text. End jumped to `Page 3 of 3`;
  `=` zoomed to 125% and `0` returned to 100%; wheel scroll moved to `Page 2 of 3`;
  Ctrl+wheel zoomed to 148% around the pointer. Opening `broken.pdf` showed the danger
  sentence `Could not open the PDF: invalid PDF.` with Retry; after replacing the file,
  Retry loaded `Page 1 of 3`. Screenshots `/tmp/opencode/m47-pdf.png`,
  `/tmp/opencode/m47-end.png`, `/tmp/opencode/m47-zoom.png`,
  `/tmp/opencode/m47-wheel.png`, `/tmp/opencode/m47-ctrlwheel.png`,
  `/tmp/opencode/m47-error.png` and `/tmp/opencode/m47-retry.png`. App and Xephyr
  stopped.
- 2026-12-16 agent: fixed an empty-PDF redraw loop: `settle_pdf` requested another frame
  for a zero-size scroll viewport before checking for zero pages, so a document with no
  pages refreshed forever. Empty pages now return before the viewport check.
- 2026-12-16 agent: `graphify update .` rebuilt the code graph after the doc edits.
- 2026-12-16 agent: `CARGO_TARGET_DIR=... nix develop -c ./scripts/check.sh` passed:
  formatting, workspace clippy, wasm app-web clippy, nextest (852 passed, 6 skipped),
  doctests, cargo machete, cargo deny, audit (warnings only), task board, dependency
  policy and file seam. A first run hit the known flaky
  `app-core index::tests::concurrent_first_opens_do_not_report_a_locked_database`
  (M39-002); the rerun passed.

## Result

The PDF viewer ships in the existing file tab surface, backed by exact-pinned
`hayro =0.10.0` (D-0068). Opening a `.pdf` reads and parses it off the UI thread once;
only pages intersecting the viewport are rasterised, one background batch at a time in a
shared parsed document and `RenderCache`, at 1.5× scale buckets capped at 10M pixels /
8192 px per side, into a 64 MB / 32-page per-document LRU. Fit-width pages are virtualised
with spacers; the 32px toolbar carries zoom out/percent/in, Fit width and `Page x of n`;
Ctrl/Cmd+wheel zooms around the pointer; `-`/`=`/`0` and paging/arrow keys work while the
viewer is in front; the shared wheel glide scrolls. Loading, empty (`No pages`) and bad-file
(`Retry`) states follow DESIGN. PDF tabs persist, restore, remap and close through the
existing `Tab::File` paths; unsupported non-PDF files keep their message.

Evidence: `cargo test -p app-ui --all-features pdf` passed 10 tests; Xephyr `:147`
screenshots `/tmp/opencode/m47-{pdf,end,zoom,wheel,ctrlwheel,error,retry}.png`; full
`./scripts/check.sh` passed (852 tests, 6 skipped). No follow-up tasks; text
selection/search, annotations, forms, password entry and printing remain out of scope.