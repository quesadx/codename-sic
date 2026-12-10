---
id: M8-024
title: Action results as a window toast
phase: M8
status: doing
depends_on: []
branch: task/M8-024-action-toast
---

## Goal

Notes-pane and vault action results leave the pane header and become the window's one
toast: square, bottom-right above the status bar, on the popover fill with a hairline.
A confirmation stays muted, drains a 2px bar and leaves after four seconds; a refusal
stays red and visible until the next action.

## Context

- M8-017 introduced `Notice` and placed it inline at the top of the Notes pane
  (`tree-message`). It explicitly excluded toasts and auto-dismiss timers.
- DESIGN.md's action-result rule described the inline form only. The notice is a
  transient result, not pane content, so it should not displace the tree or disappear
  with an empty pane.
- The same state carries create, rename, trash and vault outcomes; moving the renderer
  to the window keeps one path for all of them.

## Scope

In: `app-ui/src/shell/mod.rs`, `app-ui/src/shell/render.rs`,
`app-ui/src/shell/tree.rs`, `app-ui/src/shell/vault.rs`,
`app-ui/src/shell/tests.rs`, `docs/DESIGN.md`, this task file.

Out: OS notifications, an exit fade, restyling other panes' messages, theme tokens,
toast commands.

## Acceptance criteria

- [x] Action results render as a square bottom-right toast on the popover fill with a
      hairline border and 12px text, above the status bar when it is shown.
- [x] An Info toast fades and slides in over 140ms, drains a 2px bar, and clears after
      four seconds.
- [x] A Danger toast is red, has no bar, and stays until another notice replaces it.
- [x] A stale dismissal timer cannot clear a newer notice.
- [x] Vault-open successes and errors use the same toast; prompt footers keep the
      inline notice.
- [x] The toast is labelled for accessibility with `Role::Status` or `Role::Alert`.
- [x] Tests cover placement, auto-hide, refusal persistence, and the empty-tree case;
      `cargo test -p app-ui` passes.
- [x] `nix develop -c ./scripts/check.sh` passes.
- [x] X11 runs in dark and light confirm the toast, bar drain and dismissal.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-024-action-toast`.
- 2026-12-09 agent: added `NOTICE_DURATION`/`NOTICE_ENTER_DURATION` and
  `Shell::show_notice`, which schedules an Info dismissal behind a sequence guard and
  leaves Danger up.
- 2026-12-09 agent: added `notice_toast` in `shell/render.rs`; removed the
  `tree-message` header from `notes_body`.
- 2026-12-09 agent: routed rename, trash, calendar-guard and vault notices through
  `show_notice`; palette footers still use `inline_notice`.
- 2026-12-09 agent: replaced the pane-header rule in `docs/DESIGN.md` with the toast
  rule; kept the inline form for prompt footers.
- 2026-12-09 agent: `cargo test -p app-ui` 198 passed; full `scripts/check.sh` green.
- 2026-12-09 agent: X11 run, dark and light, confirmed the toast at bottom-right, the
  draining bar and the four-second dismissal; screenshots in
  `/tmp/opencode/sic-notice/`.
- 2026-12-09 agent: `graphify . --update --code-only` re-indexed the Rust files; the
  semantic update still needs an API key, so DESIGN.md stays out of the graph.

## Result

Done. Notes-pane and vault results now render as one window toast: square, popover
fill, hairline border, 12px text, pinned bottom-right above the status bar. Info fades
and slides in over 140ms, drains a 2px bar and clears after four seconds; Danger stays
red until the next action. `Shell::show_notice` centralizes the sequence-guarded timer,
so an old dismissal cannot clear a newer notice. This supersedes M8-017's inline
placement and its exclusion of toasts. Verification: app-ui tests 198 pass, full
`scripts/check.sh` green, X11 dark and light screenshots show the entrance, bar drain
and dismissal.
