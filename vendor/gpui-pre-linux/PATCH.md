# ksic patch: gpui-pre-linux 0.3.16

`vendor/gpui-pre-linux` is the Apache-2.0 crates.io source of `gpui-pre-linux` 0.3.16
(`git diff --no-index` against the registry copy shows the whole delta; the crates.io
`.cargo_vcs_info.json` and `.cargo-ok` marker files are dropped).

Delta:

- `src/linux/dispatcher.rs`: the background executor starts `min(logical CPUs, 4)` worker
  threads (never fewer than 2) instead of one per logical CPU. Each idle worker holds about
  41 KB of private memory, so 12 workers cost 0.5 MB; `KSIC_WORKERS=<n>` raises or lowers the
  cap. Idle `RssAnon` 10.55 -> 10.19 MB (median of 5 alternating runs, non-LTO, 12-thread host; `docs/RAM.md`, Run 14, D-0071).

Updating `gpui-kit`: if the new `gpui-pre` depends on another `gpui-pre-linux`, copy that
registry source over this directory, re-apply the delta, and update the `[patch.crates-io]`
entry. Drop the vendor when upstream makes the worker count configurable.
