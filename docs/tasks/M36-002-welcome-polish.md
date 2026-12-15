---
id: M36-002
title: Welcome polish and garden stage
phase: M36
status: doing
depends_on:
  - M36-001
branch: "task/M36-002-welcome-polish"
---

## Goal

Polish the welcome guide so every stage matches the app's chrome, typography and
controls, and show the Garden as an actual rendered miniature of the Garden tab.

## Context

`app-ui/src/shell/welcome.rs` holds the four-step first-run dialog. The app's
visual rules live in `docs/DESIGN.md`; the Garden's model, layout and painter live
in `app-ui/src/shell/garden.rs`.

## Scope

In:

- Restyle the notes and capture stages with the app's real tab strip, capture prompt
  and item-row anatomy.
- Restyle the calendar stage with the real month grid and Day panel anatomy.
- Replace the fourth step's fake rail preview with a read-only Garden miniature
  rendered by the real `Garden::build`, `Layout::compute` and `paint` code.
- Keep dismissal, replay, `welcome-seen` and keyboard behaviour intact.
- Update tests and `docs/DESIGN.md`.

Out:

- New interactions in the welcome beyond the existing live demos.
- Changes to the real Garden tab.
- New dependencies or state files.

## Acceptance criteria

- [ ] All four stages use the app's tokens, sizes, hairlines and controls; no invented chrome.
- [ ] Step 4 shows the Garden with real beds, plants, labels and trees, matching the Garden tab.
- [ ] Keyboard, dismissal, marker and Help replay still work.
- [ ] Tests and `docs/DESIGN.md` updated; `./scripts/check.sh` passes.
- [ ] UI verified under Xephyr in dark and light themes; logs record what was seen.

## Verification

```
nix develop -c cargo test -p app-ui shell::tests::welcome
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started; branch created.

## Result

Filled when done.
