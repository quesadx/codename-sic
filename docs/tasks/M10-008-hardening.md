---
id: M10-008
title: Hardening pass over the M10 changes
phase: M10
status: doing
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

- [ ] The merged project list keeps each legacy row paired with its own title and path
      when the index path order differs from the title order.
- [ ] A root project captures into the vault `Inbox.md` from the page and the palette,
      and neither creating nor marking another folder is allowed under it.
- [ ] Capture creates a missing target without overwriting a file that appeared after
      the existence check.
- [ ] A repo picker result applies only if the same project is still open.
- [ ] Moving to a dot or unnormalized folder path is refused or normalizes to the path
      the vault actually uses, so tabs and the workspace keep canonical paths.
- [ ] Switching vaults invalidates in-flight project, task and repo loads and clears the
      previous grouping.
- [ ] Trashing the open project refreshes the list instead of leaving the deleted row.
- [ ] A legacy project list test, a root-project capture test and a trash-refresh test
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

## Result

Pending.
