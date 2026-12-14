# ksic - memory log

Measured memory work, newest run first. Each kept change has a number; ideas that did not
pay are listed with why. A run that moves the idle number updates the README's
Performance table. Companion to [PERFORMANCE.md](PERFORMANCE.md) (speed). Decision
record: [D-0050](decisions/0050-ram-diet.md).

## Run 1 - 2026-12-13 (task M16-006)

### Result

Idle window, release build, same host, same vault, two runs each (the runs agree within
0.5 MB):

| Metric | Before | After | Change |
|---|---:|---:|---:|
| Private heap (`RssAnon`), 5-note vault | 27.5 MB | 16.5 MB | **-40%** |
| Mapped file pages (`RssFile`), 5-note vault | 101.8 MB | 77.6 MB | -24% |
| Total resident (`RssAnon + RssFile`), 5-note vault | 129.3 MB | 94.1 MB | **-27%** |
| `RssAnon`, 5,000-note vault (40 MB, 10,000 tasks) | 34.9 MB | 24.3 MB | -30% |
| Total resident, 5,000-note vault | 136.9 MB | 101.9 MB | -26% |
| Threads | 33 | 26 | -7 |
| Release binary on disk | 77.1 MB | 56.9 MB | -26% |

`RssFile` is clean, shared, reclaimable page cache (the binary, Mesa, LLVM, fonts); the
kernel drops it under pressure. `RssAnon` is the memory the app truly owns. Both are
reported because task managers show their sum.

### Environment and method

- NixOS, Linux 7.3.6-zen1, AMD Ryzen 5 7530U with Radeon (RADV), 12 threads, GNOME/Wayland.
- Release `app-ui`, run inside the `nix develop` environment with clean `XDG_*` directories
  (a warm index), the window open, idle 12 s (20 s for the big vault), then
  `/proc/<pid>/status`. PSS is not reported: it moves with whatever else on the host maps
  the same Nix store libraries.
- Heap attribution: `heaptrack` 1.5 (`LD_PRELOAD`), `heaptrack_print -l` for retained
  allocations, aggregated by caller.
- Fixtures (not in the tree, rebuilt by a ten-line script): a 5-note vault; a 5,000-note
  vault in 50 folders, 40 MB, two tasks per note.
- Single host, single GPU driver. The graphics numbers (RAM-001) depend on the driver.

### Where the memory was (idle, before)

| Bucket | Size | Owner |
|---|---:|---|
| Binary text and data (touched pages) | ~33 MB | us + dependencies |
| `libLLVM` + Mesa gallium/EGL + Vulkan ICDs | ~60 MB | graphics drivers |
| Heap + anonymous (`RssAnon`) | ~27 MB | see below |
| System fonts (37 files) | ~5.5 MB | fontdb scan |

Heap, from heaptrack on the big vault: a 4.1 MB log queue (ours), task rows (ours), two
1 MB GPUI arenas, ~2 MB Vulkan command buffers, the rest small.

### Applied

#### RAM-001 - Vulkan-only wgpu instance (vendored patch)

- **What:** `gpui-pre-wgpu` always built its instance with `VULKAN | GL`. Creating the GL
  backend loads EGL, Mesa gallium and LLVM even when Vulkan is used. The patched
  `WgpuContext::instance` probes a Vulkan-only instance first and adds GL only if Vulkan
  has no adapter, or when `KSIC_WGPU_GL=1` is set.
- **Measured:** `RssAnon` 27.3 -> 21.3 MB, `RssFile` 97.7 -> 82.7 MB (the single largest
  win: about 21 MB). Forcing GL back (`KSIC_WGPU_GL=1`) reproduces the old numbers.
- **Fallback verified:** under a nested X server with `VK_DRIVER_FILES=/nonexistent` the
  log shows the `Gl` adapter selected and the window opens.
- **Where:** `vendor/gpui-pre-wgpu/src/wgpu_context.rs`, `[patch.crates-io]` in
  `Cargo.toml`, `vendor/gpui-pre-wgpu/PATCH.md`.
- **Limit:** Vulkan adapters that exist but cannot present to the window do not get an
  automatic GL retry; set `KSIC_WGPU_GL=1`. Marked `shortcut:` in the code.

#### RAM-002 - log queue 128,000 -> 1,024 lines

- **What:** `tracing_appender::non_blocking` allocates (and touches) a 128,000-slot queue
  at startup: one 4.1 MB allocation, the biggest single retained block in the app. The
  queue now holds 1,024 lines. A full queue drops the newest lines (the default, lossy)
  and never blocks the UI.
- **Measured:** `RssAnon` 21.3 -> 17.2 MB (small vault, -4.1 MB) and 29.0 -> 24.9 MB (big vault, -4.1 MB), non-LTO builds.
- **Where:** `app-runtime/src/logging.rs`.

#### RAM-003 - fat LTO, one codegen unit

- **What:** `[profile.release] lto = "fat", codegen-units = 1`. Dead code is removed
  across crates and hot code packs together, so fewer pages are touched.
- **Measured:** binary 77.1 -> 56.9 MB; `RssFile` 82.7 -> 73.4 MB (-9 MB). Startup CPU
  (utime+stime over 12 s, big vault) is the same: 0.23-0.29 s for base, LTO and `-Os`.
