# D-0066: Pin the Vulkan loader to one GPU vendor and probe adapters once

- Status: accepted (approved by the user, 2026-12-16)
- Date: 2026-12-16
- Task: M42-001

## Context

On a warm cache, start to first shell render was 137 ms and 105 ms of it was GPU setup
(PERFORMANCE.md Run 7). Two causes:

1. `WgpuContext::instance` built a throwaway Vulkan instance only to count adapters, then a
   second one for the window: the loader and every driver initialised twice (about 40 ms).
2. The Vulkan loader `dlopen`s every installed ICD (Intel, Nouveau, lavapipe, ...) to list
   devices, about 55 ms and 1 MB of private memory on a machine with one AMD GPU.

## Decision

- The vendored `gpui-pre-wgpu` builds one Vulkan instance and uses it as the probe.
  GL is added only when Vulkan has no adapter, as before (D-0050).
- `app-ui::vulkan_pin` runs first in `run()`. When every DRM render node reports one known
  vendor (AMD `0x1002`, Intel `0x8086`) and nothing in the environment already chose a
  driver, it re-execs the binary once with `VK_LOADER_DRIVERS_SELECT` set to that vendor's
  manifest globs. It re-execs because setting the variable in-process needs `unsafe`.
- If no pinned driver yields an adapter, `instance` re-execs once unpinned
  (`KSIC_VK_PINNED` marks the pinned run) instead of falling to GL.
- Hybrid machines (several vendors), NVIDIA, and any user-set `VK_*` variable, `KSIC_WGPU_GL`
  or `KSIC_VK_ALL` are left alone.

## Consequences

- Warm start 137 → 78 ms, idle `RssAnon` 16.8 → 15.6 MB (AMD laptop, 5 runs each).
- One extra `exec` (about 4 ms) on pinned starts. A tool that traces only the first process
  (heaptrack) must set `KSIC_VK_ALL=1`.
- A wrong pin costs one more exec, not a slower backend. NVIDIA is not pinned: its
  proprietary and Nouveau drivers use different manifest names.
