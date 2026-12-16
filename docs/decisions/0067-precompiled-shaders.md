# D-0067: One shader module, precompiled to SPIR-V at build time

- Status: accepted (the user asked for every available speed trick on 2026-12-16; flag it
  if you want the `unsafe` call or the build dependency reverted)
- Date: 2026-12-16
- Task: M42-002

## Context

After D-0066 the largest start cost left was naga: perf put it near 20% of start CPU.
GPUI compiled its 58 KB WGSL twice (a plain module and a subpixel one), and wgpu-hal then
wrote SPIR-V again for every pipeline stage.

## Decision

In the vendored `gpui-pre-wgpu`:

- With dual-source blending, build one module: the subpixel source holds every entry point
  of the plain one.
- `build.rs` parses, validates and writes the Vulkan storage-buffer variant to SPIR-V with
  `naga` (build-dependency `=30.0.2`, the version wgpu already uses; same bounds-check
  policies as wgpu-hal, SPIR-V 1.0). On Vulkan devices offering `PASSTHROUGH_SHADERS`,
  `create_pipelines` loads that module through `create_shader_module_passthrough`.
- WGSL stays the source of truth and the fallback (GL, no passthrough, no dual-source).

## Consequences

- Start 77 → 65 ms (one module: -2 ms and -1.1 MB; precompiled: -10 ms and -1 MB).
- One `unsafe` call in the vendor crate (our own crates stay `unsafe`-free). Its input is
  naga's validated output for the shipped WGSL.
- Drivers see SPIR-V 1.0 from `build.rs`, not the version wgpu-hal would pick; the output
  is device-independent, so a driver quirk would show at the first frame.
- A `gpui-kit` bump re-applies `PATCH.md`; drop it when upstream ships SPIR-V or a cache.
