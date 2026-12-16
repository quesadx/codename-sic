---
id: M32-004
title: Binary cache for the Nix package
phase: M32
status: done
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

- [x] `nix flake metadata` and `nix build .#` work with the new `nixConfig`.
- [x] The first `cache` workflow run on `main` pushes both builds.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix flake metadata --accept-flake-config
nix develop -c ./scripts/check.sh
```

After the merge: the `cache` run in GitHub Actions, then `nix path-info --store
https://ksic.cachix.org` on the built output.

## Log

- 2026-12-14 agent: started; branch created.

- 2026-12-15 agent: `cache` run 33 on `main` (cea3129) succeeded on both
  `ubuntu-latest` and `ubuntu-24.04-arm`. `https://ksic.cachix.org/<hash>.narinfo` for
  `packages.x86_64-linux.default` returns 200. A local `nix build --dry-run` still said
  "build" because this user is not a Nix trusted user, so Nix ignores the substituter.

## Result

The cache works: both builds are pushed on every `main` push and tag. Users who are not
Nix trusted users must add the substituter to `nix.conf` (or `nix.settings` on NixOS), or
Nix silently compiles; the README now says so. The task branch was already merged and is
deleted.
