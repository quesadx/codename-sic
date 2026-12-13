# D-0052: Event links follow renames and moves

- Status: accepted (student-fit plan, 2026-12-13)
- Date: 2026-12-13
- Task: M19-001
- Amends: D-0040, D-0042

## Context

D-0040 kept `X-SIC-LINK` stale on rename or move; D-0042 then made note links follow.
Two link kinds behaved differently: renaming a course note kept its wikilinks valid and
orphaned its exam event.

## Decision

Renaming or moving a note or folder rewrites every event `X-SIC-LINK` that names it or
lies inside it, in the same pass as note links and project entries. A trailing slash on a
folder link is kept. The rewrite goes through the store's hash check; a failure is
reported in the rename notice and does not undo the rename (as for note links).

## Consequences

A rename reads every `.ics` once. Files with no matching link are not rewritten.
Links to paths the vault no longer lists still show as stale, as before.
