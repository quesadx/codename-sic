---
id: M36-001
title: Welcome guide
phase: M36
status: done
depends_on: []
branch: "task/M36-001-welcome-guide"
---

## Goal

A first-run welcome dialog after a vault opens: four short steps with live,
clickable mini-stages built from the app's own primitives, so the user sees what
ksic has and does. Dismissing marks it seen; Help in the top bar replays it from
the start.

## Context

The first-run setup window (`app-ui/src/onboarding.rs`) picks the vault. The
workspace shell then opens. Dialogs follow `docs/DESIGN.md` and live in
`app-ui/src/shell/dialogs.rs`.

## Scope

In:

- Four-step `Welcome to ksic` dialog using the kit `Dialog`: notes modes,
  capture/tasks, calendar, and projects/garden/keyboard.
- Live demo primitives: real capture parser/preview, real calendar month grid,
  real theme/scale/kit components; no vault writes.
- `welcome-seen` marker in the app state directory; auto-open once when a vault
  opens, mark on Skip/Done/Escape/backdrop.
- Top-bar `Help` menu with `Show welcome guide`, reopening at step 1.
- Tests and docs updates.

Out:

- Static screenshot assets, tour engine/preferences/versioning, per-vault guide
  state, full simulations of production panes, drawing feature in the tour.

## Acceptance criteria

- [x] The guide auto-opens once after a vault is open and stays closed on later
  launches; Help replays it.
- [x] All four stages are interactive, do not write to the vault, and follow
  the dialog anatomy and tokens.
- [x] Keyboard: Enter advances/finishes, Escape/backdrop skip, focus starts off
  the demo input.
- [x] Tests cover persistence, replay, navigation, demos and top-bar layout;
  `./scripts/check.sh` passes.
- [x] UI verified under Xephyr in light/dark, minimum window and zoom.

## Verification

```
nix develop -c cargo test -p app-runtime -p app-ui
nix develop -c ./scripts/check.sh
```

Xephyr: fresh state + vault, relanuch, Help replay, keyboard, light/dark, 640x480,
zoom.

## Log

- 2026-12-15 agent: started; branch created.
- 2026-12-15 agent: implemented `shell/welcome.rs` with the four live stages
  (notes mode switch, real capture input/parser/preview with a toggleable task,
  real month grid with clickable days, and clickable rail previews). Added the
  app-state `welcome-seen` marker and `AppPaths` helpers, `ShellPaths.welcome`
  auto-open deferred until the window root exists, and the top-bar `Help` menu.
  `welcome.rs` stages reuse theme/scale/kit controls, the real capture parser
  and `capture_preview`, `calendar_view::month_days`, and the rail icons; no
  vault writes.
- Tests: `shell::tests::welcome` (auto-open once, marker, Help replay, full
  navigation, live demo interactions, Enter/Escape, capture input focus/typing,
  no vault writes) and updated top-bar cell expectations; `app-runtime` marker
  round-trip. `nix develop -c ./scripts/check.sh` passed (fmt, clippy, nextest,
  doctests, machete, deny, audit, task board, dependency policy, file seam).
- Xephyr (`DISPLAY=:87`, fresh state + vault): verified the dialog opens on
  first launch in dark and light themes, all four stages, the Help menu
  (`Show welcome guide`) replays at Step 1, the marker is written on Done/Skip/
  Escape, the 640x480 minimum window fits, and 200% zoom stays usable. Fixed
  the initial focus to stay on the guide so Enter advances while typing in the
  demo input stays local.

## Result

Shipped the first-run welcome guide, its `welcome-seen` state marker, and
Help > Show welcome guide replay. All acceptance criteria and the full quality
gate pass.
