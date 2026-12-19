# ksic - memory log

Measured memory work, newest run first. Each kept change has a number; ideas that did not
pay are listed with why. A run that moves the idle number updates the README's
Performance table. Companion to [PERFORMANCE.md](PERFORMANCE.md) (speed). Decision
record: [D-0050](decisions/0050-ram-diet.md).

## Run 17 - 2026-12-19 (task M61-009): a large note's first frame stops keeping every row

Host: NixOS Linux 7.3.6-zen1, Ryzen 5 7530U, RADV (Mesa 26.3.1, LLVM 21.1.8), Rust 1.100.0,
`gpui-kit` 0.13.0. Large-note rows: release test profile (LTO off), `MALLOC_ARENA_MAX=1` and the
app's own `GLIBC_TUNABLES` (tcache 2 / 256), `RssAnon` before opening a note against after four
frames (`open`) and after closing it plus three more frames (`close`). Probe (ignored, in the tree):
`KSIC_BENCH_SIZES=200000,1000000 cargo test --release -p app-ui --lib open_note_memory -- --ignored --nocapture`,
two runs agree to a few KiB. Two fixtures: the old one repeats one 170-byte block, so every per-line
cache sees about ten distinct lines; `KSIC_BENCH_UNIQUE=1` numbers every block, like a real note, and
costs 2.3x more. Idle: `scripts/perf.sh 5`, fat-LTO release, medians of 5.

| Note (RssAnon, KiB) | Before open | After open | Before close | After close |
|---|---:|---:|---:|---:|
| 200 KB, repeated block | +12,100 | **+8,076** (-33%) | +7,640 | +5,012 |
| 1 MB, repeated block | +42,460 | **+32,108** (-24%) | +37,820 | +10,384 |
| 200 KB, unique lines | +26,200 | **+12,172** (-54%) | +26,200 | +12,172 |
| 1 MB, unique lines | +97,348 | **+46,184** (-53%) | +85,816 | +35,204 |
| Idle, 5 notes (`perf.sh 5`) | 9.3 MB | 9.3 MB | | |

The goal rows (200 KB +4 MB, 1 MB +20 MB, close within 0.3 MB of idle) are **not met**. The probe now
renders three frames after the close so GPUI releases the closed note's layouts; the "before" column was
re-measured with it (the old probe gave the same numbers, to 50 KiB).

