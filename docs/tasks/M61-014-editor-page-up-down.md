---
id: M61-014
title: Page Up and Page Down do nothing in the editor
phase: M61
status: todo
depends_on: []
branch: ""
---

## Goal

Page Down and Page Up move the caret and scroll the editor by one screen, as in every text
editor, in Live and Source modes.

## Context

Found by the scenario harness (M59-001, PERFORMANCE.md Run 23): in a 200 KB note ten
`Page_Down` presses (sent with `wtype`, both the `Next` and `Page_Down` keysyms) left the
status bar on `Ln 1, Col 1` and the screen unchanged, while 60 `Down` presses moved to
`Ln 42`. Not yet checked against a physical keyboard; reproduce under `scripts/ui.sh key
pagedown` first. The editor is `vendor/zorite-editor` (see its `PATCH.md`).

## Scope

In:

- Find whether the editor binds the keys; bind them, or patch the vendored editor and add
  the patch to its `PATCH.md`.
- A test for the key handling.
- Re-check typing and scroll frame cost in a large note; this must not slow either.

Out: other navigation keys, selection with Shift+Page (only if it falls out for free).

## Acceptance criteria

- [ ] Page Down and Page Up move the caret and scroll by about one screen.
- [ ] A test covers it; start time, idle `RssAnon`, idle CPU and wake-ups unchanged.
- [ ] `./scripts/check.sh` passes.

## Verification

```
scripts/ui.sh up; scripts/ui.sh key pagedown; scripts/ui.sh shot pagedown.png; scripts/ui.sh down
nix develop -c ./scripts/check.sh
```

## Log

## Result
