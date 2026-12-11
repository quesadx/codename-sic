---
id: M14-001
title: Garden view
phase: M14
status: done
depends_on: []
branch: task/M14-001-garden-view
---

## Goal

Notes and their references render as a garden: one plant per note on a folder bed,
leaves from incoming references, roots to connected plants, opened from the palette as
its own tab.

## Context

Reuses the disposable SQLite index (M1), resolved wikilink/Markdown links (M7/M13),
the dashboard tab pattern (M8/M10) and the theme tokens (DESIGN.md). No new dependency.

## Scope

In:

- Index reads for note facts (size, mtime, created) and resolved link edges.
- A Garden dashboard tab with folder beds, plant layout, roots and focus.
- Palette command, status line, index refresh after save/rename/trash.

Out:

- Removing projects or the index; animation, zoom, search, drag and drop, settings.

## Acceptance criteria

- [x] One plant per note; leaves = incoming references (max 12), self and broken links
      contribute none.
- [x] Bed per folder, ordered by `created` then file name; rows wrap and scroll.
- [x] Hover/keyboard focus draws roots to connected plants; click/Enter opens the note.
- [x] Theme colors and 1px lines only; deterministic shapes; light and dark.
- [x] 0, 1 and 1,000 notes render without lag; one reference-counting test.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: started; branch created.
- 2026-12-10 agent: `app-core` gained `note_summaries` (size, mtime, frontmatter
  `created`) and `link_edges` (source plus resolved target) over the existing index.
- 2026-12-10 agent: `app-ui` gained the Garden dashboard tab, palette command, layout,
  canvas paint, hover/keyboard focus, status line and index refresh on save, rename and
  trash. Roots use display order, not index order (caught before the final run).
- 2026-12-10 agent: verification and UI evidence under X11 (`env -u WAYLAND_DISPLAY`):
  light and dark gardens, roots and dimming on keyboard focus, Enter opened Zeta.md,
  empty vault shows "No plants yet", one-note and 1,000-note vaults rendered (the
  1,000-note index is built in the background; the window keeps painting). Synthetic
  X11 mouse clicks do not reach any app control on this host, so click was verified by
  code path only; Enter is the evidenced open path.
- 2026-12-10 agent: `nix develop -c ./scripts/check.sh` green; `graphify . --update
  --code-only` refreshed the code graph (docs need an LLM key).

## Result

Shipped the Garden view: one plant per note on folder beds, leaves from resolved
incoming wikilinks and relative Markdown links (max 12, self and broken links ignored),
stem height from indexed note size, green-to-gray fade from mtime over 30 days, seeded
shape variation, wrapped rows, vertical scrolling, roots to every neighbour on hover or
keyboard focus with the rest dimmed, click/Enter open, and a status line with name,
reference count and last edit. Opens from the palette as its own dashboard tab and reads
only theme colors through a GPUI canvas. No dependency added.

Evidence: the reference-counting test (distinct incoming links, self and broken links,
display-order adjacency), `./scripts/check.sh`, and the X11 screenshots in
`/tmp/opencode/garden*.png`.

Follow-up: the request to remove `_project`/projects and "index features" was not part
of this task; removing the project surface is a separate destructive change with its own
task and ADR-sized docs updates.
