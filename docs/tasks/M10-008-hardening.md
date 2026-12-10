---
id: M10-008
title: Hardening pass over the M10 changes
phase: M10
status: done
depends_on: [M10-001, M10-002a, M10-002b, M10-003, M10-004, M10-005, M10-006, M10-007]
branch: task/M10-008-hardening
---

## Goal

Fix the code smells and edge cases left by the M10 folder-project, task and workspace
work without adding features: a stable merged project list, root-project capture and
nesting rules, writes that refuse a stale target, and load results that cannot land in a
different vault.

## Context

- M10 merged as one large change across `app-projects`, `app-core` and the shell; the
  gate is met, so this is a hardening task like M8-005 and M8-016.
- The folder model allows the vault root to be a project. Several actions still build
  `"{folder}/Inbox.md"` directly and break for that empty folder.
- `Projects` builds its order from unsorted legacy rows and then sorts them separately.
- `open_vault_at` resets tabs and tasks but not project, group or repo loads.

## Scope

In: `app-projects/src/lib.rs`, `app-ui/src/shell/{commands,palette,panes,projects,tasks,tree,vault,tests}.rs`,
`docs/PLAN.md`, this task file.

Out: new product features, the M9 stack, docs beyond the plan line and task log.

## Acceptance criteria

- [x] The merged project list keeps each legacy row paired with its own title and path
      when the index path order differs from the title order.
- [x] A root project captures into the vault `Inbox.md` from the page and the palette,
      and neither creating nor marking another folder is allowed under it.
- [x] Capture creates a missing target without overwriting a file that appeared after
      the existence check.
- [x] A repo picker result applies only if the same project is still open.
- [x] Moving to a dot or unnormalized folder path is refused or normalizes to the path
      the vault actually uses, so tabs and the workspace keep canonical paths.
- [x] Switching vaults invalidates in-flight project, task and repo loads and clears the
      previous grouping.
- [x] Trashing the open project refreshes the list instead of leaving the deleted row.
- [x] A legacy project list test, a root-project capture test and a trash-refresh test
      cover the fixes; `cargo test -p app-projects`, `cargo test -p app-ui --lib` and
      `./scripts/check.sh` pass.

## Verification

```
nix develop -c cargo test -p app-projects
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-10 agent: started; branch created. Reviewing the M10 diff for stale-index,
  root-project and load-race edges.
- 2026-12-10 agent: review found the merged list building legacy order keys before
  sorting the legacy rows, so a path order that differed from the title order showed
  another project's title and path. Fixed by sorting the stored rows first.
- 2026-12-10 agent: root projects exposed `"{folder}/Inbox.md"` targets in the page and
  palette (`/Inbox.md`), and neither `create` nor Use as project checked the vault-root
  marker. Both now use the shared join and refuse nesting under the root.
- 2026-12-10 agent: capture now creates a missing target with `create_note` instead of
  `write_note`, a repo picker result is ignored unless its project is still open, and
  Move to folder rejects dot/empty segments so remapped tabs keep canonical paths.
- 2026-12-10 agent: switching vaults now bumps the project and repo load ids, clears the
  old grouping and repo state; trashing the open project refreshes the list; due-date
  commands appear only when the selected task exists.
- 2026-12-10 agent: removed the duplicate repository path line and made the name checks
  reject backslashes on every platform.
- 2026-12-10 agent: tests: `cargo test -p app-projects` (19), `cargo test -p app-ui
  --lib` (211), and `./scripts/check.sh` green (477 workspace tests).
- 2026-12-10 agent: `graphify . --update` needs an LLM key for the doc corpus here;
  `graphify . --update --code-only` refreshed the code graph (2867 nodes).
- 2026-12-10 agent: final audit: a vault switch also clears the visible task and project
  error lines; `switching_vault_drops_old_tasks` asserts both are gone.

## Result

Done. The M10 surfaces now handle root projects, legacy ordering, stale load results,
capture races and normalized moves correctly. The new regression tests cover legacy
row pairing, root-project capture from the page and palette, and the project list after
trashing the open project; the full check is green. A final audit also clears stale task
and project messages when the vault changes. No follow-up tasks were needed.
