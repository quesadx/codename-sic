---
id: M8-016
title: Component hardening across the UI
phase: M8
status: done
depends_on: [M8-015]
branch: task/M8-016-ui-component-hardening
---

## Goal

Harden, slim and de-risk every UI surface in `app-ui/src/shell` without changing the
visual design, the keymap or any shared API. Each slice ran as one agent owning one set
of files, in its own worktree, so the work was parallel without file or API clashes.

## Context

The shell is one `impl Shell` split across sibling files. After the M8 feature run
(tabs, tree, palette, calendar, projects, pane rail) and two polish passes, the
remaining risk was local: latent state/focus bugs on transitions, per-frame
allocations, empty/error states that under-report, drifted duplicate builders, and
accessibility labels. Visual polish, the preview line guard and the settled performance
work (M8-003..M8-015) were not redone.

## Slices

| Slice | Files | Agent commit |
|---|---|---|
| editor | `editor.rs`, `format.rs` | `63622ce`, follow-up `e944ef4` |
| calendar | `calendar.rs`, `calendar_view.rs` | `4c55c3b` |
| projects | `projects.rs`, `panes.rs` | `aacc272` |
| palette | `palette.rs`, `content.rs` | `4b293a5` |
| chrome | `tabs.rs`, `top_bar.rs`, `status_bar.rs` | `8e8ac43` |
| nav | `sidebar.rs`, `tree.rs` | `79a05a9` |
| shell | `layout.rs`, `rows.rs`, `tasks.rs`, `render.rs`, `vault.rs`, `theme.rs`, `commands.rs` | `d82f6fd` |

## Scope

In: the slice files above, `app-ui/src/shell/tests.rs` (one appended block per slice),
this task file.

Out: `mod.rs` state, keymap and settings, new dependencies, theme tokens, new features
or shortcuts, visual redesign, the pinned `gpui-kit` internals, replacing the syntax
highlighter (`docs/archive/spikes/markdown-highlighter.md` stays proposed).

## Acceptance criteria

- [x] Every slice changed only its assigned files plus its appended `tests.rs` block.
- [x] Fixed defects are evidenced by a test; no existing test was modified.
- [x] Fixtures and element ids still satisfy the existing tests; no visual redesign.
- [x] `nix develop -c cargo test -p app-ui` passes: 188 lib tests.
- [x] `nix develop -c cargo clippy -p app-ui --all-targets -- -D warnings` passes.
- [x] `nix develop -c ./scripts/check.sh` passes on the merged branch.
- [x] X11 run: vault opens, tree and quick switcher filter over 5,000 notes, tasks
      pane loads 10,000 rows, calendar tab/grid/empty state and event form render, and
      the form's Cancel activates from the keyboard. Preview and projects were not
      reachable through this session's synthetic input (see Log); both are covered by
      the suite.
