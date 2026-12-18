---
id: M56-001
title: Instant theme picker
phase: M56
status: doing
depends_on: [M55-001]
branch: task/M56-001-instant-themes
---

## Goal

Opening the theme picker, filtering it and stepping the highlight (live preview) cost no
visible time: no frame over one 60 Hz budget on this host, and no work that grows with
the 373-theme set when nothing about the list changed.

## Context

- [M55-001](M55-001-custom-themes.md) shipped the picker. It builds one `CommandItem`
  with a custom child (swatch strip) per theme; the kit never treats such an item as
  unchanged, so every host re-render re-filters and re-measures every row.

## Scope

In: `app-ui/src/shell/themes.rs`, `app-ui/src/theme/scheme.rs`, `app-ui/src/theme.rs`,
the probe in `shell/tests/themes.rs`, `docs/PERFORMANCE.md`.

Out: any gpui-kit / vendor change (needs an ADR); the look of the picker.

## Acceptance criteria

- [ ] Baseline recorded (`theme_picker_cost`, release, this host).
- [ ] Root cause of any frame over budget found and fixed once, in shared code.
- [ ] After numbers from the identical command; wins recorded, non-wins reverted and
      listed as rejected in PERFORMANCE.md.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Log

- 2026-12-18 agent: branch `task/M56-001-instant-themes`.
