# D-0071: Cap GPUI's background workers at four

- Status: proposed (needs the user's sign-off before it reaches `main`; adds `vendor/gpui-pre-linux`)
- Date: 2026-12-17
- Task: M53-001

## Context

`gpui-pre-linux` starts one background worker per logical CPU. On a 12-thread host that is
12 threads that wait on a queue almost all the time. Each one keeps about 41 KB of private
memory (stack pages, TLS, thread record; measured by pinning the app to 2, 4 and 12 CPUs:
10.08, 10.19 and 10.55 MB).

## Decision

Vendor `gpui-pre-linux` 0.3.16 with one change: the executor starts `min(CPUs, 4)` workers,
never fewer than 2, and `KSIC_WORKERS=<n>` overrides the cap. The delta is in
`vendor/gpui-pre-linux/PATCH.md`.

## Consequences

- Idle `RssAnon` -0.36 MB (-3.4%), 8 fewer threads on a 12-thread host.
- Background work (PDF page raster, indexing, file reads) runs on four threads. The PDF
  viewer rasterises only the visible pages, closest first, but a burst of many visible
  pages (a tiny zoom on a long document) was not measured at four against twelve workers;
  that is the case to re-measure before accepting, and `KSIC_WORKERS` restores more.
- A `gpui-kit` bump re-applies `PATCH.md`; drop the vendor when upstream lets the embedder
  choose the worker count.
