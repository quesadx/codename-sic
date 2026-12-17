# ksic patch: wgpu-hal 30.0.2

`vendor/wgpu-hal` is the MIT OR Apache-2.0 crates.io source of `wgpu-hal` 30.0.2
(`git diff --no-index` against the registry copy shows the whole delta).

Delta:

- `src/vulkan/command.rs`: `ALLOCATION_GRANULARITY` is 1 instead of 16 (M53-001; it was 2
  after D-0057, and 1 saves another 92 KB of idle private memory, median of 5 alternating runs). Each command
  encoder allocates its Vulkan command buffers in batches of this size; GPUI uses one or
  two per frame, and RADV keeps about 160 KB of heap per allocated buffer. Idle private
  memory 18.0 → 16.3 MB (`docs/RAM.md` Run 2, D-0057). A frame that needs more buffers
  allocates another one.
- `src/lib.rs`, `AllocationSizes::from_memory_hints`: `MemoryHints::MemoryUsage` uses device
  blocks of 4-32 MB and host blocks of 4-16 MB, from 8-64 and 4-32. With the smaller
  atlases below, idle VRAM 44.6 -> 40.5 MB (`docs/RAM.md`, D-0069).

Updating `gpui-kit`: if the new `gpui-pre-wgpu` depends on another `wgpu-hal`, copy that
registry source over this directory, re-apply the deltas, and update the
`[patch.crates-io]` entry. Drop the vendor when upstream makes the batch size
configurable or smaller.
