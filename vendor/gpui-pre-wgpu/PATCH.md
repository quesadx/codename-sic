# ksic patch: gpui-pre-wgpu 0.3.16

`vendor/gpui-pre-wgpu` is the Apache-2.0 crates.io source of `gpui-pre-wgpu` 0.3.16
(`git diff --no-index` against the registry copy shows the whole delta).

Delta:

- `src/wgpu_context.rs`, `WgpuContext::instance`: build a Vulkan-only wgpu instance
  and add the GL backend only when Vulkan reports no adapter, or when `KSIC_WGPU_GL`
  is set. Upstream always enables `VULKAN | GL`, which loads EGL, Mesa gallium and
  LLVM at startup (about 15 MB resident, measured in `docs/RAM.md`).

Drop the vendor and the `[patch.crates-io]` entry when upstream makes the backend
set configurable or lazy.
