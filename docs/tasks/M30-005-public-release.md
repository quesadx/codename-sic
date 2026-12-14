---
id: M30-005
title: Public preview release
phase: M30
status: doing
depends_on: [M30-001, M30-002, M30-003, M30-004]
branch: "task/M30-005-public-release"
---

## Goal

A public GitHub preview release that is honest about what works and what is deferred.

## Context

Preview plan ([plans/preview.md](../plans/preview.md)), Step 2.

## Scope

In: a preview version (`0.1.0-preview`) shown in About and `--version`; a Preview section in `docs/RELEASE.md`; README pitch, screenshot, install steps, Known limits (plan's Deferred list); a bug issue template (version, OS, steps; no vault contents); licence and secret/telemetry checks. Tagging and publishing need the user's go-ahead at that moment. Out: updaters and installers.

## Acceptance criteria

- [ ] README and RELEASE state what works and what is deferred.
- [ ] The tag and release are published only after the user approves.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

## Result