Where it went. heaptrack on the 1 MB unique note (`heaptrack` from the Nix store, peak by site): 78.6 MB
at the peak with only change 1 below, 63.5 MB with all three. The first frame has no shaping band yet, so it shaped every
row and kept the shaped line, the run-cache entry and the layout of each; a 1 MB note has about 66,000
rows. Nothing is live at exit, so the +85 MB that stays after closing is freed memory glibc keeps
(fragmented small blocks), not data. Three changes in `vendor/zorite-editor` (`PATCH.md`, "First-frame
memory"), each measured on top of the one before (1 MB unique, open): shared empty row 97.3 -> 92.7,
provisional band 92.7 -> 58.7, short-line measure 58.7 -> 46.2 MB.

1. **`Lines`: a windowed-out row is `None`.** `WrappedLine::default()` allocates two `Arc`s (about 160
   bytes), and every row outside the shaping band held one: 10 MB at 66,000 rows. The rows now read back
   as one shared empty line. 1 MB repeated, open +42.4 -> +35.5 MB.
2. **A provisional band.** With no band published, a markdown note of 400+ rows assumes it opens at
   its top: a plain row more than two viewports down is measured (its height and wrap rows are cached,
   so every row top is exact) and its shaped line, run cache entry and display map are dropped at once.
   `prepaint` asks for another frame if the real viewport is not inside the assumed band.
3. **Measure a short ASCII row without shaping it.** A line whose bytes at 1.2 em fit the wrap width is
   one row of the plain row height (ASCII glyphs advance under 1.2 em). Blank and short lines are most
   rows; this also skips their layout-cache entries.

Same change, speed (`typing_frame_cost` and `open_note_cost`, 3 rounds, medians; test profile): 1 MB
keystroke 26.9 -> 23.9 ms (-11%), 200 KB 5.7 -> 4.8 ms (-17%), first frame of a 1 MB note 31.4 -> 27.4
ms, "load and editor" 48.0 -> 34.7 ms; a steady frame of a 1 MB note 6.35 -> 6.70 ms (+5%, the `Lines`
indirection; PERFORMANCE.md Run 25).

### Where the idle 9.3 MB is (nothing to cut cheaply)

`smaps` and heaptrack on the idle app (private headless sway, 5-note vault, this build):

| Part | `RssAnon` |
|---|---:|
| `libLLVM` relocations (RADV links it) | 2.12 MB |
| `[heap]` | 4.07 MB: arenas see below, driver (RADV, NIR, cache) about 1.45, SQLite 0.77, taffy node vectors 0.62, ksic 0.40, gpui other 0.36, fonts 0.22, zbus/async 0.15, jiff zone list 0.11 |
| Anonymous mappings | 1.94 MB: GPUI element arenas 1.3 (824 KB and 492 KB touched of two 1 MB chunks), thread stacks about 0.6 |
| `libvulkan_radeon` relocations | 0.44 MB |
| Main stack | 0.27 MB |

The first frame's element tree is 400 elements at about 1.25 KB (500 KB used per frame, 0.82 MB at the
first frame's peak; a patched `gpui-pre` printing the arena at each clear). `Div` plus `Style` is
GPUI's size, so only fewer elements help: that is the Home view's work (M61-005). The fallback arena
(used outside a draw) is never touched. SQLite's 0.77 MB is mostly pages written by the first index
build in a fresh data directory (`perf.sh` creates one per run; an existing index starts lower) and
an in-memory journal; a page-cache cap cannot help a 5-note index.

### Per-driver idle (what a driver costs)

| Driver | Idle `RssAnon` private part of the driver | `RssFile` of the driver |
|---|---|---:|
| RADV, Mesa 26.3.1 + LLVM 21.1.8 (Nix, this host) | `libLLVM` 2,124 KiB, `libvulkan_radeon` 436 KiB, driver heap about 1.45 MB | `libLLVM` 25.3 MB, `libvulkan_radeon` 5.4 MB, `libvulkan` 0.6 MB |
| RADV, Mesa 26.2.8 (freedesktop 25.08 Flatpak runtime, installed ksic build of an older commit, PIE, 29 threads) | `libLLVM` **1,072 KiB**, `libvulkan_radeon` 420 KiB | `RssFile` 65.6 MB in all |
| Intel, NVIDIA, macOS, Windows | not measured: no such hardware on this host | |

The Flatpak run (`flatpak run io.github.quesadx.ksic` against a private headless sway) shows the
runtime's `libLLVM` pays half the relocation memory of the Nix one, so the 2.1 MB is a property of how
that LLVM is linked, not of ksic. The driver stack is about 32 MB of the 77.5 MB idle total; the
`ksic` binary's own text is another 32.5 MB of `RssFile`.

### Tier 3 (a renderer with no GPU driver)

Measured, not prototyped: a CPU raster path would drop the driver's private memory (libLLVM 2.1,
libvulkan_radeon 0.44, driver heap about 1.45: about 4 MB) and its 32 MB of file pages, and would add a
framebuffer in shared memory: 1280x720x4 is 3.7 MB, 1920x1080x4 is 8.3 MB, 4K is 33 MB, and a
compositor needs two to three of them. So it does **not** pay for `RssAnon` at 1080p and above, and it
pays about 32 MB of the 77.5 MB total resident. That is a stack change (a new rasteriser under
`gpui-pre`) and a month of work for one of three numbers; recorded as a follow-up task, no decision
requested.

### Tried and rejected (this run)

| Idea | Result | Why not |
|---|---|---|
| Static glibc thresholds in the re-exec (`trim_threshold=131072`, `top_pad=0`; any one disables the dynamic mmap threshold) | 1 MB repeated open +32.2 -> +24.6 MB, after close +10.5 -> +3.5 MB; idle 9.26 -> 9.22 MB | 1 MB keystroke 22.5 -> 37 ms (+65%), 200 KB 4.6 -> 6.9 ms, a steady 1 MB frame 6.7 -> 12.9 ms: every frame builds 14 MB of per-row vectors, which now mmap and fault each time. Revisit after the dense per-frame channels go (M61-017) |
| `malloc_trim(0)` | an `LD_PRELOAD` shim trimming every 20 ms returned a closed 1 MB unique note to +0 MB | needs `unsafe`; proposed as [D-0074](decisions/0074-trim-the-heap-after-large-notes.md) |
| Estimate the wrap rows of rows outside the band, refine when they scroll in | not built | a jump to a far row (Ctrl+End, find, outline) would land on an estimated position and the exact shaping then moves it; the exact measure above keeps every top identical |
| `PRAGMA cache_size` cap | not built | the 5-note index touches about 100 pages, below any cap |

