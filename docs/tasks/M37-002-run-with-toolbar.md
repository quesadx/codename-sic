---
id: M37-002
title: run-with-toolbar always shows the in-app window bar
phase: M37
status: done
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

- [x] `run-with-toolbar` exists in the dev shell and runs the app with the bar forced.
- [x] Forced mode shows the workspace controls and setup bar even under server-side
      decorations; normal mode still hides them.
- [x] Unit test covers the env parsing; `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib window_chrome
nix develop -c ./scripts/check.sh
```

## Log

- 2026-12-15 agent: started; branch created.
- 2026-12-15 added `KSIC_WINDOW_BAR` env handling in `window_chrome`, the
  `run-with-toolbar` dev-shell command, README line, D-0063 note, and env parsing test.
  Xephyr :140 without a compositor (server-side fallback) with `KSIC_WINDOW_BAR=1`
  showed the trailing controls in `/tmp/opencode/m37-forced.png`; normal fallback tests
  still hide them.
- 2026-12-15 `nix develop -c ./scripts/check.sh` green; graphify update skipped (no LLM
  API key).

## Result

The dev shell exposes `run-with-toolbar`, which runs the app with `KSIC_WINDOW_BAR=1`.
The workspace top bar and setup bar are then drawn even when the runtime keeps
server-side decorations; unset/0 keeps the standard fallback.
