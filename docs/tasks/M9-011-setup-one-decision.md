---
id: M9-011
title: Setup screen as one decision
phase: M9
status: done
depends_on: [M9-008]
branch: task/M9-011-setup-one-decision
---

## Goal

The first-run setup screen reads as one decision — name the vault, then create it or
open an existing folder — instead of two competing sections.

## Context

- M9-007/M9-008 gave setup a brand panel and a form, but split the content into
  "Create a vault" and "Open an existing folder" under a 1px `or` rule, with two
  action rows and two headings for one choice.
- The type scale was 14px for controls but labels were a mix of 12px metadata steps,
  and the location path stayed muted even once chosen.

## Scope

In: `app-ui/src/onboarding.rs`, `docs/DESIGN.md`, this task file.

Out: window size, vault creation and picker behaviour, settings writes, the workspace
window.

## Acceptance criteria

- [x] The content pane has one form (Vault name, Location) and one action row: ghost
      **Open folder…** before the primary **Create vault**; the section headings and
      the `or` rule are gone.
- [x] A refusal from either path renders under the action row; the create refusal still
      clears on the next edit.
- [x] Copy is one body line, type stays on the 14px/12px steps, and a chosen location
      reads as primary text.
- [x] **Open config folder** sits at the column's foot on the brand panel's foot line.
- [x] The distilled form fits the 560×480 minimum without scrolling.
- [x] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh` pass.
- [x] Xephyr evidence at 720×600 dark and light, 1000×740, 560×480, refusal and hover.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: branch `task/M9-011-setup-one-decision`. Removed the
  `Create a vault` / `Open an existing folder` headings, the `or` rule, the Obsidian
  sentence and the three-line brand footnote. The body is one line, the form is the
  create path, and its action row puts ghost **Open folder…** (the platform picker)
  before primary **Create vault**.
- 2026-12-12 agent: both refusals share one `refusal` helper and render under the
  action row; the Location field uses the same `field` helper as the name field and a
  chosen path takes the primary text colour. **Open config folder** moved from the
  pane's trailing corner to the column's foot at the brand panel's foot baseline.
- 2026-12-12 agent: the minimum-size test now asserts the form fits 560×480 instead of
  overflowing it. `cargo test -p app-ui` green (294 passed) and `./scripts/check.sh`
  green.
- 2026-12-12 agent: Xephyr captures `/tmp/opencode/setup-final.png`, `setup-light.png`,
  `setup-wide.png`, `setup-min.png`, `setup-error.png`, `setup-hover.png`; reviewed
  the 720×600 dark frame. Under Xephyr the platform folder picker needs
  xdg-desktop-portal and hangs, so the open refusal is covered by the same helper and
  test as the captured create refusal; the config-folder click and a synthetic Tab
  walk were not delivered by Xephyr.

## Result

Setup is now one form with one decision: name the vault, then Create vault or
Open folder…, with any refusal in one place under the row. The screen lost two
headings, a rule and four lines of copy without losing a path, and the config link
lines up with the brand panel's foot instead of floating in a corner.
