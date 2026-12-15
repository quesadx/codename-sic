---
id: M35-010
title: Drawing properties panel redesign, with hide/show and right-panel motion
phase: M35
status: doing
depends_on: [M35-009]
branch: task/M35-010-drawing-properties-redesign
---

## Goal

The drawing tab's left properties panel stops being a tall stack of bordered text
buttons and becomes a compact, selection-aware inspector in the app's flat, square,
one-accent style. It hides and shows on the app's one motion figure, and the right panel
(Backlinks, Outline, Events) gets the same treatment the sidebar already has: it gives
and takes its width on the 150 ms ease-out instead of popping.

One session, one mergeable change. The three parts share the motion helpers, so they ship
together; if the redesign alone runs long, cut part C (the right panel) into its own
task, never part A.

## Context

- [DESIGN.md](../DESIGN.md): Motion (one figure, 150 ms, `motion.rs`) and Rules (no
  rounded corners, no pills, no gradients, one accent that never tints a row or panel).
- `app-ui/src/shell/motion.rs`: `enter()`, `width_enter`, `overlay_enter`, `ENTER`.
- `app-ui/src/shell/render.rs::sidebar_panel` and `layout.rs::toggle_sidebar`: the
  pattern to copy (a `*_motion: Option<u64>` sequence, kept mounted until a timer clears
  it, `closing` runs the curve backwards).
- `app-ui/src/shell/panel.rs` and `layout.rs::toggle_right_panel`: the right panel.
- `app-ui/src/shell/drawing.rs`: the panel (`drawing-props`), the hide/show button
  (`drawing-props-toggle`, added after M35-009) and the `prop_button` / `export_button`
  helpers.
- [M35-004](M35-004-drawing-editing.md), [M35-006](M35-006-diagrams-shapes-arrows.md):
  what the panel has to keep offering.

## Problems today

1. Every option is a bordered text box; eight sections of them read as noise, with no
   hierarchy between a colour and a layer order.
2. It shows every section at once, whatever is selected, and fills the full canvas
   height even when it holds six rows.
3. Text where an icon says it faster (dash, edges, arrow type and heads, align, text
   align); `Distribute H`, `Backward` and the arrowhead `Start`/`End` rows wrap badly.
4. Align and Group duplicate the right-click menu.
5. Hide/show is instant, the button is a lone boxed square, and the choice resets for
   every drawing.
6. The right panel appears and disappears with no motion, while the sidebar next to it
   animates.

## Design

### A. The inspector

Follow DESIGN.md: square, flat, popover fill, hairline `border`, text in `foreground` and
`muted_foreground`, accent only for focus. No coloured boxes as chrome.

- **Anatomy.** A content-height panel (cap: canvas height minus the toolbar and the
  margins, then it scrolls) anchored under the toolbar row, 14 rem wide, not full height.
- **Header row.** The panel's title names what it edits and nothing else: the tool
  (`Pen`), the one selected shape (`Rectangle`), or `3 selected`. The hide button sits at
  the trailing edge of this row, so the panel and its control are one object. When hidden,
  the same button remains alone at the same top-left spot.
- **Sections** are label-less rows separated by a hairline, not titled boxes; a row
  shows its label only when the control is not self-explanatory (`Opacity`).
  - *Stroke*: the palette as small flat swatches in two rows; selection is the kit's
    selected-button treatment (the one the toolbar uses), not an accent ring. Width and
    dash as one icon segmented control each (three thin lines; solid / dashed / dotted).
  - *Fill* (boxy shapes only): background swatches, then an icon segment: none / solid /
    hatch / cross. `Solid` turns the fill on (fixed in M35-009; keep the test).
  - *Shape* (boxy only): sharp / round as two icons. *Arrow* (arrows only): straight /
    curved / elbow icons, and start and end heads as two compact icon segments.
  - *Text* (text or labelled shapes): font as three labels, size S M L XL, align as
    three icons.
  - *Opacity*: one control. Use the kit's slider if `gpui-kit` has one (then 0 to 100,
    keyboard steps of 10); otherwise the four presets 25/50/75/100 from M35-009.
  - *Arrange* (with a selection only): front, forward, backward, back as four icons.
    Drop Align, Distribute and Group from the panel if the context menu already offers
    them (the test `the_right_click_menu_inserts_a_stencil_and_groups_and_aligns`
    suggests it does; confirm, and keep anything the menu lacks).
- **Icons.** New SVGs go in `app-ui/assets/icons/` from Lucide (ISC; `LICENSE` is already
  there). Every icon button has a tooltip and an accessibility label, exactly as the
  toolbar's.
- **Helpers.** Replace `prop_button` with one `segment(id, items, selected)` helper that
  draws a row of equal cells sharing one outer hairline and no inner borders. It removes
  the `prop!` macro's eight-argument plumbing for the common case. Keep element ids that
  tests use (`color-N`, `bg-N`, `size-N`, `fill-*`, `dash-*`, `opacity-*`, `edges-*`,
  `arrow-*`) so the test diff stays small; change a test only where a control truly
  changes shape.
- **Visibility state.** Move `props_open` from each drawing to one `Shell` field, saved in
  the layout file next to `right_panel` (the choice should not reset per drawing). Add a
  palette command `Toggle drawing properties`; pick its key after checking the keymap for
  conflicts, or ship it keyless.

