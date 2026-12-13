---
id: M15-011
title: Docs and hardening
phase: M15
status: doing
depends_on: [M15-008, M15-009, M15-010]
branch: task/M15-011-docs-hardening
---

## Goal

The product docs describe the overhauled app, the new surfaces are hardened, and the M15
gate is checked end to end.

## Context

- PRODUCT, DESIGN, README and PLAN still describe lenses, six rail cells, `_project.md`
  and a disposable `.ksic/`. DESIGN's Structure section and "delete every `.ksic/` file"
  rule are rewritten (D-0045, D-0048).
- The release note says non-repo folders that were projects only through `_project.md`
  must be re-added with **Use folder as project** (D-0046).
- Keymap aliases keep old action names working.

## Scope

In: PRODUCT, DESIGN, README, PLAN and the release note; keymap aliases; a hardening pass
over the new surfaces (stale loads, empty and error states, keyboard reach, narrow
widths); `/graphify . --update`; the gate walkthrough.

Out: new features and scope growth; anything deferred in `docs/plans/overhaul.md`.

## Acceptance criteria

- [ ] PRODUCT, DESIGN, README and PLAN match the shipped behaviour; no doc mentions
      lenses, a six-cell rail or `_project.md` as a marker.
- [ ] The release note names the `_project.md` change and the durable `.ksic/` files.
- [ ] Old action names still resolve through aliases.
- [ ] A hardening pass over Tasks, Calendar, Projects, hub, Home and the right panel
      records its findings and fixes in the log.
- [ ] The M15 gate walkthrough is recorded: first open lands on Home; `Call mom fri`
      shows in Today/Upcoming; `Exam fri 14:00-16:00` in a course note makes a linked event
      in Calendar and the hub; a created project shows its hub; Tasks, Calendar and a
      project open side by side without losing the note; no `calendar/` or `.ksic/` in
      the tree, Garden or search; no ksic-created marker in any project folder; a repo
      project plus capture and hub **New task** leave `git status` clean; tabs restore.
- [ ] `/graphify . --update` was run.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/plans/overhaul.md`.
