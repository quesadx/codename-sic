# D-0063: In-app window bar on client-side decorations

- Status: accepted
- Date: 2026-12-15
- Task: M37-001

## Context

On a tiling window manager the compositor draws no server-side title bar, so the app had
no visible window chrome and no in-window way to move, minimize, maximize or close it.
The GPUI root already draws a client-side frame, shadow and resize edges when a window asks
for client-side decorations, and the workspace already has a full-width 32px top bar.
D-0010 deferred custom title bars until a task needed one.

## Decision

Both Linux desktop windows request `WindowDecorations::Client`. When the runtime reports
`Decorations::Client`, the workspace's existing 32px top bar is the window bar: empty bar
drags the window, double-click zooms, and a trailing hairline-separated group holds 32px
square minimize, maximize/restore and close cells (14px Lucide icons, theme fills, square,
neutral hover) using only controls the compositor reports as supported. Close goes through
the existing quit/unsaved-changes guard. The first-run setup window gets the same 32px bar
above its brand panel and form while client-decorated.

If the platform keeps server-side decorations (X11 without a compositor, or a Wayland
compositor forcing server-side), the native title bar stays and the app draws neither its
window bar on setup nor window controls in the workspace top bar, so controls never
duplicate. Setting `KSIC_WINDOW_BAR=1` or `always` (the `run-with-toolbar` dev-shell
command) forces the bar anyway for tiling setups whose compositor reports server-side
decorations but draws none. Other platforms keep their existing window options.

## Consequences

Tiled windows get the bar flush with no shadow inset; floating client-decorated windows use
the kit's existing square frame, shadow and resize hit zones. A compositor that forces
server-side decorations cannot be overridden, and desktop button-layout preferences are not
followed because the app owns the order. Supersedes the "native title bar stays" clause of
D-0010; no new dependencies or GPUI changes.
