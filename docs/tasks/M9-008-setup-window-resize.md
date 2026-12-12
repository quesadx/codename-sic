---
id: M9-008
title: Setup window resize and layout polish
phase: M9
status: doing
depends_on: [M9-007]
branch: task/M9-008-setup-window-resize
---

## Goal

Let the user resize the first-run setup window, keep the form from stretching when a
tiling window manager gives it more room, and polish its layout and hierarchy.

## Context

- M9-007 fixed the setup window at 720×600 with `is_resizable: false` so nothing could
  stretch one form; on a tiling desktop that also took resizing away from the user.
- GPUI 0.3.16 exposes a min window size but no max window size hint.

## Scope

In: `app-ui/src/lib.rs` (window options), `app-ui/src/onboarding.rs`, `app-ui/src/scale.rs`,
`docs/DESIGN.md`, this task file.

Out: vault creation and picker behaviour, the workspace window, settings writes.

## Acceptance criteria

- [x] The setup window opens at 720×600, resizes, and stops at a 560×480 minimum.
- [x] The form stays a centred 480px column at any window width; a tiled stretch adds
      background, not wider fields.
- [x] The setup window stays a dialog, so window managers float it instead of tiling it.
- [x] The content column, labels, fields and action rows share one rhythm and the
      location field reads as a field next to the name field.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh` pass.
- [x] Xephyr evidence at 720×600 and at a stretched size, dark theme.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M9-008-setup-window-resize`. The setup window now
  resizes (`is_resizable: true`) with a 560×480 minimum instead of a fixed 720×600; it
  stays `WindowKind::Dialog`, so a window manager still floats setup instead of tiling
  it. GPUI 0.3.16 has no max-size hint, so `SETUP_COLUMN` caps the form at 30rem and
  centres it: a wider window adds background, not wider fields.
- 2026-12-11 agent: the form column is a `max_w(30rem).mx_auto()` child of the scrolling
  pane, and the config link sits in a matching 30rem column so its trailing edge lines
  up with the form. The location value steps up from 12px metadata to the 14px control
  size it shares with the name field.
- 2026-12-11 agent: added layout tests for the widened window (column stays 30rem) and
  the minimum window (the form overflows the scroll viewport, so it scrolls). The
  nested Xephyr server paints scrolled overflow outside its viewport (the notes tree
  does the same), so min-size scrolling is asserted by bounds, not by a pixel frame.
- 2026-12-11 agent: Xephyr captures at 720×600, 560×600 and 1000×740, dark and light;
  `cargo test -p app-ui` and `./scripts/check.sh` green.

## Result

The first run opens at 720×600, can be resized down to 560×480 and up as far as the
user likes, and keeps its one form in a centred 480px column. A tiling window manager
that floats the dialog gets the size it asks for; one that tiles it only adds
background around the column. The form and the config link share one trailing edge, and
the location path now matches the name field's text size.