- **Cost:** a cold release build is about 17 minutes on 12 threads (was about 10).
- **Where:** `Cargo.toml`. The Nix flake and `scripts/install.sh` pick it up.

#### RAM-004 - give back Vec growth slack

- **What:** `Index::tasks` and `Vault::list_entries` collect into a `Vec` that doubles as
  it grows and then lives for the whole session. Both now `shrink_to_fit`. A 10,000-task
  list had 2.88 MB retained for 1.76 MB of data.
- **Measured:** about 0.4 MB on the 5,000-note vault (glibc keeps part of the freed block
  in its arena); a few hundred KB at most on small vaults. Kept because it is free.
- **Where:** `app-core/src/index.rs`, `app-core/src/vault.rs`.

### Tried and rejected

| Idea | Result | Why not |
|---|---|---|
| `mimalloc` as the allocator | `RssAnon` 20.6 -> 66.7 MB (small), 28.4 -> 89.2 MB (big); `MIMALLOC_PURGE_DELAY=0` only to 62.8 MB | Worse, measured with `LD_PRELOAD`. Its per-thread heaps multiply across 26 threads. No dependency added. |
| `jemalloc` (decay 0) | 20.6 -> 26.0 MB (small), 28.4 -> 31.1 MB (big) | Worse. |
| `MALLOC_ARENA_MAX=2` | no change | glibc arenas are not the cost. |
| `opt-level = "s"` (with LTO) | binary 44.0 MB, `RssFile` -6 MB more, same startup CPU | Hot paths (text shaping, layout) would run on size-tuned code; sustained frame cost was not measured and the product tuned for snappiness (M8-014). Opt-in for a size build: `cargo build --release --config 'profile.release.opt-level="s"'`. |
| `panic = "abort"` | not built | Unwind tables are never paged in, so no resident win; it would turn a background panic into a lost unsaved buffer. |
| Disable Vulkan software ICDs (`VK_LOADER_DRIVERS_DISABLE=*lvp*`) | `libLLVM` stays mapped (RADV links it) | No win on this driver, and it removes the software fallback. |
| Fewer GPUI worker threads (12 -> 4) | not built | Needs a second vendored crate (`gpui-pre-linux`) for roughly 1 MB. |
| Tasks as `Arc<str>` paths and an enum status | est. 70 of 270 B per task, <1 MB at 10,000 tasks | `TaskRecord` is a public field type used across `app-ui`; not worth the churn at this size. |
| Load tasks lazily (only when Tasks/Agenda open) | would save ~3 MB at 10,000 tasks | Home and project dashboards read the same list at startup; the saving is for huge vaults only. Backlog. |
| Driving the UI under Xephyr to measure tabs/preview | unreliable | The nested X server has no DRI3, so Vulkan falls back to llvmpipe, and `xdotool` drops keys; the numbers moved by tens of MB between steps. PERF-008/009 in `PERFORMANCE.md` already cover tab and preview memory. |

### Not measured

- Memory over a long session (many tabs opened and closed, calendar, projects).
- Intel and NVIDIA drivers: only RADV was available. The GL-backend saving should hold
  (it is Mesa/EGL loading), but the size is unverified.
- macOS and Windows: not built or run here. Those platforms use native GPUI backends
  (Metal, D3D11) and, as far as the dependency graph shows, do not use `gpui-pre-wgpu`;
  CI builds both.
- The editor/preview cost per line (about 22 B per source byte in the pinned
  `zorite-editor`; 5 MB note = ~110 MB) remains the largest unbounded cost. It lives in
  the pinned crate.

### What is left (ranked)

1. `libLLVM` (about 23 MB resident, clean) is loaded by the RADV driver itself; only a
   driver change removes it.
2. GPUI/wgpu command-buffer pools (~2 MB) and 12 worker threads: a second vendored
   crate.
3. Editor memory per byte: needs an upstream or vendored `zorite-editor` change.
4. Lazy task list for 10,000-task vaults (~3 MB).

### Reproduce

```sh
# heap attribution
nix shell nixpkgs#heaptrack -c heaptrack -o /tmp/ht target/release/app-ui ~/notes
heaptrack_print -f /tmp/ht.zst -l 1 -n 400 -s 12 -m 0
# resident split
grep -E 'RssAnon|RssFile' /proc/$(pgrep -x app-ui)/status
```

## Dormant remote code behind features (M22-001)

Clean release build of `app-ui` and `app-cli` (fat LTO), same host, one run each, before
(`main`) and after the `caldav` and `remote` features default off:

| | Before | After |
|---|---|---|
| Clean build time | 770 s | 746 s (-3%) |
| `app-ui` binary | 60,142,136 B | 60,146,880 B (+4.7 KB) |
| `ksic` binary | 12,610,816 B | 12,610,712 B |

The linker already dropped the unreferenced CalDAV and OpenDAL code, so the gate does not
shrink the binary and saves little build time. What it does: the default dependency graph
no longer contains libdav, hyper, opendal or reqwest, and nothing dormant can be reached
by accident. The 94 MB idle resident figure was not re-measured for M18 or M22 (no
display session this run); the binary did not change, so only M18's expanded items can
move it.
