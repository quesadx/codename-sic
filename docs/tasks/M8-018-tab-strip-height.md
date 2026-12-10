---
id: M8-018
title: Tab strip fills its height at every zoom
phase: M8
status: doing
depends_on: []
branch: task/M8-018-tab-strip-height
---

## Goal

The note tab strip is sized in rem, but `gpui-kit`'s `Tab` is a fixed 32 px tall. At any
zoom other than 1.0 the tab floats between two rem-sized bands of the strip background,
which read as a border above and below it. Size the strip and the note-mode toggle to the
kit's tab height so a tab fills the strip at every zoom.

## Context

- `Shell::tab_strip` (`app-ui/src/shell/tabs.rs`) sets `.h(rems(2.125))` on the `TabBar`
  and on the Raw/Preview mode toggle.
- `gpui-kit` 0.11.0 `TabVariant::height(Size::Medium)` is 32 px and ignores
  `window.rem_size()`; zoom changes rem (and the theme font size) only.
- At the 1.2 zoom this vault uses, the strip is 40.8 px: 4.4 px of bar background above
  and below the tab.

## Scope

In: `app-ui/src/shell/tabs.rs`, `app-ui/src/shell/tests.rs`, this task file.

Out: `gpui-kit` internals or pins, zoom behaviour, other chrome heights, theme tokens.

## Acceptance criteria

- [x] The selected tab fills the strip top to bottom at zoom 1.0 and 1.2 (X11
      screenshots).
- [x] The strip and the note-mode toggle are 32 px at any zoom.
- [x] A test pins the strip height to the kit's tab height.
- [x] `cargo test -p app-ui --lib` and `./scripts/check.sh` pass.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-018-tab-strip-height` off `main` (`dbfe983`), in its
  own worktree because another task (M8-017) was editing the shared tree.
  Reproduced on X11 at zoom 1.2: the alpha.md tab sat between two 4.4 px bands of
  `theme.sidebar`.
- 2026-12-09 agent: `TabBar` and the mode toggle now use `.h(px(32.))`, the kit's fixed
  tab height. The test pins the strip to 32 px and fails before the change (`34px` vs
  `32px`).
- 2026-12-09 agent: X11 screenshots at zoom 1.0 and 1.2 (`/tmp/opencode/sic-tabtest/`):
  the selected tab runs from the top edge of the strip to the hairline at the bottom,
  with no band above or below.
- 2026-12-09 agent: `cargo test -p app-ui --lib`: 193 tests; `./scripts/check.sh` green
  (fmt, clippy, nextest, doctests, machete, deny, audit, task board, dependency policy).

## Result

Done. The strip and the note-mode toggle now match the kit Tab's fixed 32 px height, so
at the app's 1.2 zoom the active tab fills the strip instead of sitting between two
4.4 px bands of bar colour. The regression test pins the strip height and fails against
the old rem sizing (34 px at zoom 1.0).

Ceiling: the kit's tab height does not scale with zoom, so labels grow inside a fixed
32 px box; the `shortcut:` comment marks it and the M9-002 `gpui-kit` upgrade is the
place to revisit.
