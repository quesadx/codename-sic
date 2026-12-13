# D-0050: RAM diet: Vulkan-only graphics, LTO release profile, a vendored wgpu patch

- Status: proposed (needs the user's acceptance: it adds a second vendored crate)
- Date: 2026-12-13
- Task: M16-006

## Context

Measured in `RAM.md`: an idle window held about 27 MB of private memory and 100 MB of
mapped file pages. Upstream `gpui-pre-wgpu` builds every wgpu instance with `VULKAN | GL`,
so Mesa's EGL, gallium and LLVM load even when Vulkan works (about 15 MB resident). The
workspace had no `[profile.release]`.

## Decision

- Vendor `gpui-pre-wgpu` 0.3.16 as `vendor/gpui-pre-wgpu` with one change, in
  `WgpuContext::instance`: probe a Vulkan-only instance and add GL only when Vulkan has no
  adapter, or when `KSIC_WGPU_GL` is set. It follows the `zorite-editor` precedent; the
  delta is in `vendor/gpui-pre-wgpu/PATCH.md`.
- `[profile.release]`: `lto = "fat"`, `codegen-units = 1`. `opt-level`, `panic` and the
  allocator stay at their defaults (rejected with numbers in `RAM.md`).
- `tracing-appender`'s queue is 1,024 lines instead of 128,000.

## Consequences

- Every `gpui-kit` bump re-checks the vendored copy (`PATCH.md`); drop it when upstream
  makes the backend set lazy or configurable.
- A host whose Vulkan adapters exist but cannot present to the window gets no automatic GL
  retry; `KSIC_WGPU_GL=1` restores it. A host with no Vulkan at all still falls back to GL
  automatically (verified under a nested X server with `VK_DRIVER_FILES=/nonexistent`: the
  log shows the `Gl` adapter selected and the window opens).
- A full release build takes about 17 minutes on 12 threads, up from about 10.
