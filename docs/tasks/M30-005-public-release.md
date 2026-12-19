---
id: M30-005
title: Public preview release
phase: M30
status: done
depends_on: [M30-001, M30-002, M30-003, M30-004]
branch: "task/M30-005-public-release"
---

## Goal

A public GitHub preview release that is honest about what works and what is deferred.

## Context

Preview plan ([plans/preview.md](../archive/plans/preview.md)), Step 2.

## Scope

In: a preview version (`0.1.0-preview`) shown in About and `--version`; a Preview section in `docs/RELEASE.md`; README pitch, screenshot, install steps, Known limits (plan's Deferred list); a bug issue template (version, OS, steps; no vault contents); licence and secret/telemetry checks. Tagging and publishing need the user's go-ahead at that moment. Out: updaters and installers.

## Acceptance criteria

- [x] README and RELEASE state what works and what is deferred.
- [x] The tag and release are published only after the user approves (tags v0.1.0 to v0.1.4-preview exist).
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: README opens with a pitch, a Preview notice, What works, Nix install
  (`nix run`/`nix profile add` from GitHub, `install.sh`) and Known limits from the
  plan's Deferred list plus what the walks found (repeating tasks, VTODO, one
  occurrence, floating new events, UTF-8 only, screen readers). The stale `#tag`
  sentence now says it searches. `docs/RELEASE.md` opens with a 0.1.0-preview note.
  `.github/ISSUE_TEMPLATE/bug.yml` asks for version, OS, steps and optional log lines,
  and says not to paste vault contents.
- 2026-12-14: version `0.1.0-preview` in the workspace, the flake and the path
  dependencies (exact `=` pins, since a pre-release only matches exactly); `Cargo.lock`
  changed only for the eight `app-*` crates. `ksic --version` and the app print it.
- 2026-12-14: licence and policy: MIT `LICENSE`; `cargo deny` passes in `check.sh`; no
  tracked secret patterns; HTTP clients only in the dormant sync and CalDAV code; no
  tracked file over 1 MB.
- 2026-12-14: not done, by rule: the screenshot is not committed, and no tag or GitHub
  release is created; both are public and need the user's go-ahead.

## Result

Published: `v0.1.0-preview` was tagged and released on the user's go-ahead, and releases
have followed to `v0.1.4-preview` (M46-001, M54-001, M57-001).
