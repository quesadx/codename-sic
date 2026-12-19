---
id: M59-003
title: Export the Garden as an image and a semester recap
phase: M59
status: todo
depends_on: []
branch: ""
---

## Goal

The Garden can be saved as a PNG, and a recap card summarises the vault (notes grown,
busiest folder, longest writing streak, events attended) for sharing. Nothing leaves the
machine: the file is written locally and the user shares it.

## Context

The Garden world and renderer (M14, M25 to M28, M32, M37), PNG export for drawings (D-0061,
`image` in `app-ui`), `garden_time` and the wind setting.

## Scope

In:

- `Export garden` (palette and Garden toolbar): renders the whole world, or the current
  view, at a chosen size to a PNG through the existing atomic write; honours the time of day
  and a still wind.
- A recap card: numbers derived from the files and `.ksic/garden.json` only (no new
  tracking, no telemetry), drawn with theme tokens, saved as PNG.
- Loading, empty and error states per DESIGN; a Motion note only if anything animates.
- Tests for the recap numbers (pure functions) and the export path; Xephyr evidence.

Out: uploading anywhere, animated GIF or video, new plant art.

## Acceptance criteria

- [ ] A PNG of the example vault's Garden is written and opens correctly.
- [ ] Recap numbers match a hand count on a fixture vault.
- [ ] `docs/DESIGN.md` describes the new anatomy.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui
scripts/ui.sh up   # export, then open the PNG
```

## Log

## Result
