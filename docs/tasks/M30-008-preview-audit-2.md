---
id: M30-008
title: Second preview audit — calendar, tasks, projects and flow fixes
phase: M30
status: doing
depends_on: []
branch: "task/M30-008-preview-audit-2"
---

## Goal

Nothing a preview user does in calendar, tasks or projects destroys data silently, writes
the wrong thing, or ends in a dead end; the same action has the same name and safety on
every surface.

## Context

Preview plan ([plans/preview.md](../plans/preview.md)). A second read-only audit on
2026-12-14 (four parallel reviewers: tasks, calendar, projects, UI flow) produced ~50
findings after M30-006. This task fixes the data-loss, wrong-result and dead-end ones and
the cheap naming ones; feature-sized items go to the follow-up list in the Result.

## Scope

In: the items in the Log, each checked against the code before fixing.
Out: Obsidian Tasks fields (✅ 🛫 ➕ 🔁, `[/]` marks), Windows zone names, editing one
occurrence, nested-repo task ownership redesign — listed as known limits or follow-ups.

## Acceptance criteria

- [ ] Every fixed item has a test or is a one-line guard/label named in the Log.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo nextest run --workspace
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent: started; branch created.
