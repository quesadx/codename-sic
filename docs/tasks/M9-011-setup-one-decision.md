---
id: M9-011
title: Setup screen as one decision
phase: M9
status: doing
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

- [ ] The content pane has one form (Vault name, Location) and one action row: ghost
      **Open folder…** before the primary **Create vault**; the section headings and
      the `or` rule are gone.
- [ ] A refusal from either path renders under the action row; the create refusal still
      clears on the next edit.
- [ ] Copy is one body line, type stays on the 14px/12px steps, and a chosen location
      reads as primary text.
- [ ] **Open config folder** sits at the column's foot on the brand panel's foot line.
- [ ] The distilled form fits the 560×480 minimum without scrolling.
- [ ] `nix develop -c cargo test -p app-ui` and `nix develop -c ./scripts/check.sh` pass.
- [ ] Xephyr evidence at 720×600 dark and light, 1000×740, 560×480, refusal and hover.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```