## Run 16 - 2026-12-19 (task M61-001): no system font database at start

`scripts/perf.sh 5`, fat-LTO release, same build with `KSIC_SYSTEM_FONTS=1` (the old eager scan)
against the default (D-0073): `RssAnon` 9.8 -> 9.3 MB (9,812 -> 9,288 KiB median, raw 9,248-9,460),
`RssFile` 74.2 -> 68.3 MB, total resident 84.0 -> 77.6 MB. 614 `FaceInfo` records, their path
strings and the font files' mapped pages are no longer touched until a glyph needs them. A note
with CJK or emoji scans once and pays it back (the scan allocates what it did before). Details
and the 59 -> 37 ms start: PERFORMANCE.md Run 24.

## Run 15 - 2026-12-17 (task M54-001): re-measured for 0.1.3-preview

No memory change. `scripts/perf.sh` (the Run 14 method) gives `RssAnon` 9.8 MB (9,792 to 9,856 KiB over
5 runs), `RssFile` 73.1 MB, 21 threads, for both the Run 14 commit and `HEAD`: the README's "about
10 MB" is this number. Shells that export `VK_ICD_FILENAMES` read 10.7 MB, because the Vulkan loader
then opens every driver (the pin in D-0066 is skipped); see PERFORMANCE.md Run 20.

## Run 14 - 2026-12-17 (task M53-001): single-digit idle memory

Host as Run 2 (Ryzen 5 7530U, RADV, Linux 7.3.6). Private headless sway 1280x720, real GPU,
clean `XDG_*` directories with the welcome guide already dismissed (a first run holds the guide
and reads about 0.5 MB higher), 5-note vault, `MALLOC_ARENA_MAX=1`, `RssAnon` 9 s after launch.
Headline pair is the fat-LTO release build (`cargo build --release -p app-ui`; a build that also
names `-p app-cli` unifies features and starts a 12-thread tokio runtime, so build `app-ui` alone),
`main` at 1c8f0a2 against this branch, 5 alternating runs each:

| Idle, 5-note vault | `main` | M53-001 | Change |
|---|---:|---:|---:|
| `RssAnon` | 13,204 KiB (13.2 MB) | **9,812 KiB (9.8 MB)** | **-3.39 MB (-26%)** |
| `RssFile` (clean, shared) | 76.2 MB | 73.7 MB | -2.5 MB |
| Total resident | 89.4 MB | 83.5 MB | -5.9 MB |
| Threads | 29 | 21 | -8 |
| Idle context switches | 32.6 /s | 6.0 /s | -82% |
| Start to first render (7 runs) | 63 ms | 58 ms | -8% |
| CPU in the first 6 s (5 runs) | 90-100 ms | 80-90 ms | -10% |
| Stripped binary | 60.09 MB | 57.01 MB | -3.1 MB |

Spread over the 5 runs is 9,792 to 10,000 KiB (new) and 13,176 to 13,240 KiB (`main`). It is
driven by one thread: the AccessKit AT-SPI thread's stack high-water mark varies between about 60
and 500 KB from run to run. A desktop with a live accessibility bus may read differently.

Where the 3.4 MB went. Non-LTO builds (LTO off, 16 codegen units, faster to build), 5 alternating
runs each unless stated, medians:

