# D-0069: Smaller GPU memory blocks, atlases and instance buffer

- Status: proposed (changes two vendored crates; needs the user's sign-off before merge)
- Date: 2026-12-17
- Task: M52-001

## Context

Idle GPU memory (`drm-total-vram` in `/proc/<pid>/fdinfo`, 1280x720 window, RADV) was
44.6 MB. On an APU that is system RAM. `wgpu-hal` suballocates from 8 MB device blocks
(`MemoryHints::MemoryUsage`), GPUI's atlases start at 1024x1024 (the subpixel one is
4 MB) and its instance buffer starts at 2 MB, so a small scene held several mostly empty
blocks.

## Decision

- `vendor/wgpu-hal`: `MemoryUsage` blocks start at 4 MB and top out at 32 MB (device) and
  16 MB (host), from 8/64 and 4/32.
- `vendor/gpui-pre-wgpu`: the default atlas texture is 512x512 and the instance data
  starts at 512 KB. Larger glyph sets and busier frames add another texture or grow the
  buffer, as before.

## Consequences

- Idle VRAM 44.6 -> 40.5 MB (-4.1 MB, -9%), measured twice each. Neither change alone
  helps: 4 MB blocks alone measured 48.7 MB (the 4 MB atlas needed a block of its own),
  smaller atlases alone 44.6 MB (the 8 MB block hid them).
- A dense screen allocates one more small block or atlas texture on its first frame and
  may regrow the instance buffer once; steady frames are unchanged.
- Rejected: `Depth16Unorm` (-8 MB measured) because depth is the primitive index scaled
  into 0..1, so a frame with more than 65,535 primitives (every glyph is one) would
  z-fight; fewer swapchain images, because lowering the frame latency to 1 changed nothing
  measured on this driver (it keeps its own minimum image count).
- A `gpui-kit` bump re-applies both `PATCH.md` entries.
