---
id: M36-001
title: Welcome guide
phase: M36
status: doing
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

- [ ] The guide auto-opens once after a vault is open and stays closed on later
  launches; Help replays it.
- [ ] All four stages are interactive, do not write to the vault, and follow
  the dialog anatomy and tokens.
- [ ] Keyboard: Enter advances/finishes, Escape/backdrop skip, focus starts off
  the demo input.
- [ ] Tests cover persistence, replay, navigation, demos and top-bar layout;
  `./scripts/check.sh` passes.
- [ ] UI verified under Xephyr in light/dark, minimum window and zoom.

## Verification

```
nix develop -c cargo test -p app-runtime -p app-ui
nix develop -c ./scripts/check.sh
```

Xephyr: fresh state + vault, relanuch, Help replay, keyboard, light/dark, 640x480,
zoom.

## Log

- 2026-12-15 agent: started; branch created.

## Result

Filled when done.
