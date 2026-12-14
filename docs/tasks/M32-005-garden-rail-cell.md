---
id: M32-005
title: Garden cell on the rail
phase: M32
status: doing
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

- [ ] `tab-garden` is on the rail after Projects, opens the Garden, lights while it is in front.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui rail garden
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started. Reverses the M15-009 demotion of the Garden to palette + Home.

## Result
