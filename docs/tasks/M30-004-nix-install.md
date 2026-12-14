---
id: M30-004
title: Nix install check
phase: M30
status: done
depends_on: [M30-006]
branch: "task/M30-004-nix-install"
---

## Goal

From a clean clone, the Nix install paths work and the README says how.

## Context

Preview plan ([plans/preview.md](../archive/plans/preview.md)), Step 2.

## Scope

In: `nix run .# -- <vault>`, `nix profile install .#`, `./scripts/install.sh` (install, update, uninstall), desktop entry and icon. Out: tarballs, CI release jobs (Nix only, decided 2026-12-14).

## Acceptance criteria

- [x] Each install path is run from a clean clone and recorded.
- [x] README install steps match what was run.
- [x] `./scripts/check.sh` passes.

## Verification

```
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
- 2026-12-14: clean clone of `main` (ee86034): `nix build .#` succeeded in 14 min; the
  output holds `bin/ksic`, `share/applications/ksic.desktop` and
  `share/icons/hicolor/scalable/apps/ksic.svg`; `ksic --version` prints the version.
  `nix profile add` into a throwaway profile installs the binary and desktop entry.
  `nix run .# -- <vault>` launched under Xephyr and was still running at a 25 s timeout,
  with `ksic.log` written.
- 2026-12-14: `scripts/install.sh` did not install the desktop entry or icon, and
  `uninstall` deleted `~/.local/share/ksic`, which also holds the search indexes. It now
  writes the entry (with `Exec=` the full binary path, since launchers often lack
  `~/.local/bin`) and links the icon, and `uninstall` removes only what it installed.
  Install, update and uninstall were run against scratch `XDG_BIN_HOME`/`XDG_DATA_HOME`;
  a planted index file survived uninstall.
- 2026-12-14: README: `nix profile add` (with the older `install` alias noted) and the
  installer's desktop entry.

## Result

Done. All three Nix paths work from a clean clone, and the installer now installs and
removes the desktop entry and icon without touching the index.
