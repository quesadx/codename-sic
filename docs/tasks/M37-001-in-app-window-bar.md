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

- [ ] Linux workspace and setup windows request client-side decorations; server-side
      fallback keeps native chrome with no duplicate app controls.
- [ ] Client-decorated workspace shows the 32px top bar as its window bar with trailing
      32px square cells, full-height hairline, 14px Lucide icons, and theme fills.
- [ ] Client-decorated setup window shows the same bar; the workspace close cell routes
      through the unsaved-changes guard.
- [ ] Controls honor compositor capabilities and maximize/restore state; empty bar drags
      and double-clicks zoom without controls or existing buttons triggering drag.
- [ ] Tests cover the new behavior and the full check passes.

## Verification

```
nix develop -c cargo test -p app-ui --lib
nix develop -c ./scripts/check.sh
```

UI evidence under Xephyr (client-decorated if a compositor is available) or record why
it was skipped.

## Log

- 2026-12-15 agent: started; branch created.

## Result

Filled when done.
