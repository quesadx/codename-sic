---
id: M28-002
title: Backlinks panel refresh after a cold-start note
phase: M28
status: doing
depends_on: []
branch: "task/M28-002-backlinks-refresh"
---

## Goal

Make the Backlinks panel show the note's links whenever a note tab becomes active,
including a note opened from a view tab on a cold start.

## Context

Seen once while walking the Garden (M28-001): the app had just started, the right panel
was open on Backlinks, and ctrl-clicking a plant opened `Ideas.md` in a new tab. The
panel kept the `set_vault` empty state (`No backlinks`) until the Backlinks tab was
clicked, which loaded the 10 expected notes. The same ctrl-click after that step showed
`Welcome` for `Inbox.md` immediately, and the existing test
`the_panel_lists_backlinks_and_opens_one` passes, so the miss is in the
`index_ready` timing: `refresh_links_if_visible` returns without a retry while the
vault-open rescan is still running, and the rescan callback only reloads when the
panel is visible at that moment.

## Scope

In: `app-ui/src/shell/{sidebar,panel,palette}.rs` — retry the backlink load when the
note changes after the index settles, instead of only on the rescan callback.

Out: the backlink query (`app-core`), the panel's tabs, and the index's rebuild rules.

## Acceptance

- [ ] Opening a note tab whose backlinks are visible loads them without a second
      click on the Backlinks tab, whether or not the index was ready when it opened.
- [ ] A UI test covers the note-opened-before-the-index-is-ready path.
- [ ] `nix develop -c ./scripts/check.sh` green.

## Verification

```
nix develop -c cargo test -p app-ui backlink
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-14 agent (M28-001): observed, not reproduced under controlled input; filed
  with the timeline above.
