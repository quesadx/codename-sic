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

- `WgpuContext::instance` takes a display factory and builds one Vulkan instance that
  also serves as the adapter probe (upstream-style probing built two, about 40 ms).
- When no Vulkan adapter appears and `KSIC_VK_PINNED` is set (app-ui pinned the loader
  to one vendor's drivers), `instance` re-execs once with every driver instead of
  falling to GL.
- `create_pipelines` compiles one shader module when dual-source blending is available
  (the subpixel source is a superset of the plain one) instead of two.
- `build.rs` compiles the Vulkan storage-buffer subpixel shader to SPIR-V with `naga`
  (build-dependency `=30.0.2`, same version as wgpu's). On Vulkan devices that offer
  `PASSTHROUGH_SHADERS` (requested in `create_device`), `create_pipelines` loads that
  module instead of parsing WGSL; the WGSL path stays as the fallback.
- `src/wgpu_atlas.rs` `DEFAULT_ATLAS_SIZE` is 512x512 (was 1024x1024; the subpixel atlas
  went from 4 MB to 1 MB), and `src/wgpu_renderer.rs` starts the instance buffer or texture at
  512 KB (was 2 MB). Both grow on demand through the existing paths (D-0069).

- `src/cosmic_text_system.rs`, `CosmicTextSystem::new` (D-0073): starts with an
  empty font database instead of scanning the system fonts (20 ms and 0.5 MB private on a
  614-face host). `load_system_fonts` scans once, on the first printable glyph no loaded
  font covers (`layout_line_no_separators` shapes the line again afterwards), on
  `all_font_names`, or at once with `KSIC_SYSTEM_FONTS=1`. It builds upstream's
  `FontSystem::new()`, appends its faces after the loaded ones (ids kept) and rebuilds the
  `FontSystem` with the same locale and the three default families. Test:
  `system_fonts_load_once_and_on_demand` (the vendored tests need the upstream workspace
  layout for their font paths, so they do not run in this tree).
