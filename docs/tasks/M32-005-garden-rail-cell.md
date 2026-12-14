---
id: M32-005
title: Garden cell on the rail
phase: M32
status: done
depends_on: []
branch: task/M32-005-garden-rail-cell
---

## Goal

Users find the Garden without knowing the palette or the Home footer link.

## Scope

In: a sixth view cell on the rail (sprout icon, selected while the Garden is in front);
the rail test, DESIGN/PRODUCT/RELEASE copy that says "five" or "palette and Home only".

Out: a keybinding, any change to the Garden itself.

## Acceptance criteria

- [x] `tab-garden` is on the rail after Projects, opens the Garden, lights while it is in front.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui rail garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started. Reverses the M15-009 demotion of the Garden to palette + Home.

- 2026-12-14 agent: cell, tests and docs done; `cargo test -p app-ui` 434 passed; `check.sh` green. No Xephyr run: rail cell reuses `rail_cell`, covered by the layout test.

## Result

The rail has six view cells; `tab-garden` follows Projects with the existing `sprout.svg`. The Garden stays in the palette and the Home link. No ADR: it reuses D-0045's cell pattern and only lifts the M15-009 demotion.
