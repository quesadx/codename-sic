---
id: M50-001
title: Tab strip, split pane and drop motion on the one figure
phase: M50
status: done
depends_on: []
branch: task/M50-001-tab-rail-motion
---

## Goal

Tabs and the split pane move the way the rest of the app moves. When a tab leaves the
main strip (split out, closed, torn off) its slot collapses on the one 150 ms figure and
the tabs after it slide into the gap. When a tab comes back (unsplit, dropped back on the
main pane) its slot grows back into place. A new tab fades in. The split pane slides open
and shut with its content, instead of appearing and vanishing at once. Drag feedback
matches between the notes tree and the tab strip: the preview settles in on the shared
figure and drop targets highlight instantly.

## Context

[DESIGN.md](../DESIGN.md) Splits and tab drag, Tabs, Structure (rail), Motion;
`app-ui/src/shell/` `motion.rs` (the figure, `Tween`, `Repaint`), `strip.rs` (new: the
strip's frame plan), `tabs.rs` (tab strip render, split-exit deferral), `split.rs` (split
and tab drag, split exits), `content.rs` (pane layout). D-0045 (views are tabs), D-0049
(rail actions). The kit `TabBar` takes only `Tab` children, so slot widths and opacity are
driven per frame from motion state rather than wrapped in `with_animation`.

## Scope

In:

- Strip slot motion, planned from the strip's last layout: a removed tab becomes an
  inert collapsing slot (width to zero) that the tabs after it follow; a tab that
  re-enters the strip grows from zero to its remembered width; a new tab fades in. A
  replaced note (same tab position, new path) stays instant.
- Split pane motion: opening grows the pane's share of the content area from zero and
  the main pane gives way; closing keeps the pane's content on screen while it shrinks,
  and the tab rejoins the strip only when the figure settles. The pane is laid out at its
  full half width and slides in or out of a clipped content area, so its content does
  not reflow during the figure.
- Reduced motion settles every figure immediately.
- Drop targets: the split drop zone highlights instantly, with the notes tree's
  `list_active` fill and accent outline.
- DESIGN.md Splits, Tabs, Motion and building-UI sections, and ARCHITECTURE's app-ui
  module list, updated for the new anatomy.

Out:

- Tab selection and content swaps stay instant (keystroke rule).
- Reordering tabs by dragging inside the strip.
- Rail button motion beyond what the strip and sidebar already do.
- The uncommitted Notes-cell fix in the main checkout (not on `main`, not touched).

## Acceptance criteria

- [x] Closing or splitting out a main tab collapses its slot over ENTER and the following tabs slide without a jump (`closing_a_tab_holds_its_slot_then_the_tabs_after_it_slide_over`).
- [x] A tab that rejoins the strip grows back to its remembered width over ENTER (`moving_a_split_tab_back_grows_it_into_the_strip_as_the_pane_closes`, `a_tab_rejoining_the_strip_grows_to_its_remembered_width`).
- [x] A new tab fades in over ENTER; a replaced note does not animate (`a_new_tab_fades_in_and_a_replaced_note_stays_instant`).
- [x] Opening a split pane slides it in from its edge while the main pane narrows; closing it keeps its content until the figure settles (`a_split_pane_slides_in_from_its_edge_while_the_main_pane_gives_way`, `closing_the_split_keeps_its_tab_until_the_pane_has_closed`).
- [x] Reduced motion makes every slot and pane change land immediately (`reduced_motion_closes_a_tab_at_once`).
- [x] Split drop zone highlight is instant and uses the tree's drop fill and outline (`tab_drop_overlay` in `split.rs`; DESIGN Splits and Motion).
- [x] DESIGN.md Motion and Splits sections describe the new behaviour.
- [x] Unit tests cover the eased figure and the strip plan: collapse, grow, fade, replacement, reduced motion and expiry (`shell::strip::tests`, 8 tests).
- [ ] `nix develop -c ./scripts/check.sh` passes. Open: its one red step is the pre-existing `app-core` test `concurrent_first_opens_do_not_report_a_locked_database` (M39-002), which fails the same way on `main` before this change. Every other step passes. Merged to `main` on the user's instruction; another agent is fixing that test.

## Verification

```
nix develop -c cargo test -p app-ui
nix develop -c cargo clippy --workspace --all-targets --all-features -- -D warnings
nix develop -c ./scripts/check.sh
```

Results: `cargo test -p app-ui` 492 passed, 0 failed (includes the new `tab_motion`
GPUI tests and the strip unit tests; split and tab tests that asserted instant state
now advance the clock). Clippy with `-D warnings` clean.

