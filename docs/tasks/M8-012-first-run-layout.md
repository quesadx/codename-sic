---
id: M8-012
title: First-run layout
phase: M8
status: done
depends_on: [M8-011]
branch: task/M8-012-first-run-layout
---

## Goal

Make the first run one surface instead of a shell with a dead panel: with no vault
open and no vault-open error, the rail and sidebar are absent, the empty state is
centred in the window, and "Choose vault folder…" is the one leading action against
the ghost "Open config folder". A vault-open error keeps the sidebar so its message
stays visible.

## Context

- Layout pass over the shell with `impeccable layout`, run under X11/Xvfb at
  1200×798, 640×480 and 1198×800 (1×), plus the 1.62× Wayland capture.
- The other surfaces pass the audit: 34px top bar/rail/tab strip, 26px rows and
  status bar, folder and note labels share one text column (2px glyph bearing
  only), the calendar grid fills its pane exactly, and headers wrap at the 640px
  minimum instead of clipping. No change is needed there.
- The empty state currently repeats "No vault open" in the sidebar and content, and
  the primary action sits 141px left of the window centre. M8-010 already hides the
  rail when no vault is open; the sidebar was left as dead space.
- The calendar's empty state already uses a bordered action (`calendar-empty-new`);
  the vault state's bordered action brings the two first-run/empty actions to the
  same weight.

## Scope

In: `app-ui/src/shell/render.rs`, `app-ui/src/shell/content.rs`,
`app-ui/src/shell/tests.rs`, `docs/DESIGN.md`, this task file.

Out: the no-vault error state, the status bar text, the top bar, the View menu's
sidebar toggle, any other surface.

## Acceptance criteria

- [x] With no vault and no error the sidebar is not rendered, the rail is absent and
      the content empty state is centred in the window.
- [x] A missing vault keeps the sidebar error and its recovery message.
- [x] "Choose vault folder…" is a bordered small button; "Open config folder" stays
      ghost.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh`
      pass.
- [x] X11 evidence at 1200×798 and 640×480 recorded.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-012-first-run-layout`; audit completed
  (Notes, Tasks, Agenda, Calendar empty/month, project list/dashboard, preview,
  palette, no-vault and missing-vault states at 1200×798, 640×480 and 591×650).
  Everything outside the first run held: grid, wrapping, truncation and the 34/26px
  rhythm all matched DESIGN.md.
- 2026-12-09 agent: implemented the first-run surface: the shell skips the sidebar
  when there is no vault and no vault-open error, the rail stays hidden with it, and
  "Choose vault folder…" is now the bordered action against the ghost
  "Open config folder". Updated `shell_renders_its_regions_and_empty_state` and
  moved `view_menu_hides_panels_and_moves_the_sidebar` onto a fixture vault, because
  the sidebar is now only real with a vault.
- 2026-12-09 agent: X11 evidence under Xvfb (`:99`, lavapipe): `new-novault.png`
  (1198×800, one centred surface, bordered primary), `new-novault-min.png`
  (640×480, actions fit), `new-vault-error.png` (missing vault keeps the sidebar
  error), `new-vault-open.png` (vault state unchanged). Files:
  `/tmp/opencode/layout-run/`.

## Result

Done. The first run is now one surface: with no vault and no vault-open error the
shell skips the rail and sidebar, so the vault empty state sits at the window centre
and "Choose vault folder…" leads as the bordered action against the ghost "Open config
folder". A vault-open error still renders the sidebar so its message stays visible; an
open vault renders exactly as before. The audit found no other shell layout defect:
the 34px bars, 26px rows, shared tree text column, the calendar grid fill and the
header wrap at 640 all hold. Accepted limit: month-grid event labels ellipsize hard at
the 640px minimum, since seven columns in a 358px content pane cannot show more.
