---
id: M8-022
title: Dialog consistency and standard
phase: M8
status: done
depends_on: []
branch: task/M8-022-dialog-consistency
---

## Goal

One dialog anatomy across `app-ui`: the close, quit and dirty-replace decisions share the
same `gpui-kit` dialog and footer; the calendar event form matches that surface, title,
width and button order; the one-line palette prompts and the native folder picker are
documented as their own surfaces. The standard is recorded in `AGENTS.md`.

## Context

- Close and quit already use `gpui-kit`'s `Dialog` (M8-002), but the dirty-replace flow
  is still an inline bar inside the note pane. Three unsaved-changes surfaces, one
  behaviour.
- The calendar event form is a pane-scoped custom overlay (`calendar.rs`): 28.75 rem,
  `text_sm` heading, buttons `Save / Delete / Cancel` in ghost/accent text. It works,
  but it does not look like the window dialogs.
- `docs/DESIGN.md` already says overlays are square, bordered, popover-filled and sit on
  a dimmed backdrop; it does not define dialog anatomy, copy, button order or keyboard
  contract.
- M8-003 deliberately keeps the event form inside the calendar pane, so it stays a
  pane-scoped overlay rather than becoming a window dialog.

## Scope

In:

- `app-ui/src/shell/dialogs.rs`: one Save / Discard / Cancel dialog builder for close,
  quit and replace.
- Replace opens that dialog; remove the inline bar from `content.rs` and
  `pending_replace_prompt` from `tabs.rs`.
- Close/quit dialogs: popover fill, 32 rem, 4.5 rem top offset, Enter = Save,
  Escape/backdrop = Cancel, focus returns to the note.
- Calendar event form: 32 rem wide, `DialogTitle`, footer `Delete / Cancel / Save` with
  danger/ghost/primary variants; keep the pane-scoped backdrop and no backdrop dismiss.
- `AGENTS.md`: the binding dialog standard.
- Tests for the shared dialog (Enter, Escape, modal replace) and the event form roles.

Out:

- New keybindings, dialog animation, a custom palette, save/quit rules, tab ownership.
- The calendar form becoming a window modal (M8-003 scope).
- Confirming the event Delete action (a separate flow; noted as follow-up).

## Acceptance criteria

- [x] Close, quit and dirty replace use one dialog builder: 32 rem, popover fill,
      4.5 rem from the top, `Cancel / Discard / Save`, Enter saves, Escape and the
      backdrop cancel, and focus returns to the note.
- [x] The dirty-replace prompt is no longer an inline note-pane bar.
- [x] The event form uses the same width and title style, and its footer is
      `Delete / Cancel / Save` with danger/ghost/primary; Enter saves, Escape cancels,
      and the pane-scoped backdrop does not dismiss the draft.
- [x] The standard is recorded in `AGENTS.md`.
- [x] `cargo test -p app-ui --lib` and `./scripts/check.sh` pass; X11 evidence covers
      close, quit, replace and the event form.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

Record X11 screenshots under `/tmp/opencode/m8-020-*.png` for the close dialog, quit
dialog, replace dialog and event form.

## Log

- 2026-12-09 agent: branch `task/M8-022-dialog-consistency` off `main` (`1a66789`).
- 2026-12-09 agent: implemented `shell/dialogs.rs`, one Save / Discard / Cancel dialog
  for close, quit and replace; the replace flow no longer renders an inline note bar.
  Dialogs now use the popover fill and the 4.5 rem top offset, Enter takes Save, Escape
  and the backdrop take Cancel, and the shared builder guards a second flow. The event
  form keeps its calendar-scoped overlay but takes the 32 rem width, `DialogTitle` and
  the `Delete / Cancel / Save` footer with danger/ghost/primary variants. Added the
  binding dialog standard to `AGENTS.md`.
- 2026-12-09 verification: `nix develop -c cargo test -p app-ui --lib` 195 passed
  (including Enter-save and the modal replace prompt); `nix develop -c ./scripts/check.sh`
  passed. X11 evidence at 120% zoom:
  `/tmp/opencode/m8-022-close.png`, `/tmp/opencode/m8-022-quit.png`,
  `/tmp/opencode/m8-022-replace.png`, `/tmp/opencode/m8-022-event-new.png`,
  `/tmp/opencode/m8-022-event-edit.png`. The three decision dialogs share the same
  surface, width, top edge and footer; the event form matches them inside its calendar
  scope.
- 2026-12-09 follow-up: deleting an event is still immediate, with no confirmation. That
  is a separate destructive-action flow, not a dialog-anatomy change; keep it out of
  this task.

## Result

Done. Close, quit and dirty replace now open the same Save / Discard / Cancel dialog with
one surface, width, top offset, button order and keyboard contract; Escape and the
backdrop cancel, Enter saves, and focus returns to the note. The calendar event form
keeps its deliberate pane scope but uses the same 32 rem width, dialog title and
danger/ghost/primary footer. The one-line palette prompts and the native folder picker
are documented as separate surfaces, and the binding standard lives in `AGENTS.md`.
`cargo test -p app-ui --lib` (195 passed) and `./scripts/check.sh` are green.
