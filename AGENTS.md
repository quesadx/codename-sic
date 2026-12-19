# AGENTS.md — working on ksic

ksic is a local-first, keyboard-driven desktop workspace for Markdown notes, a plain
`.ics` calendar and the Garden, built in Rust on GPUI. The rules below are durable; what
is next lives in [docs/PLAN.md](docs/PLAN.md) and `./scripts/status.sh`.

## Docs

| File | Read it for |
|---|---|
| [docs/PLAN.md](docs/PLAN.md) | Where we are, what is next, how tasks work |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Crates, on-disk layout, main flows, pins |
| [docs/PRODUCT.md](docs/PRODUCT.md) | What ksic does and for whom |
| [docs/DESIGN.md](docs/DESIGN.md) | Visual tokens, type, layout (any UI work) |
| [docs/decisions/](docs/decisions/README.md) | Why things are the way they are (ADRs) |
| `docs/tasks/` | One file per task: the record of every change |
| [docs/PERFORMANCE.md](docs/PERFORMANCE.md), [docs/RAM.md](docs/RAM.md) | Speed and memory measurement logs |
| `docs/archive/` | Finished plans, spikes, the original stack survey. History only |

Read this file, PLAN, your task file, then only the ARCHITECTURE sections and decisions
your task touches. Do not re-litigate settled decisions.

## Main focus: ultra performance

The project's top priority (the user, 2026-12-19) is to be **the fastest to open, the
lightest on RAM and the lightest on CPU**: drive our own numbers as low as they go, and
record each one measured. We do not benchmark other apps (the user, 2026-12-19, M59-001).
"Ultra" means ultra: no stopping at micro-tuning.

- The campaign is [docs/PLAN.md](docs/PLAN.md) "Next": M61-001, M61-009, M61-002, M61-005, M61-006 and M61-011 in that order. Take work from there before any feature unless the user names a
  task. Goals live in the task files (RAM: idle `RssAnon` 9.8 MB today, goal 6.0 MB,
  stretch 4.0 MB, in M61-009).
- Measure first, with `scripts/perf.sh` and the method in `docs/PERFORMANCE.md` and
  `docs/RAM.md`; record the run (host, versions, median of 5) before and after. A number
  that was not measured is not written down, and the README states measured numbers and
  makes no comparative claim. `scripts/compare.sh` drives the typing, search and scroll
  scenarios for CPU and memory per scenario (ksic only by default).
- Every change, in any task, must not regress start time, idle `RssAnon`, idle CPU or
  wake-ups beyond noise. Re-check them when a change touches startup, a timer, a thread,
  a cache, an allocation on the first frame or a vendored crate.
- If a goal cannot be met inside the current stack, measure a prototype and write a
  `proposed` ADR for the user's sign-off; do not close the task as "good enough" and do
  not change the stack without that sign-off.
- Features, data safety and the non-negotiables below never trade against speed.

## Knowledge graph

`graphify-out/` (untracked) holds a generated map of the workspace: `graph.json`,
`GRAPH_REPORT.md`, `graph.html`. It is never a source of truth; files and code win.
Query it before broad greps (`graphify query "..."`, `graphify def NAME`,
`graphify callers NAME`). The git hooks rebuild it for code on commit, checkout, merge
and rebase. Doc edits are not hooked: a task that changes `AGENTS.md` or `docs/` runs
`/graphify . --update` before writing its Result.

## Non-negotiables

- Files are the source of truth; SQLite is a rebuildable index. The database must never
  be required to read a vault.
- Atomic writes: write a temp file in the same directory, sync, rename. Never silently
  delete or overwrite a user file; unresolvable conflicts become conflict copies.
- GPUI types live only in `app-ui`. Domain crates exchange `&str`/`String`/byte ranges.
  No `gpui-kit` or GPUI dependency outside `app-ui`.
- Exact pins (`=x.y.z`) are deliberate: `gpui-kit` 0.13.0, the `opendal-*` 0.59.5
  crates, `calcard` 0.3.14, `libdav` 0.11.2, the keyring stores 1.0.1, the `ratex-*` 0.1.16 crates. Never run
  `cargo update` on them; upgrades are dedicated tasks with a decision record.
- `vendor/zorite-editor/` is the pinned `zorite-editor 0.11.13` with ksic patches (the
  gutter grip is hidden, the caret blinks, memory and speed work for large notes; the
  full list is in its `PATCH.md`). Re-apply `PATCH.md` on a zorite bump; drop a patch
  and the `[patch.crates-io]` entry when upstream covers it.
