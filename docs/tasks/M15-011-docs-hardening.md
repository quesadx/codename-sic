---
id: M15-011
title: Docs and hardening
phase: M15
status: done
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

Out: new features and scope growth; anything deferred in `docs/archive/plans/overhaul.md`.

## Acceptance criteria

- [x] PRODUCT, DESIGN, README and PLAN match the shipped behaviour; no doc mentions
      lenses, a six-cell rail or `_project.md` as a marker.
- [x] The release note names the `_project.md` change and the durable `.ksic/` files.
- [x] Old action names still resolve through aliases.
- [x] A hardening pass over Tasks, Calendar, Projects, hub, Home and the right panel
      records its findings and fixes in the log.
- [x] The M15 gate walkthrough is recorded: first open lands on Home; `Call mom fri`
      shows in Today/Upcoming; `Exam fri 14:00-16:00` in a course note makes a linked event
      in Calendar and the hub; a created project shows its hub; Tasks, Calendar and a
      project open side by side without losing the note; no `calendar/` or `.ksic/` in
      the tree, Garden or search; no ksic-created marker in any project folder; a repo
      project plus capture and hub **New task** leave `git status` clean; tabs restore.
- [x] `/graphify . --update` was run.
- [x] `nix develop -c ./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-12 agent: task written from `docs/archive/plans/overhaul.md`.
- 2026-12-12 agent: rewrote DESIGN Structure (rail, tabs, sidebar, right panel, Home, Tasks, capture, Calendar,
  hub; new Storage section), PRODUCT, README, PLAN and the release note (`docs/RELEASE.md`: `_project.md`
  discarded, durable `.ksic/` files). No doc mentions lenses, a six-cell rail or a marker.
- 2026-12-12 agent: keymap aliases: no action was renamed in M15. The 13 configurable ids
  (`palette::OpenNotes` ... `palette::Quit`) are byte-identical to the base, so old keymaps resolve as is and
  no alias table was added (it would be dead code). Links never had an action.
- 2026-12-12 agent: hardening pass found one defect, fixed: the tree menu and palette prompt said "Use as
  project" while the command list and Projects view said "Use folder as project"; all now use the latter.
  Found and filed (M16-001): the UI has no file watcher, so notes created outside the app need a restart.
  Tests still cover stale loads, empty/error states and narrow widths per task (M15-004...010).
- 2026-12-12 agent: gate walkthrough on a fresh vault in Xephyr (:177, 1440x900, shots in the session scratchpad):
  1. First open lands on Home, empty tree: pass.
  2. `ctrl-n` `Call mom fri` writes `- [ ] Call mom 📅 2026-12-18` to `Inbox.md`; Tasks > Upcoming lists it: pass.
  3. In `Semester/Compilers/Week 3.md`, `Exam fri 14:00-16:00` previews `Event - Fri 18 Dec 14:00-16:00` and writes
     an `.ics` with `X-SIC-LINK:Semester/Compilers/Week 3.md`; it shows in the Calendar tab (Fri 18) and the
     Compilers hub Events: pass.
  4. Tree menu **Use folder as project** adds `.ksic/projects.json`; the hub shows description, tasks, events,
     recent notes and Link repository: pass.
  5. Home, Tasks, note, hub, Projects and Calendar sit as tabs together; the open note stays: pass.
  6. The tree, search (`SUMMARY` finds nothing) show no `calendar/` or `.ksic/`; no `_project.md` or other
     marker anywhere in the vault: pass.
  7. A `git init` folder is a repository project; capture from its README went to the vault inbox and hub
     **New task** also went to the inbox; `git status` stayed clean and the hub read `main - clean`: pass.
  8. Restarting twice restored the same tabs, order, active tab and Tasks filter: pass.
- 2026-12-12 agent: `/graphify . --update` run; `nix develop -c ./scripts/check.sh` green.

## Result

PRODUCT, DESIGN, README, PLAN and the release note describe the overhauled app, and the M15 gate walkthrough
passes end to end. One label inconsistency fixed; the missing file watcher is filed as M16-001. D-0045,
D-0047 and D-0048 are still `proposed` and need the user's acceptance.
