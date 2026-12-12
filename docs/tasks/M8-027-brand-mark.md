---
id: M8-027
title: Brand mark and a separate setup window
phase: M8
status: done
depends_on: []
branch: task/M8-027-brand-mark
---

## Goal

The app carries the ksic pixel mark, the brand assets move into
`resources/branding/ksic/`, and a first run opens a small setup window instead of
building the shell.

## Context

- M8-025 put vault setup inside the shell; that made the first run pay for the rail,
  sidebar, index and watcher before there was anything to show.
- The repository had one hand-drawn icon, `resources/ksic.svg`, with no wordmark, no
  light/dark variant and no packaging source.

## Scope

In: `app-ui/src/onboarding.rs` (new), `app-ui/src/lib.rs`, `app-ui/src/shell/*` (the
old in-shell onboarding and the no-vault content state), `app-ui/assets/icons/ksic-mark.svg`,
`resources/branding/ksic/`, `flake.nix`, `docs/DESIGN.md`, `docs/PRODUCT.md`, this task
file.

Out: the palette's one-line entry, the config-folder link's behaviour, macOS/Windows
packaging (still post-v1), every other surface.

## Acceptance criteria

- [x] A vault-less start opens a 720×600 setup window (min 560×520): 36px mark and
      lowercase `ksic`, title, one sentence, Create vault, Open folder, config link.
- [x] Choosing a vault saves it to settings, opens the 1200×800 workspace and closes
      setup; a saved vault still starts straight into the workspace.
- [x] The mark renders through `currentColor`, so one asset serves both themes.
- [x] `flake.nix` installs the packaging icon from the branding folder.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
      pass.
- [x] Xephyr evidence at 720×600, 560×520 and 1200×800 recorded.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-11 agent: branch `task/M8-027-brand-mark`. Moved setup out of the shell into
  `app-ui/src/onboarding.rs`; `lib.rs` now routes a vault-less start to the setup window
  and hands the chosen vault to `open_workspace`, which closes setup only after the
  workspace window is up.
- 2026-12-11 agent: the shell keeps a neutral "No vault open" content state with the
  File menu's way in, instead of a second copy of the form.
- 2026-12-11 agent: added the brand mark as `app-ui/assets/icons/ksic-mark.svg`
  (`currentColor`, from `mark_white`); `resources/ksic.svg` is replaced by
  `resources/branding/ksic/original/vector/ksic_original.svg` for packaging.
- 2026-12-11 agent: rasters, PDF/EPS exports and the favicon set are ignored rather
  than tracked; the three vector marks and `icons/` stay.
- 2026-12-11 agent: `cargo test -p app-ui` green; `xephyr` shots at 720×600 light and
  dark, 560×520 minimum, and the 1200×800 workspace after setup.
- 2026-12-11 agent: `nix develop -c ./scripts/check.sh` green. `graphify . --update`
  regenerated the code graph; its doc extraction was skipped for lack of an API key.

## Result

Setup is its own small window, so a first run costs one form and the shell is built
only once there is a vault to show. The mark is one `currentColor` SVG used in both
themes, packaging reads the branded vector, and the repository no longer carries a
one-off icon at the root.