`./scripts/check.sh`: formatting, clippy, the web build, doctests, machete, status, the
dependency policy, the file seam, `cargo deny` and `cargo audit` pass. The tests step
does not: `app-core` `index::tests::concurrent_first_opens_do_not_report_a_locked_database`
fails with `DatabaseBusy` under `cargo nextest run --workspace --all-features` (three
runs in a row). It passes under `cargo test -p app-core` with default features, and the
same nextest command fails the same way on `main` (d3e8d2b) in this checkout. `app-core`
is unchanged on this branch, so the failure is the known M39-002 flake, not this change.
Since the gate is red, the branch is not merged.

UI evidence, nested Xephyr on `:137` (the recipe in README.md#ui-testing, run with the
Wayland display unset and the vault copied to scratch):

- The app starts and renders the strip, the Home tab and the rail; opening notes from
  the quick switcher adds tabs at the end of the strip with no blank gap.
- One close, watched through a temporary repaint log, produced four frames of the
  shell's per-frame repaint and then stopped; idle CPU afterwards was about 2.5%
  (the same binary was about 10% in the first seconds after launch, before any figure).
- Not captured: frame-accurate screenshots of the 150 ms figure. This nix ffmpeg build
  has no `x11grab` input, and an `import` screenshot takes longer than the figure, so
  intermediate states were not caught. An xdotool drag did not cross GPUI's drag
  threshold, so the split was not opened by pointer under Xephyr. The split and the
  collapse are verified by the GPUI tests above, which step the figure with the test
  clock and read laid-out bounds.

## Log

- 2026-12-16 agent: started; branch created from main in a separate worktree (the main
  checkout holds an unrelated uncommitted rail fix that this task leaves alone).
- 2026-12-16 agent: baseline read: the kit `TabBar` takes only `Tab` children and its
  own indicator and reveal motion apply to Pill, Segmented and Underline; the Tab variant
  has no per-tab animation hook, so slot widths come from motion state each frame.
- 2026-12-16 agent: built `motion::Tween` (executor clock, the one curve) and
  `motion::Repaint` (one pending frame), the strip plan in `strip.rs` (diffed against last
  frame's layout and child positions), split share and exit in `split.rs`, the split
  pane laid out at full width and clipped in `content.rs`, and removed the drop zone's
  fade. A split tab's close and unsplit now wait for the figure: `SplitExit` keeps the
  pane and its tab on screen, then runs the action from a timer.
- 2026-12-16 agent: fixed three things the tests found: the tab menu stayed on an empty
  strip while a ghost collapsed (the menu now counts only real tabs); split tests that
  looked up the pane at share zero now advance the clock; a test that clicked a tab index
  right after opening a calendar now lets the entrance land.
- 2026-12-16 agent: visual check under Xephyr as in Verification; repaint log removed
  afterwards; `cargo fmt` clean.
- 2026-12-16 agent: the user asked for the change on `main` with the M39-002 test left
  red for another agent. Fast-forwarded `main`, then pushed `origin main`.

## Result

Shipped and merged to `main` (fast-forward) on the user's instruction. The gate's tests
step is red on the M39-002 test, which fails the same way on `main` before this change;
another agent is fixing it. Every other `check.sh` step passes.

What the change does. Tabs and the split pane now move on the app's one figure:

- A tab that leaves the main strip (split out, closed, torn off) collapses its slot and
  the tabs after it slide over; a tab that rejoins the strip grows back into its place; a
  new tab fades in; a note replaced in place stays instant. Selecting a tab is still
  instant.
- The split pane slides open from its edge while the main pane gives way, and closing it
  (or moving its tab back, or closing its tab) keeps the content on screen until the pane
  has closed. The pane does not reflow during the figure.
- The split drop zone highlights instantly with the notes tree's fill and outline, so both
  drags share one preview figure and one drop-target treatment.
- Reduced motion settles everything at once. Frames run only while a figure is moving.

Evidence: 492 `app-ui` tests (8 strip unit tests, 5 GPUI motion tests, updated split and
tab tests), clippy `-D warnings`, every `check.sh` step except the M39-002 test, and the
Xephyr notes above. The graph refresh (`graphify . --update`) could not run here: its
docs pass needs a model API key, which this environment does not have; the code graph
refreshes through the git hooks on commit.

Deliberate limits, recorded in the code or as follow-ups:

- Tearing a split tab off into a new window still removes its pane at once; the window
  change is the figure there. Follow-up [M50-002](M50-002-split-tearoff-swap-motion.md).
- Swapping a main tab with the split tab is instant (a replacement); the same follow-up.
- The rail adds no motion of its own: its view cells open tabs, which now enter with the
  strip's figure, and its sidebar toggle keeps the width motion it already had.
