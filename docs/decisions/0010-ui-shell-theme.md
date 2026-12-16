# D-0010: UI shell layout and theme baseline

- Status: accepted; native title bar clause superseded by D-0063
- Date: 2026-11-25
- Task: M2-001

## Context

The M2 walking skeleton needs a stable frame before vault, note and editor views arrive.
The product asks for quiet chrome, dense content and one accent colour. `gpui-kit`
already initializes `gpui-component`, which owns the theme registry, semantic colours and
the `StatusBar`/sidebar primitives.

## Decision

Use `gpui-component`'s theme directly; do not add an app-specific token layer. The app
starts in dark mode and overrides three colour fields with one blue accent
(`0x5b9dff`): `primary`, `accent` and `sidebar_primary`. Everything else comes from the
component theme and its dark palette.

The shell is a fixed 240px sidebar (brand and vault/notes state), a flexible content
pane, and a bottom `StatusBar`. The native title bar stays; custom title bars, docking and
resizable panes are deferred until a task needs them. `app-runtime` is initialized before
GPUI and kept in a GPUI global so logging outlives the startup callback.

## Consequences

Later UI tasks read colours through `ActiveTheme` and reuse component primitives, so a
future light theme or theme file changes one module. The single accent keeps the UI quiet
and gives selected/focus states one consistent colour. If a design needs more tokens or a
custom title bar, add them to `app-ui/src/theme.rs` and supersede this record.
