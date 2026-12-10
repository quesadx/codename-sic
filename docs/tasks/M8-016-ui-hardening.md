---
id: M8-016
title: Component hardening across the UI
phase: M8
status: doing
depends_on: [M8-015]
branch: task/M8-016-ui-component-hardening
---

## Goal

Harden, slim and de-risk every UI surface in `app-ui/src/shell` without changing the
visual design, the keymap or any shared API. Each slice is owned by one agent and one
set of files so the work can run in parallel without file or API clashes.

## Context

The shell is one `impl Shell` split across sibling files. After the M8 feature run
(tabs, tree, palette, calendar, projects, pane rail) and two polish passes, the
remaining risk is local: latent state/focus bugs on transitions, per-frame allocations,
empty/error states that under-report, duplicated builders that have drifted, and
accessibility labels. Visual polish, the preview line guard and the performance work
are settled in M8-003..M8-015 and must not be redone.

## Slices

| Slice | Files | Surface |
|---|---|---|
| calendar | `calendar.rs`, `calendar_view.rs` | month/week grid, event form, keyboard nav, ICS load |
| nav | `sidebar.rs`, `tree.rs` | rail, notes tree, folders, context menus, empty states |
| projects | `projects.rs`, `panes.rs` | project detail, board, timeline, pane switching |
| chrome | `tabs.rs`, `top_bar.rs`, `status_bar.rs` | tab strip, menus, zoom, status, dirty dot |
| palette | `palette.rs`, `content.rs` | quick switcher, commands, search, capture prompts |
| editor | `editor.rs`, `format.rs` | editor state, preview sync/guard, format helpers |
| shell | `layout.rs`, `rows.rs`, `tasks.rs`, `render.rs`, `vault.rs`, `theme.rs`, `commands.rs` | root render, row builders, task pane, layout math, theme |

## Scope

In: the slice files above, `app-ui/src/shell/tests.rs` (append-only test blocks), this
task file.

Out: `mod.rs` state, keymap and settings, new dependencies, theme tokens, new
features or shortcuts, visual redesign, the pinned `gpui-kit` internals, replacing the
syntax highlighter (`MARKDOWN_HIGHLIGHTER.md` stays proposed).

## Rules handed to every slice agent

Each agent works in its own worktree on `task/M8-016-<slice>`, loads the `gpui-kit`,
`gpui-kit-design-guides` and `ponytail` skills, and may edit only its slice files plus
an appended test block. No new state, no changed shared signature, no `mod.rs` edit.
Every non-trivial fix carries a test. A fix that needs shared state or an API change is
reported as a follow-up, not forced.

## Acceptance criteria

- [ ] Every slice changes only its assigned files plus an appended `tests.rs` block.
- [ ] Fixed defects are evidenced by a test; existing tests are unmodified.
- [ ] Fixtures and element ids still satisfy the existing tests; no visual redesign.
- [ ] `nix develop -c cargo test -p app-ui` passes after all merges (154+ tests).
- [ ] `nix develop -c cargo clippy -p app-ui --all-targets -- -D warnings` passes.
- [ ] `nix develop -c ./scripts/check.sh` passes on the merged branch.
- [ ] X11 run: vault opens, tree/tab/palette/preview/calendar/projects each respond,
      no visible regression against the pre-batch screenshots.
- [ ] Follow-ups that needed shared state or API changes are listed in the Result.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo clippy -p app-ui --all-targets -- -D warnings
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-016-ui-component-hardening` off `main` (M8-015);
  seven worktrees created under `/tmp/opencode/sic-*`, one per slice.

## Result

(To be written after the merges.)
