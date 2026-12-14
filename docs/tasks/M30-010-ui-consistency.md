---
id: M30-010
title: UI consistency, smooth scrolling and vault setup polish
phase: M30
status: doing
depends_on: []
branch: "task/M30-010-ui-consistency"
---

## Goal

Views read as one app: text fields share one placeholder standard, layout spacing is
consistent, mouse-wheel scrolling is smooth (with a View toggle to turn it off), and
the vault setup screen is polished.

## Context

Requested by the user on 2026-12-14 after the second preview audit.

## Scope

In: placeholder copy across palette prompts, finds and forms; smooth wheel scrolling
for the app's scroll areas plus a persisted View toggle; layout inconsistencies found
in a walk of every view; the setup window. Out: new features, new settings files.

## Acceptance criteria

- [ ] Every text field has a placeholder that follows the standard in docs/DESIGN.md.
- [ ] Wheel scrolling animates; View > Smooth scrolling turns it off and persists.
- [ ] Layout inconsistencies found in the walk are fixed.
- [ ] The setup window is polished and its tests pass.
- [ ] `./scripts/check.sh` passes.

## Verification

`nix develop -c ./scripts/check.sh`; Xephyr walk of the setup window and each view.

## Log
