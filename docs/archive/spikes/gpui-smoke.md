# S1 — GPUI smoke window

- Date: 2026-11-25
- Task: M0-002
- Status: passed

## What was tested

The smallest `app-ui` binary using `gpui-kit =0.11.0` on this NixOS/GNOME/Wayland
machine: window creation, text rendering, and key input updating view state.

## Resolution

`gpui-kit 0.11.0` resolves to `gpui-pre 0.3.14` (renamed to `gpui`),
`gpui-pre-platform 0.3.14`, `gpui-base 0.11.0`, `gpui-component 0.11.0`,
`gpui-kit-assets 0.11.0`, plus `gpui-pre-macros 0.3.14`. Default features:
`component`, `assets`, `x11`; Wayland is enabled by `gpui-pre-platform` on desktop.

## API used

- `gpui_kit::application().run(|cx| ...)`
- `gpui_kit::init(cx)`
- `gpui_kit::open_window(WindowOptions, cx, build)`
- Base GPUI elements, `Context::focus_handle`, `Window::focus`, `on_key_down`.
- Test: `#[gpui_kit::test]`, `TestAppContext`, `TestWindowExt::press`.

## Build

- `cargo check -p app-ui`: 2m11s after downloads (12 cores).
- `cargo build -p app-ui`: 1m59s.
- `cargo test -p app-ui` (test-support): 3m29s.
- 855 packages; `target/` 8.3 GiB; 109 duplicate crate versions.

## Launch

`nix develop -c cargo run -p app-ui` stays alive and selects the AMD RADV Renoir Vulkan
adapter. The first launch failed before the dev shell exported runtime loader paths:
GPUI `dlopen`s Vulkan/EGL, which ignores the linker rpath, so `libvulkan.so.1` and
`libEGL.so` were not found. The dev shell now exports `LD_LIBRARY_PATH` plus, on NixOS,
`LIBGL_DRIVERS_PATH` and `VK_ICD_FILENAMES`.

GNOME blocks `grim` and `org.gnome.Shell.Screenshot` (AccessDenied). Evidence was
captured under XWayland (forced X11) with `xdotool` and ImageMagick's `import`: the
window rendered "sic", "GPUI smoke test" and "press any key". Sending `a` then `b` with
`xdotool key` changed the last line to "last key: b", proving the real input path.

Headless test evidence: `cargo test -p app-ui` passes
`tests::typing_updates_the_last_key`, which dispatches a key through GPUI's test
platform and asserts the view state (CI-safe, no display).

## Findings

- The pinned route works on Wayland; no fallback needed.
- Runtime loader configuration is part of the dev environment, not the app. Keep the
  `flake.nix` shellHook when touching the flake.
- GNOME screenshot restrictions make X11 + `xdotool` the reliable UI verification path
  on this machine; Wayland runs are verified by process liveness and logs.
- `cargo audit` reports 9 unmaintained warnings (ttf-parser, rustybuzz, rustls-pemfile,
  zbus_names, zvariant and related); none are vulnerabilities. Risk 20 is realised.
- Licence gate: three MPL-2.0 transitive crates are unavoidable; user-approved
  exceptions recorded in D-0004.

## Fallback trigger

If the pinned route breaks, follow stack §3 fallbacks in order: (a) pinned git revision
of only the `gpui*` crates, (b) `gpui-unofficial`/`gpui-ce` with `gpui-component` from
git, (c) official crates.io `gpui` once published. Only `app-ui` and `Cargo.toml` change.
