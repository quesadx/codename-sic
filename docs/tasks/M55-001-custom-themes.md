---
id: M55-001
title: Custom themes
phase: M55
status: done
depends_on: []
branch: task/M55-001-custom-themes
---

## Goal

Make the whole app themeable: 373 bundled base16 schemes plus a user's own files, chosen
from View or the command palette with a live preview, introduced in the welcome guide,
and explained in Help. Every scheme has to read well and look like ksic, not like a
recoloured template.

## Context

- [M8-013](M8-013-theme-toggle.md) added the dark/light switch; the palette lived as two
  hand-written blocks in `app-ui/src/theme.rs`.
- Source: tinted-theming/schemes, branch `spec-0.11`, `base16/` (MIT).
- Palette helpers: `Command::on_select` (preview as the highlight moves) and
  `CommandGroup` in gpui-kit 0.13.

## Scope

In:

- `scripts/themes.py` packs the schemes into `app-ui/assets/themes/` (`colors.bin`,
  `names.txt`, `CREDITS.md`).
- `app-ui/src/theme/scheme.rs` (data, base16 YAML, palette derivation),
  `theme/user.rs` (user folders), `theme.rs` (apply a scheme to every kit colour role).
- `app-runtime`: `Theme::Named`, `theme_dirs`, `create_theme_file`.
- Shell: `themes.rs` (picker, preview, save/restore, guide), View > Theme…, palette
  commands, Help > Create a theme, welcome step 4.
- Docs: DESIGN (Themes), ARCHITECTURE, README, PLAN.

Out:

- Following the OS appearance; an in-app colour editor; user themes on the web build
  (no config folder there); drawing page colours (they are file content).

## Acceptance criteria

- [x] All 373 bundled schemes load from two read-only assets with no startup parsing.
- [x] Every scheme derives a palette where text reads (4.5:1) on every surface it sits
      on, hairlines and hover/active steps show, and the variant matches the page.
- [x] View > Theme… and the `Choose theme` command open one picker: moving the
      highlight previews, Enter saves to `settings.json`, Escape restores.
- [x] A user's base16 file in `<config>/themes/` or `<vault>/.ksic/themes/` is listed,
      previewed and saved the same way; a broken file is named, not fatal.
- [x] The welcome guide has a Themes step (Dark | Light, twelve named themes, Browse
      all); Help > Create a theme explains the format and starts a file.
- [x] An unknown saved theme falls back to dark; old `dark` / `light` settings work.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui -p app-runtime
nix develop -c ./scripts/check.sh
scripts/ui.sh up; key ctrl+shift+p; type "choose theme"; ...
```

## Log

- 2026-12-18 agent: branch `task/M55-001-custom-themes`. `scripts/themes.py` packs 373
  schemes at tinted-theming/schemes `6f92e2d`: 11 colour roles each (the ones ksic
  reads), 33 bytes a record, 12,309 B of colours plus 5,369 B of names. Light/dark is
  derived from the page's luminance (the script asserts it matches every scheme's
  declared variant).
- 2026-12-18 agent: the first full-set contrast test found the real problems: selection
  colours text cannot read on (73 schemes) and mid-gray selections that cap text at 4.0
  (2 schemes). Fixed in `derive` (selection must let text reach AA, else a tint of the
  blue); the test now holds for all 373.
- 2026-12-18 agent: `cargo test -p app-ui -p app-runtime` green (new: scheme data,
  YAML round-trip proptest, parser never panics, user folders, picker preview/restore/
  save, every scheme paints with nothing of the last one left over, guide file
  creation, welcome step).
- 2026-12-18 agent: Xephyr (`scripts/ui.sh`, 1280x800): picker over Built in/Dark with
  the check on the saved theme; arrow keys previewed 3024 live; Solarized Light on a
  note, the calendar, menus and dialogs; Dracula on the Garden; Black Metal and Windows
  High Contrast on a note; welcome step 4; Create a theme dialog. `settings.json` held
  `"theme": "dracula"` after Enter. (`ui.sh up` recopies the example vault, so a restart
  through it cannot show persistence; the unit test does.)
- 2026-12-18 agent: follow-ups from review: the Garden Legend list starts 16px below its
  bar (the first flower head rose into the hairline); the welcome and Create a theme
  dialogs read their fill every frame, so a theme chosen inside the guide repaints the
  dialog (it kept the dark fill of the theme it opened in). Checked in Xephyr with
  Rosé Pine Dawn.

## Result

Done. ksic ships 373 themes beside its own two, chosen from View > Theme…, the command
palette (`Choose theme`, `Create a theme`) or the welcome guide's new fourth step, each
previewed live while the highlight moves. The bundled set is 17.7 KB in two read-only
assets read by offset, so it costs no startup work and no heap, and the picker's rows
are built only when it opens. A scheme gives eleven colours; `derive` makes every role
from them and guarantees contrast by construction, checked for all 373 in a test.
Users add themes as base16 YAML files (their config folder or a vault's `.ksic/themes`);
Help > Create a theme explains the format and starts a file from the theme in use.

Accepted limits: the picker rows are rebuilt from disk each time it opens (a few files);
the 256-file cap per folder is marked `shortcut:` in `theme/user.rs`; ksic dark/light
remain hand-tuned and are not derived from a scheme.
