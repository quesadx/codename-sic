---
id: M16-005
title: UX consistency pass over labels and rows
phase: M16
status: doing
depends_on: [M16-004]
branch: task/M16-005-ux-consistency
---

## Goal

Names and row text mean the same thing wherever they appear, found by running each view
in Xephyr with a seeded vault.

## Scope

In: label and copy mismatches against DESIGN.md. Out: new features, behaviour changes to
filters, file watching, stack changes.

## Acceptance criteria

- [ ] The quick switcher and search hits hide the Markdown suffix.
- [ ] The palette names the capture prompt for what it takes (task or event).
- [ ] A Projects row labels its last-edit date.
- [ ] The event form's Date button aligns like its neighbours.
- [ ] `nix develop -c ./scripts/check.sh` passes.

## Log

- 2026-12-13 agent: started in worktree `ksic-m16-005`; Xephyr :197 with a seeded vault.
