---
id: M22-005
title: Hub section labels and Home first step
phase: M22
status: done
depends_on: [M22-004]
branch: main
---

## Goal

Close the inconsistencies a fresh Xephyr walk found after M22-004: a project hub whose
Repository section had no label and whose Progress line wrapped, and a Home with no next
step on an empty vault.

## Scope

In: `app-ui/src/shell/{home,projects}.rs`, their tests, `docs/DESIGN.md`, this task file.

Out: the Calendar category chip reads `All` on purpose (width at the minimum window, the
tooltip and menu name it); the hub's `Link repository` ghost button sits 10px inside the
section's left edge (kit button padding).

## Acceptance criteria

- [x] Hub Repository section sits under a `Repository` section label like Tasks, Events
      and Recent notes.
- [x] The hub Progress line is one truncated line, never two.
- [x] Home on a vault with no notes offers `New note`; it is absent once a note exists.
- [x] `cargo test -p app-ui --lib` green; Xephyr shots of both fixes.

## Log

- 2026-12-13 agent: walked Home, Tasks, Calendar, Projects, hub (repo and plain), Garden,
  palette, search and the event form at 1200x800 on a populated and an empty vault. The
  other views already followed the design rules.

## Result

Done. Tests: `home_of_an_empty_vault_offers_a_new_note_until_one_exists`; the hub test
now asserts `project-repository-heading`. Not re-walked at 640x480 (M22-004 did).
