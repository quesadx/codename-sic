---
id: M8-017
title: Action notices and neutral delete feedback
phase: M8
status: done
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
`app-ui/src/shell/palette.rs`, `app-ui/src/shell/tests.rs`, `docs/DESIGN.md`, this task
file.

Out: toasts, OS notifications, auto-dismiss timers, new theme tokens, restyling other
panes' messages.

## Acceptance criteria

- [x] One `Notice` value carries a message and an `Info` or `Danger` tone; one
      `inline_notice` renderer owns the type, colour and accessibility role.
- [x] Trashing a note sets an Info notice and renders muted, not danger red.
- [x] Dirty refusals, calendar-editor guards and trash errors stay Danger red.
- [x] Rename success, vault-open success and vault-open errors take the right tone.
- [x] The notice stays visible when the last note is trashed and the tree is empty.
- [x] The palette footer uses the same renderer instead of its own danger colour logic.
- [x] Tests cover the success and refusal tones; `cargo test -p app-ui` passes.
- [x] `nix develop -c ./scripts/check.sh` passes.
- [x] X11 run confirms the post-trash notice is no longer red.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-09 agent: branch `task/M8-017-action-notices`.
- 2026-12-09 agent: added `Notice`/`NoticeTone` and `inline_notice` in
  `shell/format.rs`; Info reads `muted_foreground` and `Role::Status`, Danger reads
  `danger_foreground` and `Role::Alert`.
- 2026-12-09 agent: replaced the Notes pane's `tree_message: Option<String>` with
  `notes_notice: Option<Notice>`, shortened the trash confirmation to
  `Moved <path> to trash.`, and kept the notice visible when the tree is empty.
- 2026-12-09 agent: adopted the same renderer in the palette footer, replacing its
  private `danger: bool` colour split.
- 2026-12-09 agent: `cargo test -p app-ui` 194 passed; new
  `trash_notice_renders_when_the_tree_is_empty` covers the empty-tree path.
- 2026-12-09 agent: X11 run deleted `alpha.md` from `/tmp/opencode/m8-017/vault`;
  screenshots `/tmp/opencode/m8-017-final.png` (dark) and `m8-017-light.png` (light)
  show `Moved alpha.md to trash.` in `#a6acb8`/muted; the dark crop histogram has no
  danger red.
- 2026-12-09 agent: `nix develop -c ./scripts/check.sh` passed (194 app-ui tests,
  workspace nextest, doctests, machete, deny, audit warnings allowlisted).
- 2026-12-09 agent: `graphify . --update` needs a semantic extractor and no API key is
  configured; ran `graphify . --update --code-only`, which re-indexed the changed Rust
  files. The doc changes stay out of the graph until a key is available.
- 2026-12-09 agent: rebased onto `main @ 4b98339` (M8-018 landed during this task);
  `scripts/check.sh` passed again after the rebase.

## Result

Done. `Notice`/`NoticeTone` and `inline_notice` now own inline action feedback: Info
uses muted text and `Role::Status`; Danger uses the theme's error colour and
`Role::Alert`. The Notes pane stores `Option<Notice>` and uses it for rename, trash and
vault results, so `Moved alpha.md to trash.` is a neutral one-line notice and only
refusals, conflicts and failures are red. The notice stays visible when the tree is
empty. The palette footer uses the same renderer for prompt errors and search status,
and `DESIGN.md` records the rule. Verification: app-ui tests 194 pass, full
`scripts/check.sh` green, X11 dark and light screenshots show the muted notice with no
danger red. M8-024 later supersedes the inline placement and the toast/auto-dismiss
exclusions above: the same notice is now a bottom-right toast.
