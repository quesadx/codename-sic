---
id: M61-015
title: Start time, what is left after the font scan
phase: M61
status: todo
depends_on: [M61-001]
branch: ""
---

## Goal

Take the 37 ms launch to first frame (PERFORMANCE.md Run 24) lower. Budget: under 30 ms, or the
measured reason it cannot.

## Context

After D-0073 the start is about 5 ms exec and loader, 4 ms platform and theme, **21 ms Vulkan
instance and adapter enumeration** (RADV and its LLVM are loaded and relocated there; 18% of user
CPU is `ld.so`), 5 ms device and surface test, 2 ms first frame. The instance needs the window's
display handle (`WgpuContext::instance(&display)`), so it cannot be built before the window.

## Scope

In:

- Measure whether the driver load can be warmed on a thread before the window exists (a
  throwaway `dlopen` of the pinned ICD and `vkEnumerateInstanceExtensionProperties`) without
  holding memory afterwards; keep it only if the first frame moves beyond noise and `RssAnon`
  does not rise.
- Whether the device and surface test (5 ms) can overlap the first layout.
- The 2 ms `vulkan_pin` re-exec: only through the packaged wrapper (`GLIBC_TUNABLES` is already
  a plain environment variable there); measure with the wrapper setting it.
- A stack change (vendored `gpui-pre-wgpu` or `wgpu-hal`) needs its decision record and
  sign-off first, and the vendor `PATCH.md`.

Out: the font scan (done, D-0073), idle `RssAnon` (M61-009).

## Acceptance criteria

- [ ] Before and after in a PERFORMANCE.md run (`scripts/perf.sh 5`, host, versions).
- [ ] Idle `RssAnon`, wake-ups and idle CPU are not worse.
- [ ] `./scripts/check.sh` passes.

## Log

## Result
