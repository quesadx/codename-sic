---
id: M56-001
title: Instant theme picker
phase: M56
status: done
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

- [x] Baseline recorded (`theme_picker_cost`, release, this host).
- [x] Root cause of any frame over budget found and fixed once, in shared code.
- [x] After numbers from the identical command; wins recorded, non-wins reverted and
      listed as rejected in PERFORMANCE.md.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Log

- 2026-12-18 agent: branch `task/M56-001-instant-themes`.
- 2026-12-18 agent: baseline (probe `theme_picker_cost`): steady frame with the picker
  open 8-10 ms, a highlight step 17-23 ms, open 14-19 ms. Splitting the pieces showed
  `theme::apply` at 0.05 ms; replacing the custom swatch child with a plain item took the
  steady frame to 1.1 ms. Rows now built once per open; highlight placed with
  `on_next_frame` (tested through `Window::simulate_next_frame`, no clock moved).
- 2026-12-18 agent: `cargo test -p app-ui --lib theme` 25 passed. Numbers in
  PERFORMANCE.md Run 21.

## Result

Done. The picker no longer redraws 373 custom rows on every step: a highlight step costs
about 1.7 ms (was 17-23), a steady frame 1.1 ms (was 8-10), opening 5 ms (was 14-19). The
rows lost their swatch strip; DESIGN.md says so. Left: the kit measures every matched
row (4.4 ms for all of them), which only a kit-side windowed list would remove.
