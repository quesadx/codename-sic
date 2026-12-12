---
id: M9-008
title: Setup window resize and layout polish
phase: M9
status: in-progress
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

- [ ] The setup window opens at 720×600, resizes, and stops at a 560×440 minimum.
- [ ] The form stays a centred 480px column at any window width; a tiled stretch adds
      background, not wider fields.
- [ ] The setup window stays a dialog, so window managers float it instead of tiling it.
- [ ] The content column, labels, fields and action rows share one rhythm and the
      location field reads as a field next to the name field.
- [ ] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh` pass.
- [ ] Xephyr evidence at 720×600 and at a stretched size, dark theme.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

## Result
