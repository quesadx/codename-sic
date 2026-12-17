# D-0068: PDFs render in-process with hayro

- Status: accepted (the user asked for ultra-fast, lightweight, compatible PDF
  visualisation on 2026-12-16)
- Date: 2026-12-16
- Task: M47-001

## Context

ksic lists `.pdf` files in the tree but opens them as unsupported files. Users expect
to read course PDFs in the same window. The non-negotiables rule out a browser/webview,
native PDF libraries (GPL/AGPL, platform binaries) and a UI-thread renderer; the web
build also needs a pure-Rust path over `app_core::fs`.

## Decision

1. **Renderer: `hayro = "=0.10.0"` in `app-ui`** (Apache-2.0 OR MIT), with its default
   `embed-fonts`/`embed-cmaps` features so PDFs that rely on the 14 standard fonts and
   predefined CMaps render correctly. It is a pure-Rust CPU rasteriser (no GPU, no
   native library, wasm-compatible); tests and a UI smoke run check the real output.
2. **Viewer surface reuses the `Tab::File` tab.** `.pdf` (case-insensitive) is a
   viewer; every other unsupported file keeps the existing message. The workspace file
   entry already persists and remaps with the tab.
3. **Lazy, bounded rendering.** Opening reads and parses the PDF and its page dimensions
   off the UI thread once per document; pages are rasterised only when visible, in one
   background batch at a time per document that reuses the parsed document and one
   hayro `RenderCache` across its pages. Render scale is quantised to 1.5× buckets and
   capped by pixel budget; images live in a 64 MB / 32-page LRU keyed by page and level.
   Stale document loads are dropped by token, and a page cached at a neighbouring level
   stays painted scaled until the exact level renders. The UI paints placeholder sheets
   until a page image arrives.
4. **No new UI surface outside the tab.** A 32 px toolbar carries zoom controls and the
   page indicator; fit-width is the default. Ctrl/Cmd+wheel zooms, wheel/trackpad
   scrolls through pages.

## Consequences

- Pure-Rust dependencies only (`hayro`, `hayro-interpret`, `hayro-syntax`, `vello_cpu`,
  `fearless_simd`, `kurbo 0.13`, `pic-scale` and their small support crates); all
  permissive, no C/openssl/GPU additions. Wasm clippy is part of the gate.
- A large PDF costs memory only for visible pages (bounded cache) plus the open document's
  bytes; a page's raster resolution matches the current zoom bucket, so extreme zoom
  re-renders. A page image is capped at 10M pixels / 8192 px per side.
- Rendering is CPU; a page with very heavy vector content can take tens of milliseconds
  in the background, while the UI stays responsive.
- Password-protected PDFs report the error; encrypted PDFs are not unlocked yet.
- hayro is pinned exactly like other `app-ui` dependencies; upgrades are dedicated tasks
  and compare rendering against a small fixture set.

## Amendment (M49-001, 2026-12-16)

Visible pages render in individual background jobs (up to two per document, closest
first) rather than one batch that returns together, so the first page paints without
waiting for the others; stale page/level jobs are dropped, and page rasters are released
while no pane shows the document. The parsed `Pdf` is still kept per open tab, and the
64 MB / 32-page per-document cache bound is unchanged.
