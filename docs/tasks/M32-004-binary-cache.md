---
id: M32-004
title: Binary cache for the Nix package
phase: M32
status: doing
depends_on: []
branch: task/M32-004-binary-cache
---

## Goal

`nix run github:quesadx/ksic` downloads a prebuilt package instead of compiling for
about 15 minutes.

## Context

The user created the public `ksic` Cachix cache and the `CACHIX_AUTH_TOKEN` repository
secret. The flake already builds `packages.<linux>.default`.

## Scope

In: a CI workflow that builds the package for `x86_64-linux` and `aarch64-linux` and
pushes it; the flake's `nixConfig` naming the cache and its public key; one README note.

Out: macOS packages, a release workflow.

## Acceptance criteria

- [ ] `nix flake metadata` and `nix build .#` work with the new `nixConfig`.
- [ ] The first `cache` workflow run on `main` pushes both builds.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix flake metadata --accept-flake-config
nix develop -c ./scripts/check.sh
```

After the merge: the `cache` run in GitHub Actions, then `nix path-info --store
https://ksic.cachix.org` on the built output.

## Log

- 2026-12-14 agent: started; branch created.

## Result
