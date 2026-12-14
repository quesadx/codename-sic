---
id: M30-004
title: Nix install check
phase: M30
status: todo
depends_on: [M30-006]
branch: ""
---

## Goal

From a clean clone, the Nix install paths work and the README says how.

## Context

Preview plan ([plans/preview.md](../plans/preview.md)), Step 2.

## Scope

In: `nix run .# -- <vault>`, `nix profile install .#`, `./scripts/install.sh` (install, update, uninstall), desktop entry and icon. Out: tarballs, CI release jobs (Nix only, decided 2026-12-14).

## Acceptance criteria

- [ ] Each install path is run from a clean clone and recorded.
- [ ] README install steps match what was run.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
