---
id: M19-001
title: Event links follow renames and moves
phase: M19
status: done
depends_on: []
branch: task/M19-001-event-links-follow-renames
---

## Goal

Rename a linked note or folder and its event still opens it.

## Scope

In: `CalendarFile::retarget_links`, `CalendarStore::retarget_links`, the call in
`retarget_entry`, D-0052 (amends D-0040, D-0042). Out: note-side event list (M19-002).

## Acceptance criteria

- [x] Renaming a note rewrites exact event links to it; renaming a folder rewrites nested
      ones; a sibling with the same prefix (`CS1010` vs `CS101`) is untouched.
- [x] A failure is named in the notice; the rename stays done.
- [x] `./scripts/check.sh` green.

## Log

- 2026-12-13 agent: started.
- 2026-12-13 agent: rename/move calls `CalendarStore::retarget_links` after the file move,
  beside the project registry retarget; failures join the existing notice. Tests:
  `retargeting_moves_exact_and_nested_links_only`, `rename_moves_event_links_with_the_note_and_its_folder`.
  `./scripts/check.sh` green.

## Result

Event links follow note and folder renames and moves (D-0052).
