---
id: M59-004
title: PDF text selection and quote to note
phase: M59
status: todo
depends_on: []
branch: ""
---

## Goal

In the PDF viewer a reader selects text and sends it to a note as a blockquote with a
`file.pdf#page=N` link back to the page.

## Context

D-0068 (hayro, no webview, read-only viewer), M47-001, M49-001 (visible-only page jobs,
bounded cache). The viewer has no text selection or search yet.

## Scope

In:

- Extract page text with positions through `hayro` or its text layer if available; if it
  cannot, write down why and stop (no new PDF library without an ADR).
- Selection by drag and keyboard, drawn on the visible pages only.
- `Quote to note` (right-click and a key): appends `> text` and a page link to a chosen or
  new note; the link opens the PDF at that page.
- Errors one sentence with `Role::Alert`; scanned PDFs without text say so.
- Tests for the text order and the link round trip; the memory and frame cost of the
  viewer re-measured against PERFORMANCE.md.

Out: annotations, highlights saved in the PDF, OCR, search across PDFs.

## Acceptance criteria

- [ ] Selecting text in a real PDF copies and quotes it correctly.
- [ ] The page link reopens the PDF at that page.
- [ ] Viewer memory and frame time do not regress beyond noise.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
scripts/ui.sh up
```

## Log

## Result