| Step | `RssAnon` | Step change |
|---|---:|---:|
| `main` (PIE) | 14,198 KiB (2 runs) | |
| Fixed-address link, `app-ui/build.rs` ([D-0070](decisions/0070-fixed-address-executable.md)) | 10,792 KiB (2 runs) | -3.4 MB |
| One Vulkan command buffer per batch, not 2 (`vendor/wgpu-hal`) | 10,568 vs 10,660 KiB | -92 KiB |
| Vault watcher wake by channel, debouncer tick = timeout | 10,552 KiB | within noise |
| At most 4 GPUI background workers ([D-0071](decisions/0071-cap-background-workers.md)) | 10,192 vs 10,552 KiB | -360 KiB |
| glibc tcache 2 chunks, 256 B max, set by the existing re-exec | 10,004 vs 10,216 KiB | -212 KiB |

**Fixed-address link.** A PIE is patched by the loader at every start; each patched page of
`.data.rel.ro` (vtables, `&str` constants) is private. `smaps` showed 3.65 MB of `Anonymous` in the
read-only-after-relocation mapping of `app-ui`. `-no-pie` resolves them at link time; the same
pages are now clean file pages. Linking only the final binary is enough (a whole-tree
`-C relocation-model=static` build read 11.2 MB against 11.3 MB for the link flag alone, first-run mode).
This reverses a rejection in Run 2 and trades ASLR of the main image for the memory; it is a
proposed decision, with `KSIC_PIE=1` to keep a PIE build.

**Workers.** Pinning the same binary to 12, 4 and 2 CPUs read 10.55, 10.19 and 10.08 MB: about
41 KB per idle thread. `vendor/gpui-pre-linux` caps the pool at 4 (`KSIC_WORKERS` overrides).

**tcache.** Each thread keeps up to 7 freed chunks in each of 64 size classes. Two chunks up to
256 B kept the allocation speed (typing probe, 3 rounds, 2 KB / 20 KB / 200 KB / 1 MB: 1.0 / 1.57 /
7.6-7.9 / 34-35.6 ms with the default and 1.0 / 1.56-1.57 / 7.5-7.9 / 34.2-34.5 ms with the
tunables, same noise) and took most of what disabling it takes.

Tried and rejected, with the measurement:

| Idea | Result | Why not |
|---|---|---|
| `glibc.malloc.tcache_count=0` | -0.29 MB, keystroke +4% (20 KB, 200 KB), +6% (1 MB) | `tcache_count=2:tcache_max=256` is -0.23 MB for no measurable cost |
| Fixed `mmap_threshold`/`trim_threshold`/`top_pad` | -0.10 to -0.13 MB | Every 128 KB+ buffer would mmap and fault on each growth of a large note |
| `MALLOC_ARENA_MAX=1` set in code | 10.20 vs 10.20 MB idle | Idle shows no difference (the wrapper still sets it for the in-use case of Run 2) |
| `jiff` without `tzdb-zoneinfo` (no 600-file zone walk, 110 KB) | not built | `gpui-base` depends on `jiff` with default features, so the feature stays on |
| Smaller SQLite page cache bulk (2 connections x 87 KB) | not built | the 20-page bulk is allocated by the first statement, before `PRAGMA cache_size` can run |
| Drop the power-mode D-Bus listener and AccessKit | about 0.4 MB (2 `blocking` + 3 `zbus` + 1 AT-SPI threads and heap) | battery-saver frame throttling and screen-reader support are product features |
| Mono-font probe in `gpui_component` (32 faces, 108 KB) | not changed | runs inside `gpui_component::init` before ksic's theme can set its own family |

What is left (LTO `smaps` read after the link step and before the worker and tcache steps, so heap and
stacks are about 0.5 MB smaller now): heap 4.9 MB (GPUI scene and layout vectors grown by
doubling on the first frame 1.5, fonts 0.5, RADV 0.7, SQLite 0.35, loader and `dlopen` 0.35, the
rest small); the 824 KB touched part of GPUI's 1 MB element arena; thread stacks 1.4 MB;
`libLLVM` relocations 2.1 MB and `libvulkan_radeon` 0.44 MB, which only a driver change removes.

Reproduce: the harness scripts are not in the tree. The method is `WLR_BACKENDS=headless sway` with a
short `XDG_RUNTIME_DIR`, `unset DISPLAY VK_ICD_FILENAMES` (a set `VK_ICD_FILENAMES` skips the
Vulkan pin and reads 1 MB higher), `env MALLOC_ARENA_MAX=1 <binary> <vault>`, then
`grep -E 'RssAnon|RssFile' /proc/<pid>/status` after 9 s and `smaps` for the split.

