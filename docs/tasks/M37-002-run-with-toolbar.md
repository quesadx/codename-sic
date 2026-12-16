---
id: M37-002
title: run-with-toolbar always shows the in-app window bar
phase: M37
status: doing
depends_on: [M37-001]
branch: task/M37-002-run-with-toolbar
---

## Goal

The dev shell exposes `run-with-toolbar`, which launches the app with the in-app window
bar and its controls even when the platform keeps server-side decorations.

## Scope

In:

- `KSIC_WINDOW_BAR=1` (or `always`) forces `shows_window_bar` on for workspace and setup
  windows regardless of runtime decorations.
- Add the `run-with-toolbar` dev-shell command setting that variable, matching `run`.
- Mention it in README and update D-0063.

Out:

- Making the forced mode the default or changing normal server-side fallback.

## Acceptance criteria

- [ ] `run-with-toolbar` exists in the dev shell and runs the app with the bar forced.
- [ ] Forced mode shows the workspace controls and setup bar even under server-side
      decorations; normal mode still hides them.
- [ ] Unit test covers the env parsing; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib window_chrome
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started; branch created.

## Result

Filled when done.