### A2. Sectioned bars (zoom bar, and the same rule elsewhere)

The app separates groups with one-hairline vertical dividers (the drawing toolbar, the
status bar cells, the tab strip's mode button). The bottom-right zoom bar was one run
of buttons; a first pass already groups it as `− 100% +` | `Fit` | `Export` with the
toolbar's `divider()`. This task finishes the job:

- Audit every cluster of controls in `app-ui` (drawing toolbar and zoom bar, the status
  bar's right side with the zoom %, calendar and tasks headers, the right panel header
  and the new inspector header) and give each group the same hairline divider where it
  is a run of unrelated buttons. Reuse one shared `divider()` helper instead of the
  per-file closures; same colour (`border`), 1 px wide, `scale::X4` tall.
- A divider separates groups, never single buttons of one group, and never sits at a
  bar's outer edge.
- Check the zoom bar and the toolbar share their height, padding and the 0.5 rem
  margin to the canvas edge, so the two floating bars read as a pair.

### B. Hide and show motion

No new figure. The panel is a floating surface, so it uses the existing floating-surface
entrance: fade in while settling 0.5 rem from above (`overlay_enter`).

- Add a `closing: bool` argument to `overlay_enter` (or a sibling `overlay_exit`) that
  runs the same curve backwards, as `width_enter` already does.
- Keep the panel mounted after a hide until `ENTER` has passed, using a
  `props_motion: Option<u64>` sequence cleared by a timer, exactly as
  `toggle_sidebar` does; a re-show during the exit bumps the sequence and wins.
- Opening a drawing shows the panel in its remembered state with no animation (only a
  toggle animates). Reduced motion needs no code: GPUI renders the settled frame.
- Update the Motion paragraph in DESIGN.md.

### C. Right panel motion (extra)

The right panel is a pane that resizes, like the sidebar, so it reuses `width_enter`.

- Add `right_panel_motion: Option<u64>` to `Shell` and set it in `toggle_right_panel`
  (shared by the View menu, the new close button and the palette), with the same
  timer-clears-it pattern.
- Extract the sidebar's mount-while-animating logic from `render.rs::sidebar_panel` into
  one small helper both panels call, rather than copying it. Inner content keeps
  `SIDEBAR` rems and is pinned to its content-side edge (`overflow_hidden` plus
  `justify_end` when the panel is on the right), so text does not reflow during the move.
- The seam border follows the sidebar side as today.
- Instant on purpose: the panel yielding to a narrow window, hiding on a view tab,
  and the first frame of a vault. Only a user toggle animates.
- Update the Motion paragraph: the sidebar and the right panel are the two panes that
  resize.

## Scope

In: parts A, B and C above; DESIGN.md Motion paragraph; icons; tests.

Out:

- New drawing features or tools; changes to `app-draw`.
- Persisting the panel's open state anywhere but the layout file.
- Animating tabs, panes, dialogs or hover (DESIGN.md says no).
- Any stack or dependency change. A new decision record is needed only if a design rule
  has to bend; if so, stop and ask.

## Acceptance criteria

- [ ] The panel shows only the sections that apply to the current tool or selection, under
      a header that names it, at content height, with hairline-separated rows.
- [ ] Dash, edges, arrow type and heads, text align and layer order are icon controls with
      tooltips and accessibility labels; no control wraps its text at 100% or 150% zoom.
- [ ] Align, Distribute and Group no longer duplicate the context menu.
- [ ] Control clusters (zoom bar, status bar's right side, panel headers) are split into
      groups by the app's vertical hairline, through one shared `divider()` helper.
- [ ] Hiding and showing the panel runs the 150 ms ease-out (fade plus 0.5 rem settle),
      including the hide, and never leaves a dead gap or an unmounted panel mid-animation.
- [ ] The hide/show choice is one setting, saved in the layout file, with a palette
      command; a drawing opens in the saved state without animating.
- [ ] The right panel opens and closes by width on the same curve, from the View menu,
      the close button and the palette; narrow-window yielding stays instant.
- [ ] Reduced motion shows the settled frame; no new animation duration, curve or loop.
- [ ] DESIGN.md Motion is updated; existing drawing and panel tests pass; new tests cover
      the motion sequence state (set on toggle, cleared after `ENTER`, a second toggle
      wins) for both panels, mirroring the existing sidebar tests.
- [ ] `./scripts/check.sh` passes.

## Verification

```
nix develop -c cargo test -p app-ui draw panel layout
nix develop -c ./scripts/check.sh
```

UI evidence under Xephyr (README "UI testing"), 1440x900, a drawing with a rectangle,
an arrow and a text label: screenshots at 100% and 150% zoom of the panel with nothing
selected, one rectangle, an arrow, text, and three shapes; the hidden state; a mid-toggle
frame if a capture can catch one (otherwise record that timing was verified by the
sequence tests); the right panel open and closed on a note. Record what was seen.
Because the animation cannot be judged from stills, also run the toggle a few times in
the live window and note that it matches the sidebar's feel.

Run `/graphify . --update` before the Result, since DESIGN.md and PLAN change.

## Log

- 2026-12-15 planned; not started.
- 2026-12-15 started on `task/M35-010-drawing-properties-redesign`; continuing partial working-tree edits that touched the panel, close button and dividers.

## Result

Filled when done.
