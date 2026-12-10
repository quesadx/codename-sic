---
id: M8-017
title: Action notices and neutral delete feedback
phase: M8
status: doing
depends_on: []
branch: task/M8-017-action-notices
---

## Goal

The Notes pane paints every action result in danger red, so a successful trash reads
like a failure: `Moved alpha.md to .trash/alpha.md.` is red. Introduce one reusable
inline notice with an Info and a Danger tone, and use it for the Notes pane's create,
rename, trash and vault results. Confirmations read muted; refusals, conflicts and
failures stay red.

## Context

- `Shell::tree_message` is `Option<String>` and `notes_body` renders it with
  `theme.danger_foreground`; the same colour therefore covers success and failure.
- [DESIGN.md](../DESIGN.md) reserves danger for errors and conflicts and keeps the
  interface muted around the content.
- Inline messages exist in a few panes, each with its own ad hoc div. This task adds the
  shared value and renderer but only wires the Notes pane; other surfaces adopt it when
  they are next touched.

## Scope

In: `app-ui/src/shell/format.rs` (the template), `app-ui/src/shell/mod.rs`,
`app-ui/src/shell/tree.rs`, `app-ui/src/shell/vault.rs`,
`app-ui/src/shell/tests.rs`, this task file.

Out: toasts, OS notifications, auto-dismiss timers, new theme tokens, restyling other
panes' messages.

## Acceptance criteria

- [ ] One `Notice` value carries a message and an `Info` or `Danger` tone; one
      `inline_notice` renderer owns the type, colour and accessibility role.
- [ ] Trashing a note sets an Info notice and renders muted, not danger red.
- [ ] Dirty refusals, calendar-editor guards and trash errors stay Danger red.
- [ ] Rename success, vault-open success and vault-open errors take the right tone.
- [ ] The notice stays visible when the last note is trashed and the tree is empty.
- [ ] Tests cover the success and refusal tones; `cargo test -p app-ui` passes.
- [ ] `nix develop -c ./scripts/check.sh` passes.
- [ ] X11 run confirms the post-trash notice is no longer red.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-017-action-notices`.

## Result

Pending.
