---
id: M12-004
title: Hardening pass over the M12 changes
phase: M12
status: doing
depends_on: [M12-001, M12-002, M12-003]
branch: task/M12-004-hardening
---

## Goal

Audit the M12 course-workspace changes and close the edge bugs the series left: link
navigation while a draft is open, links that leave the vault, dead links to notes the
vault does not list, and a stale calendar read after a vault switch.

## Context

- M12-001 added `open_event_link`; it does not guard the open event form and treats any
  false return from `open_vault_note` as a missing target, including a dirty-tab prompt.
- `CalendarEvent.link` is parsed from `.ics`, so a foreign or hand-edited file can carry
  an absolute or `..` path. The form refuses those, but the Day list did not.
- The form validated notes against the filesystem while the app opens them from
  `vault.notes`; ignored or hidden notes were accepted and then could not open.
- `nearest_project_folder` returned a nested marker the loader ignores as invalid.
- A vault switch did not invalidate an in-flight calendar load.
- M10 and M11 already had hardening passes (M10-008, M11-006, M11-007); M12 did not.

## Scope

In: `app-calendar/src/event.rs`, `app-ui/src/shell/{calendar,projects,vault,tests}.rs`,
`docs/PLAN.md`, this task file.

Out: new features, link pickers, multiple links, rename rewriting, git status.

## Acceptance criteria

- [ ] A link click while the event form is open refuses like every other navigation and
      does not hide the draft.
- [ ] A valid note link blocked by the dirty-tab replace prompt does not show the
      missing-target notice.
- [ ] Links that are absolute, contain `..`, backslashes or control characters are
      refused on read (open) as well as on write.
- [ ] Note links validate against the vault's note list, so the accepted target is one
      the app can open; folders still validate on disk.
- [ ] A folder link inside a nested, ignored project marker resolves to the loaded
      ancestor project.
- [ ] Switching vaults invalidates an in-flight calendar load.
- [ ] Tests cover the draft guard, the dirty prompt, traversal on open, note-list
      validation, the nested marker and the `%` round-trip; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-calendar
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: task cut from the M12 audit; branch `task/M12-004-hardening` off
  `main` (`0700fc9`). Full check on `main` before changes: 495 tests passed.

## Result

Pending.