## Cached shaping - 2026-12-17 (task M52-002)

The cross-frame shaping cache (PERFORMANCE.md Run 12) holds a copy of a note's per-row slots.
Stored densely it cost +9.4 MiB on a 1 MB note (+18%); stored sparsely and sharing the shaped
lines it costs nothing measurable (1 MB open +51,144 KiB against +51,172 KiB, 200 KB +10,604
against +10,784 KiB; `open_note_memory`, two runs each). Documents under 400 rows are not cached.

## GPU blocks and the note's second copy - 2026-12-17 (task M52-001)

Host as Run 2. Release (LTO off, 16 codegen units), `MALLOC_ARENA_MAX=1`.

**GPU (idle, 1280x720 window, private headless sway, real RADV GPU, 2 runs each, both agree to the KiB).**
`drm-total-vram` from `/proc/<pid>/fdinfo`; `RssAnon` unchanged (16.6 MB):

| Step | VRAM |
|---|---:|
| Before | 44,640 KiB |
| 4 MB blocks only (the 4 MB subpixel atlas needed its own block) | 48,736 KiB |
| 512x512 atlases and 512 KB instance buffer only (8 MB blocks hid it) | 44,636 KiB |
| Both ([D-0069](decisions/0069-smaller-gpu-blocks.md), accepted) | 40,536 KiB (-4.1 MB, -9%) |

A screenshot of the first frame (grim, same sway) renders correctly. Command:
`nix develop -c ./run.sh target/release/app-ui` where the script starts
`WLR_BACKENDS=headless sway`, launches the binary with clean `XDG_*` and reads
`/proc/<pid>/status` and `fdinfo` after 9 s.

Tried and rejected: `Depth16Unorm` (VRAM 40.5 -> 32.4 MB) because depth is the primitive
index scaled to 0..1, so a frame over 65,535 primitives (every glyph is one) would
z-fight. `desired_maximum_frame_latency` 1: VRAM identical (the driver keeps its minimum image
count). The rest of the 40 MB is the driver (three swapchain images, shader binaries,
rings) and sits at its floor.

**Second copy of a note.** `saved: String` held every open clean tab's text beside the
editor's buffer (the agent's finding in M51-001 was right). It is now the length and the
BLAKE3 hash (`SavedText`); dirty is "length differs, or the hash of the buffer differs"
(about 0.3 ms per MB, only when the length matches). 1 MB note, probe
`KSIC_BENCH_SIZES=1000000 cargo test --release -p app-ui --lib open_note_memory -- --ignored --nocapture`,
two runs each:

| | Open |
|---|---:|
| Before | +54,220 KiB |
| After | +51,172 KiB (-3.0 MiB, -5.6%) |

Saves one note size per open tab (and the `to_owned` peak on open and on every save).

Found: after closing a 1 MB note the process keeps +33 to +51 MiB (glibc keeps the freed
small blocks; reopening reuses them, +2 to +9 MiB, so it is retention and not a leak).
Returning it needs `malloc_trim` (`unsafe`, forbidden); not done.

## Large-note memory - 2026-12-16 (task M51-002)

Release (LTO off, 16 codegen units), `MALLOC_ARENA_MAX=1`, headless `#[gpui_kit::test]` harness
in one process, `RssAnon` before opening a note and after four frames; the same mixed-Markdown
fixture as PERFORMANCE.md Run 10 (about 66 rows per KB, so row-heavy). Probe:
`KSIC_BENCH_SIZES=200000,1000000 cargo test --release -p app-ui --lib open_note_memory -- --ignored --nocapture`.
Two runs agree to the KiB.

| Step | 200 KB note | 1 MB note |
|---|---:|---:|
| Before | +20.9 MiB | +114 to +122 MiB |
| `ShapedDoc` reserved at the line count (no doubling) | +16.5 MiB | +72.7 MiB |
| `Option<Box<TableRow>>` | +12.8 MiB | +53.0 MiB |
| `Option<Box<RtlRow>>`, `Option<Box<Block>>` | +11.6 MiB | +40.7 MiB |

