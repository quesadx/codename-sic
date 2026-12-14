---
id: M0-002
title: GPUI smoke window
phase: M0
status: done
depends_on: [M0-001, M0-003]
branch: task/M0-002-gpui-smoke
---

## Goal

Prove the pinned GPUI route on this machine: the smallest `app-ui` binary using
`gpui-kit =0.11.0` opens a window on Wayland, renders text, and responds to a key. Record
the real API, build cost and native-library requirements so later UI tasks do not guess.

## Context

- Stack §3 (UI layer, GPUI distribution, fallbacks), §12 (UI tests), §14 risks 1, 2, 11,
  14, 26.
- `gpui-kit` 0.11.0 and `gpui-pre` 0.3.14 exist on crates.io (checked 2026-11-25).
- The official `gpui` crates.io route is stale; this task validates the snapshot route.

## Scope

In:

- `app-ui` crate with one minimal window: title "sic", static text, and keyboard input
  that updates visible state (proves input works).
- Exact pin `gpui-kit = "=0.11.0"`; enable Linux Wayland/X11 features the pin requires.
- `docs/archive/spikes/gpui-smoke.md`: what compiled, how it was launched, what was observed,
  build time, native deps, known warnings.
- Accepted ADR for the GPUI route and pins.

Out:

- Real app shell, editor, assets, settings.
- Fixing upstream GPUI bugs; document them instead.
- Windows/macOS verification.

## Acceptance criteria

- [x] `nix develop -c cargo run -p app-ui` opens a window on this Wayland session.
- [x] Typing a key changes the visible text (input path works; verified with xdotool and a
      headless `#[gpui_kit::test]`).
- [x] Launching from a cold build is measured and recorded.
- [x] Findings and any deviations from the spec are in `docs/archive/spikes/gpui-smoke.md`.
- [x] An accepted ADR records the route, pins, and fallback trigger.
- [x] `./scripts/check.sh` passes.
- [x] No `gpui` dependency outside `app-ui`.

## Verification

```
nix develop -c cargo run -p app-ui
nix develop -c cargo test -p app-ui
```

GNOME blocks `grim` and the Shell screenshot DBus call. To capture evidence, run under
X11 (`env -u WAYLAND_DISPLAY`), find the window with `xdotool search --name '^sic$'`,
inject keys with `xdotool key --window <client-id> ...`, and capture with
`nix shell nixpkgs#imagemagick -c import -window <frame-id> /tmp/sic.png`.

## Log

- 2026-11-25 agent: started; branch created from the bootstrap commit.
- 2026-11-25 agent: checked crates.io: `gpui-kit 0.11.0` depends on `gpui-pre
  0.3.14`, `gpui-pre-platform 0.3.14`, `gpui-base 0.11.0`, `gpui-component 0.11.0`,
  with default features `component`, `assets`, `x11`; Wayland is enabled by
  `gpui-pre-platform` on desktop. The facade exposes `application()`, `init()` and
  `open_window()`.
- 2026-11-25 agent: `app-ui` built. `cargo check` took 2m11s after downloads, the binary
  build 1m59s, and the test-support build 3m29s on 12 cores. 855 packages resolve;
  `target/` is 8.3 GiB. Exact pin `gpui-kit =0.11.0`; `cargo tree -d` reports 109
  duplicate crate versions, expected with GPUI (risk 13).
- 2026-11-25 agent: first launch panicked with `Failed to create surface ... {}`.
  Root cause: GPUI loads Vulkan/EGL with `dlopen`, which ignores the linker rpath, so
  `libvulkan.so.1` and `libEGL.so` were missing at runtime. Fixed M0-001's shellHook to
  export `LD_LIBRARY_PATH` from the dev-shell libraries and, on NixOS, the Mesa DRI path
  plus `VK_ICD_FILENAMES`. No code change was needed; this is a dev-environment fix.
- 2026-11-25 agent: Wayland launch stays alive and selects the AMD RADV Renoir adapter.
  GNOME blocks `grim` and the Shell screenshot DBus, so the window was captured under
  XWayland (forced X11): `docs`-external screenshot showed the rendered title, body and
  "press any key". `xdotool` sent `a` then `b`; the window updated to "last key: b".
- 2026-11-25 agent: headless `#[gpui_kit::test]` dispatches `press("a")` and asserts the
  view state. It passes, giving input coverage in CI without a display.
- 2026-11-25 agent: licence gate rejected six crates; user approved per-crate MPL-2.0
  exceptions for `cbindgen`, `dwrote` and `option-ext` (D-0004). Zlib and the
  all-features-only NCSA fuzzing artifact are handled in `deny.toml`.
- 2026-11-25 agent: `./scripts/check.sh` green; `cargo audit` reports 9 unmaintained
  warnings (including `ttf-parser`, `rustybuzz`, `rustls-pemfile`, `zbus_names`,
  `zvariant`) and no vulnerabilities.

## Result

The GPUI snapshot route is proven on this machine. `app-ui` owns the only GPUI
dependency (`gpui-kit =0.11.0`, facade API `application`/`init`/`open_window`), opens a
window on Wayland, renders text, and receives real key events. D-0003 is accepted;
D-0004 records the three MPL-2.0 transitive exceptions. Follow-ups: M1 domain work is
GPUI-free; keep the dev-shell loader fix when touching the flake. Windows/macOS smoke
tests remain for CI, per the stack.