- `vendor/gpui-pre-wgpu/` is `gpui-pre-wgpu 0.3.16` with ksic patches: a Vulkan-only wgpu
  instance (GL only when Vulkan has no adapter), one precompiled shader module, smaller
  atlases and instance buffer, and no system font scan until a glyph needs one (D-0050,
  D-0066, D-0067, D-0069, D-0073, `docs/RAM.md`). Re-apply its
  `PATCH.md` on a `gpui-kit` bump.
- `vendor/wgpu-hal/` is `wgpu-hal 30.0.2` with ksic patches: Vulkan command buffers in
  batches of 1, not 16 (D-0057, M53-001), and 4 MB memory blocks (D-0069). Re-apply its
  `PATCH.md` on a `gpui-kit` bump.
- `vendor/gpui-pre-linux/` is `gpui-pre-linux 0.3.16` with one patch: at most four
  background worker threads (D-0071). Re-apply its `PATCH.md` on a `gpui-kit` bump.
- The desktop binary links at a fixed address (`app-ui/build.rs`, D-0070);
  `KSIC_PIE=1` at build time restores a position-independent link.
- Rustls with `ring` only. `openssl-sys` and `aws-lc-sys` must not appear in `cargo tree`
  (`scripts/check.sh` enforces both).
- Permissive licences only (Apache-2.0, MIT, ISC, BSD, 0BSD, CC0, Unicode, OFL,
  Zlib). No GPL/AGPL/EUPL. Exceptions are scoped in `deny.toml` with their rationale; a
  new exception needs a decision record.
- No telemetry, no required account, no secrets in the repository or config files.
  Secrets resolve from the OS keyring, with environment variables as an explicit
  fallback only (D-0032); never log or print them.
- `jiff` for time in our crates; `chrono` types appear only across the `calcard`
  boundary inside `app-calendar`.
- All remote sync (WebDAV, Google Drive, CalDAV) is dormant (D-0034, D-0072): the code and
  tests stay, but no app setting, command, keybinding or UI may call it. Nextcloud is not
  planned; the web build (D-0058 seam and entry) is.
- All file access goes through `app_core::fs`, never `std::fs` (D-0058); on the web
  build `std::fs` compiles but fails at run time.
- `unsafe` is forbidden in our crates.

## Environment (NixOS)

Local work runs inside the dev shell:

```
nix develop
# non-interactive:
nix develop -c cargo test --workspace
```

The shell provides Rust 1.100.0 (see `rust-toolchain.toml`), cargo-nextest, cargo-deny,
and the GPUI native libraries. Do not install a separate rustup toolchain.

Quality gate: `nix develop -c ./scripts/check.sh` must pass before a task is done.

CI runs the same check on Ubuntu only (macOS and Windows are off for now). Keep platform-specific code behind
`cfg` and do not assume the Linux/Wayland host.