1 MB: -65% (about 118 to 41 B per source byte). massif's peak heap on the 1 MB open went from
133 MB to 60 MB; before, 66% was the editor's per-row vectors. Why: each row held a slot for a
table row (152 B), a widget (104 B), a gutter mark (48 B) and a bidi layout (112 B) although
nearly every row has none, and the vectors grew by doubling, so 66,000 rows held 131,072 slots.
Now the slot is a pointer and the vectors are exact. The same change took a 1 MB note's steady
frame from 47.9 to 30.3 ms (fewer bytes to fill and copy).

Left: `WrappedLine` slots, the offscreen placeholder layout (about 50 B a row), decoration runs for
code rows, `saved: String`. Notes under 200 KB were not measured separately (the 200 KB row
above is the smallest); idle RAM and start are unchanged, so the README table is too.

## Open note copies - 2026-12-16 (task M51-001, finding only)

No RAM was changed or measured this run. Reading the open path: `NoteBody::Loaded` keeps
`saved: String` beside the editor's own buffer (`editor.text().to_owned()`), so a clean tab holds
its note twice. PERF-009's shared-rope saving no longer applies because `EditorState::text()` is
a `&str`. Cost is one note size per open tab (about 1 MB for a 1 MB note), small beside the
editor's 22 B per source byte. Option when it matters: keep a hash and length and compare on
save. Not done; see PERFORMANCE.md Run 10.

## Math rendering - 2026-12-15 (task M33-001)

Release (fat LTO) builds of `main` before and after M33-001, same build directory, under
Xephyr (llvmpipe, so the absolute numbers sit above Run 2's real-GPU ones; only the
delta counts). 3 runs each, `RssAnon` 12 s after launch:

| Metric | Before | After | Change |
|---|---:|---:|---:|
| Stripped binary | 51.85 MB | 53.94 MB | +2.08 MB (KaTeX fonts, layout tables, `ratex`) |
| Idle, 5 notes, no math | 34.2-35.3 MB | 34.5-34.8 MB | 0 (within spread) |
| One note open with 5 formulas | 35.6-36.5 MB | 37.0-40.8 MB | +1.4 to +4 MB (2x rasters and the parsed font set) |

A vault with no math pays only the binary size: nothing is typeset until a formula is
painted. One formula typesets in about 1.3 ms in a debug build
(`shell::math::tests::one_formula_typesets_quickly`).

## Drawings - 2026-12-15 (task M35-005)

Release (no LTO), `MALLOC_ARENA_MAX=1` as the packaged build sets it, `RssAnon` 25 s after
start, under Xephyr (llvmpipe, so absolute numbers are higher than on a real GPU; the
differences are what matter). Same fixture as PERFORMANCE.md Run 6.

| State | `RssAnon` | Change |
|---|---:|---:|
| Home only, 1 note | 34.9 MB | - |
| A 5-element drawing open | 36.1 MB | +0.7 MB (default malloc run) |
| The 5,000-element, 2.4 MB drawing open | 49.8 MB | +15 MB; 54.9 MB after ten refits |

No drawing open means no change: the crate adds no thread, timer or global state.

What it took: parsing the scene through a generic JSON tree held about 40 MB the allocator
kept (idle 75 MB); reading each element from its raw text brought it to 50 MB. Painting every
element as a path made GPUI keep each path's vertices for the frame (another 14 MB after
refits); drawing elements under 12 px as swatches stopped that growth.

## Run 2 - 2026-12-14 (task M32-002)

### Result

Release (fat LTO), real GPU (RADV), 3 runs each; "in use" is six Tasks ↔ Home switches on
the 5,000-note vault:

| Metric | Before | After | Change |
|---|---:|---:|---:|
| `RssAnon`, in use (5,000 notes), RAM-005 | 52-60 MB | 32-33 MB | **-40%** |
| `RssAnon`, idle, 5 notes, RAM-006 | 18.0 MB | 16.3 MB | -10% |
| **Packaged build (`nix build`), idle, 5 notes** | 17.4 MB | 15.8 MB | **-9%** |
| **Packaged build, idle, 5,000 notes** | 26.8-27.8 MB | 24.1-24.7 MB | **-11%** |
| **Packaged build, in use, 5,000 notes** | 52-60 MB | 30.5 MB | **-45%** |
| Process CPU over the in-use run (packaged) | 310-331 ticks | 232-252 ticks | lower |
| `RssAnon`, idle, 5,000 notes | 26.8-27.8 MB | 25.8-26.7 MB | -1 MB |
| `RssAnon`, idle, 5 notes | 17.4 MB | 17.2 MB | 0 |
| `RssFile`, idle | 81 MB | 79 MB | -2 MB |
| Launch to first render (real GPU, 5,000 notes) | about 170 ms | about 170 ms | 0 |