- [x] Follow-ups that need shared state or an API change are listed in the Result.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo clippy -p app-ui --all-targets -- -D warnings
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-016-ui-component-hardening` off `main` (M8-015);
  seven worktrees under `/tmp/opencode/sic-*`, one per slice. Each agent loaded the
  `gpui-kit`, `gpui-kit-design-guides` and `ponytail` skills and verified with a
  private `CARGO_TARGET_DIR` after the shared target dir was found to serve a foreign
  `app-ui` test binary across worktrees.
- 2026-12-09 editor `63622ce`: preview now reuses `app_core`'s frontmatter split (BOM,
  no `...` closer), counts rendered body lines only, reload refocuses the rebuilt
  editor, and note shortcuts stay inert behind the event form. Follow-up `e944ef4`:
  focus no longer stays on a hidden buffer while a keyboard/link open is loading or
  has failed.
- 2026-12-09 calendar `4c55c3b`: draft replacement refused from sidebar rows and
  header actions with the reason shown inside the form; Save/Delete/Cancel and the
  month arrows are real `Button`s (Delete now keyboard reachable); week labels name both
  years across New Year; no per-cell event `Vec` and no whole-shell notify per
  keystroke; ICS import checks the path before creating an empty `calendar/` folder.
  Fixed in `app-ui/src/calendar_view.rs` (the loader; no `shell/calendar_view.rs`
  exists).
- 2026-12-09 projects `aacc272`: follow-up refresh participates in `task_load_id` and
  re-clamps selection; a stale task index can no longer open another project's note;
  unknown statuses group under Todo; reloads keep the open dashboard instead of blanking
  it; the detail body id is per project so scroll does not leak; undated milestones show
  their selected state.
- 2026-12-09 palette `4b293a5`: New folder/New project commands open their prompts;
  a new query drops old hits and bumps `search_load_id`; a stale result cannot populate
  a reopened palette; the missing-index error wins over "Indexing…"; Enter with no rows
  keeps the palette; focus stays on the shell while a palette-opened note loads or
  fails; snippet join and config-dir stat moved off the per-frame path.
- 2026-12-09 chrome `8e8ac43`: pending caret matches the visible buffer, not `saved`;
  the view tab's strip menu closes the dashboard and disables note actions; the View
  menu is checked by pane alone and exposes `aria_selected`; external writes apply the
  preview line guard and clear a resolved conflict; dirty reads reuse the frame's
  settled flag; the timezone lookup runs only in the calendar pane.
- 2026-12-09 nav `79a05a9`: row and context-menu actions resolve the captured path, so
  a refresh cannot open another note; selection re-resolves by path after a refresh;
  creating a note in a folded folder unfolds it; folded state for deleted folders is
  pruned; a backlink missing from the cached listing still opens; visible rows carry a
  precomputed name/path instead of re-splitting and cloning per frame.
- 2026-12-09 shell `d82f6fd`: keyboard selection scrolls into view in Tasks and Agenda;
  agenda horizontal/page keys reach the calendar grid while vertical keys keep task
  navigation; backlink row and menu actions use the path; capture is blocked over an
  event draft; a vault switch resets tasks/follow-ups and invalidates in-flight loads;
  theme mono size matches the shell's base.
- 2026-12-09 agent: merged slices were rebased one by one; the only conflicts were the
  append-only test blocks, resolved as unions and rustfmt-verified. Integration suite
  `cargo test -p app-ui --lib`: 188 passed, 0 failed.
- 2026-12-09 agent: `scripts/check.sh` green on the merged branch (fmt, clippy, nextest,
  doctests, machete, deny, audit, task board, dependency policy); 11 allowed unmaintained
  advisories, unchanged.
- 2026-12-09 agent: X11 release-style smoke on the 5,000-note fixture under
  `env -u WAYLAND_DISPLAY`: tree, note tab, quick switcher filtering, tasks pane,
  calendar tab/grid/empty state, event form and keyboard Cancel all responded; the tab
  dirty dot and live word/char counts render. Synthetic function keys and some modifier
  combos were delivered as different keys by this Xwayland setup (F5 inserted a newline,
  Ctrl-Shift-B opened the new-note prompt), so preview and the projects pane were not
  re-verified by hand; their behaviour is covered by the suite. The fixture note on disk
  was not written (891 bytes, unchanged mtime) — the dirty buffer was killed unsaved.
- 2026-12-09 agent: follow-ups collected below; none requires a change to what shipped
  in this task.

## Result

Done. Seven file-disjoint slices hardened the shell with no shared-API or `mod.rs`
change and no dependency, keymap or visual change. The suite went from 154 to 188 lib
tests; the full quality gate passes on the merged branch.

The highest-value fixes were identity and staleness bugs, not cosmetics: tree and menu
actions now act on the note they show instead of a renumbered index; project Enter
cannot open another project's note; follow-up refreshes and task loads cannot overwrite
newer state or land on a switched vault; palette search cannot confirm a previous
query's hit; the preview line guard and conflict flag apply to external writes and
reloads; focus no longer stays on a hidden editor while a note loads or fails; and the
agenda's horizontal keys reach the calendar grid it shows.

Follow-ups that need shared state, a signature or a product decision (not done here):

- Month paging clamps the anchor day and never restores it; needs an intended-day field.
- Calendar reloads blank the grid while loading; needs a refreshing load state.
- The event form is not a focus trap; a shared modal pattern is needed.
- The right-side resize ignores the 2.125rem rail; needs a shared rail-width constant
  and a test update.
- A widened sidebar can clip content at the 640px window minimum.
- Follow-up refresh should carry the vault generation explicitly (the task-load id now
  covers the switch, but the race has no direct test).
- Per-frame dirty rope compares and per-frame task row models remain; both need
  `mod.rs` state.
- `rank_paths` clones every matching path before the top-100 slice; ranking indices
  would avoid it.
- Tab labels/status cells are rebuilt per frame; menu disabled state is visual only
  (no `aria_disabled` in GPUI); the note-mode toggle is click-only.
- A tab whose body is `Error` never retries the read; a transient read error is
  terminal until restart.
- Calendar import/export still parse and write on the UI thread.
- The syntax-highlighter replacement remains proposed in `docs/archive/spikes/markdown-highlighter.md`.
