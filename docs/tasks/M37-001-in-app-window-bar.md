---
id: M37-001
title: In-app window bar on client-side decorations
phase: M37
status: doing
depends_on: []
branch: task/M37-001-in-app-window-bar
---

## Goal

On Linux the app owns its window chrome: both the workspace and setup windows request
client-side decorations and draw the window bar themselves, while the window manager's
own title bar is gone. The workspace's existing 32px top bar becomes the window bar;
the setup window gets the same 32px bar. The bar matches the square, hairline, one-accent
design, and falls back without duplicate controls when the platform keeps server-side
decorations.

## Scope

In:

- Request `WindowDecorations::Client` on Linux for the workspace and setup windows.
- A shared `window_chrome` helper: runtime decoration check, drag/double-click handling,
  and trailing 32px window-control cells (minimize, maximize/restore, close) filtered by
  compositor capabilities.
- Workspace top bar: drag surface and trailing controls when client-decorated; close goes
  through the existing quit/unsaved-changes path.
- Setup window: the same 32px bar above the brand/form when client-decorated.
- Tests for decoration gating, control layout/capabilities, close safety, and options.
- Update DESIGN.md, add a decision record superseding D-0010's native-titlebar clause,
  and update PLAN.md.

Out:

- macOS/Windows traffic lights or native title-bar hiding.
- Following the desktop's button-layout preference.
- A separate title-bar row, window-menu context menu, or new dependencies.

## Acceptance criteria

- [x] Linux workspace and setup windows request client-side decorations; server-side
      fallback keeps native chrome with no duplicate app controls.
- [x] Client-decorated workspace shows the 32px top bar as its window bar with trailing
      32px square cells, full-height hairline, 14px Lucide icons, and theme fills.
- [x] Client-decorated setup window shows the same bar; the workspace close cell routes
      through the unsaved-changes guard.
- [x] Controls honor compositor capabilities and maximize/restore state; empty bar drags
      and double-clicks zoom without controls or existing buttons triggering drag.
- [x] Tests cover the new behavior and the full check passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

UI evidence under Xephyr :137 (workspace) and :139 (setup), 1280x800, with openbox and
xcompmgr and `_NET_SUPPORTED` carrying `_GTK_FRAME_EXTENTS`: workspace screenshot
`/tmp/opencode/m37-workspace.png` showed the top bar as the window bar with the trailing
minus/square/X control group snapped to the edge and the jump control centred; setup
screenshot `/tmp/opencode/m37-setup.png` showed the blank 32px bar with the same controls
above the brand panel and form. Xephyr without a compositor fell back to server-side
decorations with no app window controls.

## Log

- 2026-12-15 agent: started; branch created.
- 2026-12-15 implemented `WindowDecorations::Client` for Linux workspace/setup window
  options, shared `window_chrome` drag and control cell helpers, top-bar controls/drag
  with close routed through `Shell::quit`, and the setup bar. Added tests for options,
  server fallback, control layout/centering, dirty close, and setup bar. Added D-0063,
  updated D-0010/DESIGN/PLAN.
- 2026-12-15 `nix develop -c ./scripts/check.sh` green (clippy, wasm clippy, nextest,
  doctests, machete, deny, audit, seam). Graphify update attempted; skipped because no
  LLM API key is configured for doc extraction.
- 2026-12-15 Xephyr UI evidence captured for client-decorated workspace and setup
  windows; no compositor fallback verified by log and tests.

## Result

Linux workspace and setup windows request client-side decorations; the 32px top bar and
a matching setup bar draw drag/zoom behavior and trailing 32px minimize, maximize/restore
and close cells using existing theme tokens and Lucide icons. Server-side fallback keeps
native chrome without duplicate controls, and workspace close keeps the unsaved-changes
guard. Decision recorded in D-0063, superseding D-0010's native-title-bar clause.
Follow-up not needed; macOS/Windows chrome and desktop button-layout preferences remain
out of scope.