Idle grew since Run 1 (16.5 → 17.4 MB small, 24.3 → 27 MB big) with M18-M31's features;
PERFORMANCE.md Run 5 also removed an idle watcher loop that held about 29 MB more under
llvmpipe.

### Environment and method

- Same host as Run 1. The app runs on a private headless sway
  (`WLR_BACKENDS=headless`), which uses the real GPU and never shows a window on the
  desktop; `wtype` drives keys, `grim` takes screenshots, and `/proc/<pid>/status` gives
  `RssAnon`/`RssFile`. Xephyr is not used: it forces llvmpipe (Run 1's note).
- Heap: `heaptrack --record-only` (a vault holding a git repository cuts the trace short
  when ksic spawns `git`, so the large fixture had no repository). Allocator questions:
  `MALLOC_ARENA_MAX`, glibc tunables and a test-only `LD_PRELOAD` shim calling
  `malloc_trim(0)`. GPU memory: `drm-total-*` in `/proc/<pid>/fdinfo`.
- Run-to-run spread is about ±1 MB idle and several MB in use, so every row is 3 runs.

### Where the memory is (idle, 5-note vault, 17-19 MB `RssAnon`)

| Bucket | Size | Owner |
|---|---:|---|
| Live heap | ~9.7 MB | RADV command buffers 2.6, GPUI app state 2.1, naga shader IR 0.8, fonts 0.4, layout and paint ~1.5, software Vulkan ICD 0.3 |
| Relocated data of the binary and libraries | ~6.4 MB | ksic 3.0 (PIE `.data.rel.ro`), `libLLVM` 2.1 (RADV links it), Vulkan ICDs 1.3 |
| Thread stacks, arenas, driver mappings | the rest | 29 threads (12 GPUI workers) |

GPU memory (not in `RssAnon`): about 50 MB VRAM and 10 MB GTT, the same for 5 or 5,000
notes; swapchain, depth texture, atlases and the instance buffer at 1440×900.

On the 5,000-note vault the live heap adds about 5 MB: the 10,000-task list Home reads
(2.2 MB), the SQLite page cache (0.7 MB), note lists and layout.

### Applied

#### RAM-005 - one glibc malloc arena (D-0056)

- **What:** the Nix wrapper sets `MALLOC_ARENA_MAX=1` (`--set-default`, so a user's own
  value wins). It covers `nix run`, `nix profile` and `scripts/install.sh`.
- **Why:** each background load (task list, index rescans, search) lands on one of GPUI's
  worker threads, and glibc gives each thread its own arena. Each arena kept a peak-sized
  copy: switching views crept 27 → 52-60 MB. A `malloc_trim` shim held the same run at
  28-33 MB, so the growth was freed memory, not live data. One arena reuses it.
- **Measured:** in use 52-60 → 32-33 MB; idle -1 MB on the big vault. Process CPU over the
  switching run 310-331 → 333-367 ticks, inside the spread; `MALLOC_ARENA_MAX=2` measured
  36-37 MB with the same CPU. First render unchanged (about 170 ms both ways, 10 runs).
- **Where:** `flake.nix`, [D-0056](decisions/0056-one-malloc-arena.md).
- **Limit:** a binary started without the wrapper (`cargo run`) keeps glibc's default.

#### RAM-006 - Vulkan command buffers in batches of 2 (D-0057)

- **What:** vendored `wgpu-hal` 30.0.2 with `ALLOCATION_GRANULARITY` 2 instead of 16.
  Each encoder allocated 16 command buffers up front; GPUI records one or two per frame,
  and RADV keeps about 160 KB of heap per allocated buffer.
- **Measured:** idle `RssAnon`, 5-note vault, 18.0 → 16.3 MB (-1.8 MB, -10%; non-LTO
  builds, 3 runs each, real GPU).
- **Where:** `vendor/wgpu-hal`, `[patch.crates-io]` in `Cargo.toml`,
  `vendor/wgpu-hal/PATCH.md`.

### Tried and rejected

| Idea | Result | Why not |
|---|---|---|
| Call `malloc_trim(0)` after big loads | -0.8 MB idle; in use similar to RAM-005 | needs `unsafe` FFI (forbidden in our crates); the one-arena setting gets the same result without code |
| `glibc.malloc.trim_threshold=0`, lower `mmap_threshold` | -0.9 MB idle | the growth is in other arenas, not the top of the main heap |
| Closing tabs to free memory | closing 40 tabs left `RssAnon` higher | not a leak: a probe showed the closed editor and preview entities are dropped; the rise was arena retention (RAM-005) |
| Load only the Vulkan ICD in use (`VK_LOADER_DRIVERS_SELECT`) | about 1 MB | `libLLVM` stays (RADV links it) and the software fallback is lost (Run 1) |
| Non-PIE binary to skip 3 MB of relocations | not built | gives up ASLR for an app that parses untrusted files |
| Fewer swapchain images (`desired_maximum_frame_latency: 1`) | not built | about 5 MB of GPU memory against frame pacing |

### Not measured

- Intel and NVIDIA drivers, macOS and Windows (as in Run 1).
- Sessions longer than the scripted runs (minutes, not hours).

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

## Drawings (M35-009)

- `huge100k.svg` (100,000 elements) open at fit zoom in the release app under Xephyr:
  RSS about 536 MB including the scene, index, live text and cached raster tiles (was
  about 1.3 GB during an early tile experiment that rendered 1032 px tiles; fixed by
  rendering 516 px tiles at scale 0.5).
- Tile cache hard budget: 96 tiles and 96 MB (`drawing_tiles.rs` constants). A 516x516
  BGRA tile (`512 + 2*2` overlap) is 1,065,024 bytes, so the byte cap holds 90 tiles
  (~95.9 MB); the tile count cap is never the binding one. Unit test
  `cache_never_exceeds_tile_or_byte_budget` checks both.
- Below 300 visible elements no tiles are rendered and painting is the old live path;
  idle RSS with no drawing open is unchanged (drawing state exists only for open tabs).

## PDF viewer and tab drag - 2026-12-16 (task M49-001)

Host and method: same NixOS host as Run 2. PDF numbers are exact bytes from the release
test harness (`Pdfs::cache_bytes`, `KSIC_BENCH_PDF=/tmp/opencode/m49/slides.pdf`,
LTO off, 16 codegen units) and the real-app run uses release (no LTO) under private
headless sway (1440×900, real GPU, clean XDG dirs, `MALLOC_ARENA_MAX=1`, 3 s after
launch, workspace restoring `slides.pdf` as the selected tab).

| Metric | Before | After |
|---|---:|---:|
| Page cache held after hiding a PDF tab (one 1440×810 raster) | 4,147,200 B | 0 B |
| Page cache held by PDF tabs not in the main or split pane | up to 64 MB / 32 pages each | 0 B (parsed `Pdf` kept while the tab is open) |
| Tear-off of an open PDF: page cache in the new window | rebuilt empty (read + parse + raster again) | 4,147,200 B carried with the parsed document |

What it took: `Pdfs::retain_visible` clears the page cache and forgets in-flight jobs for
every document no pane shows; results that arrive from a hidden job are dropped before
they can re-populate the cache, and GPUI's image atlas drops the textures once the
`Arc<RenderImage>`s are released. `Pdfs::take` moves an open `PdfDoc` into the torn-off
window with its jobs cleared so the cached pages paint on the first frame.

Deliberate ceiling (`shortcut:` in `pdf.rs`): the parsed `Pdf` (the file's compressed
bytes) stays resident for every open PDF tab even when hidden; only rasters are released.
Switching back to a hidden PDF keeps the instant re-open (D-0068); upgrade when several
large PDFs open in the background make their document bytes matter.

Real-app context (not a before/after; hiding a tab needs input): with `slides.pdf`
selected, `RssAnon` 38.4 MB and `RssFile` 91.4 MB, holding two 1440×810 rasters
(9.3 MB of pixel data) plus the parsed 1.26 MB file and the normal app/GPU baseline.