UI evidence on this GNOME/Wayland host: `grim` and the Shell screenshot DBus call are
blocked. Run the app under a private nested Xephyr display, one per session, so parallel
agents never share window focus or screenshots: `scripts/ui.sh up`, `key`, `shot`, `down`
(details in [Driving the app](#driving-the-app-and-screenshots) below). A change that alters a README screenshot reruns
`scripts/screenshots.sh` and commits the new PNGs. If it will not start after a couple of
tries, do not block: keep polishing with tests and logs and record the skipped UI
evidence. Wayland runs are verified by process liveness and logs. Details:
`docs/archive/spikes/gpui-smoke.md`.

### Driving the app and screenshots

`scripts/ui.sh` runs the real app on its own nested Xephyr display, so parallel sessions
never fight over focus, input or screenshots (the GNOME session blocks them on the real
display). It builds the app, opens a scratch copy of `examples/vault`, and needs nothing
but Nix:

```sh
scripts/ui.sh up                 # build, start Xephyr + app (about 2 s once built)
scripts/ui.sh key ctrl+shift+p   # press keys, then wait for the screen to settle
scripts/ui.sh type "garden"
scripts/ui.sh shot garden.png    # a 1920x1080 PNG; the path is printed
scripts/ui.sh down
```

`click`, `drag`, `scroll`, `status` and `log` exist too, and `batch` runs one command per
stdin line. Run `scripts/ui.sh` with no arguments for the options (`UI_SIZE`, `UI_ZOOM`,
`UI_PROFILE`, `UI_SESSION`). If Xephyr will not start after a couple of tries, do not
block: keep polishing with tests and logs, and record that UI evidence was skipped.

**Refreshing the README screenshots** is one command, about 40 seconds:

```sh
scripts/screenshots.sh           # every shot in docs/screenshots/, 1920x1080
scripts/screenshots.sh garden    # only some scenes: home math calendar drawing garden
```

Each scene starts a fresh app on a scratch copy of the example vault with a fixed tab
strip, zoom and Garden hour, so two runs give the same pictures. Files are replaced only
after every scene worked, and a step that did nothing (a shot identical to the previous
one) fails the run. Look at the result before committing. `web.png` is a browser capture
and is not part of it. When the UI changes, the places to touch are the scenes and the
`CLICK_*` constants at the top of the script.

## Task workflow (every session)

1. Pick a task: the user names one, or take the first one in PLAN's "Next" whose
   `depends_on` entries are `done`. `./scripts/status.sh` shows the board. If "Next" is
   empty, write the next batch of task files and list them there first.
2. Create branch `task/<ID>-<slug>`, set `status: doing` and `branch:` in the task file.
   Commit `"<ID>: start"`.
3. Do only that task's scope. If you find unrelated work, create a new task file with
   `status: todo`; do not expand scope.
4. Run the verification commands. For UI work, run the app under Xephyr (above) and
   record what you saw.
5. Tick acceptance boxes, add dated Log entries and a Result section. Set
   `status: done` or `status: blocked`. Update "Where we are" and "Next" in
   `docs/PLAN.md`; when a phase closes, give it one row in its History table.
6. `git rebase main`, run the full check, then `git switch main && git merge --ff-only
   task/...`, `git push origin main`, and delete the branch.
7. Report: task ID, what changed, verification evidence, next task.

If a change would alter the stack, stop and write a `proposed` ADR in
`docs/decisions/`; ask the user. Do not silently deviate.

Parallel sessions: use `git worktree` (or OpenCode worktrees), one task per worktree.
Never run two agents in the same working tree.

## Git rules

- `main` is always green. Never commit directly to `main` except the initial bootstrap
  or an explicit docs-only change requested by the user.
- One short-lived branch per task. Commit often; messages start with the task ID, e.g.
  `M1-003: index headings and links`.
- No force-push, no history rewrite, no secrets, no generated vault databases, no
  binaries over ~1 MB.
- `Cargo.lock` is committed. Pins change only in dedicated upgrade tasks.
- `origin` is GitHub and `main` tracks it. Push after the ff-only merge; a red branch is
  never merged.

## Code conventions

- Rust 2024, rustfmt defaults, clippy `-D warnings`.
- `thiserror` in libraries, `anyhow` at binary/app edges.
- No `unwrap`/`expect` in library code outside tests; return errors with context.
- Tests live next to code or in `tests/`. Parsers, frontmatter round-trips, recurrence
  and sync merges get proptest coverage. UI view-models get `#[gpui_kit::test]` where
  possible.
- New crates use the `app-*` names and join the workspace; add one only when a task
  needs it.
- Comment the why, not the what. Mark deliberate limits with
  `shortcut: <limit>, upgrade when <condition>`.

## UI design system

Visual tokens, type, layout, motion and surface rules live in
[docs/DESIGN.md](docs/DESIGN.md); the implementation lives in `app-ui/src`. These
rules are binding for every `app-ui` module, component and surface:

- **Tokens and sizes.** Colours come only from `theme.rs` roles (`cx.theme()`,
  `theme::accent(theme)`); dimensions only from `scale.rs` or the kit's 4px helpers.
  Never add literal colours, off-rhythm sizes, radii, shadows, gradients or blur.
  Controls and panels are square; only state dots are circles. The one exception is
  the raised button: `.primary()` and `.danger()` buttons go through
  `format::raised` (3px corners, a 1px edge lit from above, DESIGN's
  Buttons row); never hand-roll a rounded or bevelled control. Recurring measures go
  in `scale.rs`, not in a widget.
- **Reuse the shared kit.** Use `format::{divider, sentence, inline_notice,
  centered_message, centered_hint_message, empty_state, empty_state_hint, sidebar_error,
  view_error, text_button}`, `item_row`, `rows`, `dialogs::dialog_footer`, `motion::*`
  and `Shell::panel_surface` instead of redrawing them. Copy a neighbouring surface's
  anatomy before inventing one: 32px bars (top bar, tab strip, view headers, toolbars),
  24px rows/menus/status bar, 12px metadata and section labels, 14px labels/body, 1px
  hairlines, kit `Button` variants (`.small().ghost()` in bars, `.primary()` for the
  one result, `.danger()` for destructive actions).
- **Snapped, flat surfaces.** Panels and docked popovers stay flush to their pane edge
  with hairlines only on open sides (no floating cards, no gaps). Overlays are square
  popover fill with a 1px border; only dialogs, the command palette, the date picker
  and the pane-scoped event/math forms sit on a dimmed backdrop — top-bar menus and
  `[[` completion are unscrimmed popover panels.
- **States.** Every data surface has loading, empty and error states per DESIGN's state
  table: `Loading <noun>…`; empty state label in the primary colour + muted hint + one
  next action; error message danger + `Retry`, centred in a view tab and top-left in
  the sidebar and side panel. Info and confirmations are muted with `Role::Status`.
- **Dialogs.** Window-scoped decisions use `gpui-kit`'s `Dialog` through
  `app-ui/src/shell/dialogs.rs`: 32 rem wide, 4.5 rem from the window top, popover
  fill, square, `DialogEntrance::None`. One title names the object and decision; the
  body adds only the consequence. The footer puts the destructive result (danger) alone
  at the leading edge, then `Cancel` (ghost) and the primary result (primary) at the
  trailing edge; `dialog_footer` owns that order and omits an absent primary. Enter
  commits the primary; Escape and the backdrop cancel; focus returns where it came
  from. Keep the kit's `DialogTitle` (16px semibold); overriding it drops the
  accessible name.
- **Unsaved changes.** Close, quit and dirty replace share the one Save / Discard /
  Cancel dialog; a flow owns a state flag and never stacks a second dialog.
- **Copy.** Sentence case. Name the result on buttons (`Save`, `Discard`, `Delete`),
  never `Yes` or `OK` for a decision. Titles name the object; bodies say only what
  changes.
- **Required fields.** A labelled field that must have a value puts a danger-coloured
  `*` right after its label and `(required)` in its accessible name; placeholders
  describe the value or what empty means, never `Required`.
- **Disabled primaries.** `Save`, `Create` and `Insert` buttons and one-line prompt
  rows stay disabled until their required values are filled; typing updates them at
  once, and a disabled primary never commits (`Move` allows an empty folder path for
  the vault root). Enter on an empty dialog form keeps it open with the validation
  error; an empty one-line prompt row simply stays disabled.
- **Errors.** One sentence, sentence case ending in a period, in the danger colour with
  `Role::Alert` on every error surface (form line, banner, view state, toast). In a
  scrolling form the error is a fixed line above the footer, never inside the scrolled
  fields, so zoom cannot hide it. Pass raw domain/I/O errors through `format::sentence`.
- **One-line entry stays in the palette** (new note/folder, rename, ICS path):
  top-aligned command surface, Enter commits, Escape cancels, errors in its footer. Do
  not turn these into dialogs.
- **Pane-scoped forms** (the calendar event form) follow the same width, title style,
  footer order and button variants, but keep their pane backdrop and do not dismiss on
  backdrop click, because that would drop a draft.
- **Control-group dividers.** Never use partial vertical dividers (short centred
  stubs). Separate groups into full-height sections cut by the app's full-height 1px
  hairline (the status-bar cells, the tab strip's mode button, the drawing toolbar and
  zoom bar); use the shared `divider()` helper, which stretches to its flex row.
- **Motion.** One figure lives in `app-ui/src/shell/motion.rs`: 150 ms ease-out,
  entrances settling 0.5 rem. Use `motion::{enter, overlay_enter, width_enter,
  edge_enter, row_enter, smooth_wheel}`; never add ad-hoc durations, curves,
  `with_animation` calls, loops or hover transitions. Entrances and the notice animate;
  only a user toggle reverses the sidebar, right panel and drawing inspector. Tabs,
  dialogs, dismissals, anchored `[[` completion, the find bar, docked export/help
  popovers and hover feedback are instant. Reduced motion settles immediately. A new
  animated surface updates DESIGN's Motion section.
- **Native dialogs** (the vault folder picker) are platform-owned; never restyle them.
- **Before a new UI module ships:** it reuses the helpers above, has loading/empty/error
  states with roles and labels, uses only theme/scale tokens, animates only through
  `motion.rs`, and `docs/DESIGN.md` describes any new surface anatomy.

## Definition of done

- Acceptance criteria met and evidenced in the task log.
- `./scripts/check.sh` green.
- No out-of-scope changes, no TODO placeholders, no new warnings.
- Task file says `done` with a Result section and follow-ups linked.
- New decisions recorded, or the task marked `blocked` with what is needed.

## Session prompt

"Read AGENTS.md and docs/PLAN.md. Do task <ID> (or the next todo in phase Mx).
Follow the task workflow and stop at done or blocked."
