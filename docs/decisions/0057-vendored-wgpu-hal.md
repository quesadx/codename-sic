# D-0057: Vendored wgpu-hal with smaller command-buffer batches

- Status: accepted (approved by the user, 2026-12-14)
- Date: 2026-12-14
- Task: M32-002

## Context

`RAM.md` Run 2: the largest single block of idle heap was RADV command buffers, about
2.6 MB. `wgpu-hal` allocates Vulkan command buffers 16 at a time per encoder; GPUI records
one or two per frame, and RADV keeps about 160 KB of heap for each allocated buffer. The
batch size is a private constant, so only a source patch changes it.

## Decision

Vendor `wgpu-hal` 30.0.2 as `vendor/wgpu-hal` with one change: `ALLOCATION_GRANULARITY`
is 2 instead of 16. It follows the `zorite-editor` and `gpui-pre-wgpu` precedent
(D-0050); the delta is in `vendor/wgpu-hal/PATCH.md`.

## Consequences

- Idle private memory 18.0 → 16.3 MB on a small vault (3 runs each), no measured speed
  change. A frame that needs more command buffers allocates another batch of 2.
- Every `gpui-kit` bump re-checks a third vendored crate. Drop it when upstream makes the
  batch size smaller or configurable.
