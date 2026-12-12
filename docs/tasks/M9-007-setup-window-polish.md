---
id: M9-007
title: Setup window logo, layout and fixed size
phase: M9
status: done
depends_on: [M8-027]
branch: task/M9-007-setup-window-polish
---

## Goal

The first-run setup window carries the original ksic logo, reads as one calm
choice between creating and opening a vault, and cannot be resized or maximized.

## Context

- M8-027 shipped the setup window with the `currentColor` pixel mark and a single
  centred column; the mark is small and the two paths run together.
- The original logo in `resources/branding/ksic/original/` was only used for
  packaging, not in the app.

## Scope

In: `app-ui/src/onboarding.rs`, `app-ui/src/lib.rs` (window options),
`app-ui/assets/branding/ksic-original.png`, `docs/DESIGN.md`, this task file.

Out: workspace chrome, every other first-run behaviour (vault creation, path
pickers, settings writes) and packaging.

## Acceptance criteria

- [x] The setup window shows the original ksic logo on a brand panel and keeps
      the body on the 14px/12px Lilex scale.
- [x] Create and open are two clear paths, each with its own error line and its
      own primary/secondary action.
- [x] The setup window opens at 720x600, is not resizable and has no maximize.
- [x] The existing onboarding tests and `./scripts/check.sh` pass.
- [x] Xephyr evidence at 720x600 in dark and light theme.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M9-007-setup-window-polish`. Rebuilt the setup
  surface as a 248px brand panel plus a content column: the original 128px logo,
  lowercase `ksic`, a one-line local-first note, one 14px bold title and a 14px
  explanation, then Create and Open split by a 1px `or` rule. The location is a
  read-only field with Change… inside it; long paths ellipsize at the start.
- 2026-12-11 agent: create and open refusals now live in `create_message` and
  `open_message`, so an error appears under the action that caused it instead of
  under Create.
- 2026-12-11 agent: the window is 720x600 with `window_min_size` fixed,
  `is_resizable: false` and `WindowKind::Dialog`; GPUI has no max-size hint, so
  the dialog kind is the platform signal that keeps maximize away.
- 2026-12-11 agent: `cargo test -p app-ui` green and `./scripts/check.sh` green.
- 2026-12-11 agent: `graphify . --update` skipped the doc extraction (no LLM API
  key); the code graph rebuilds from the commit hook.

## Result

The first run now opens on a quiet brand panel carrying the original ksic logo,
with the form reading top to bottom as one decision: create a vault or open an
existing folder. Both paths keep their own refusal line, the location is a real
field rather than a label-and-link row, and long paths stay readable. The window
is a fixed-size dialog, so it does not resize or maximize.

Xephyr evidence: 720x600 dark and light captures, plus the inline error state.
Xephyr has no window manager, so the resize/maximize behaviour itself is
enforced by the window options, not exercised by a frame.
