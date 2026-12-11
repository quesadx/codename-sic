# D-0035: Live Preview editor path

- Status: accepted
- Date: 2026-12-08
- Accepted: 2026-12-10 (M9-001 go; M9-002 landed the platform upgrade)
- Tasks: M9-001, M9-002, M9-003, M9-004

## Context

D-0012 rejected `zorite-editor 0.11.7` for the first editor because it did not compile
against the pinned GPUI snapshot and a patched build cost about 0.77 s per keystroke at
107 KB. That decision deliberately kept the raw `TextareaState` editor and a read-only
`TextView` preview.

The product now asks for true Obsidian-style Live Preview: rendered Markdown while
typing, with the construct under the caret revealing its source. That is an editing
surface, not a second reading pane; the current editor cannot be styled into it because
`HighlightStyle` cannot hide markers or change heading line heights.

The blocker has changed. `zorite-editor 0.11.13` (2026-12-08) requires `gpui-pre ^0.3.16`.
`gpui-kit 0.13.0` pins `gpui-pre =0.3.16`, but requires Rust 1.100; sic is pinned to Rust
1.99.1, `gpui-kit 0.11.0` and `gpui-pre 0.3.14`. Zorite is MIT; its normal dependencies
are `gpui-bidi 0.1.3` (MIT) and `zorite-markdown 0.10.3` (MIT). It auto-grows and leaves
the scroll container to the host. Its 0.11.13 source has a shaping window and windowed
paint, so the old large-file result must be re-measured rather than assumed.

Tabs (M8) are independent and do not require this decision. The user approved planning
this migration; no pin changes may land until the spike proves them.

## Decision

Adopt `zorite-editor =0.11.13` as the note editing surface, with
`gpui-kit =0.13.0` / `gpui-pre 0.3.16` and Rust 1.100, **only if M9-001 passes all
gates**:

- the whole app compiles and `./scripts/check.sh` passes with no forked or patched crate;
- 100 KB notes type at p95 under 50 ms, and 400 KB remains usable;
- reveal-on-caret, caret scroll-into-view, undo/redo, selection, paste and save/conflict
  work in a real UI session;
- IME and accesskit exposure are at least as good as the current editor, or Source mode
  is a documented accessible fallback;
- licences and the dependency policy stay clean, with one `gpui-pre` version and no
  `openssl-sys`/`aws-lc-sys`.

If the spike fails, D-0012 stays unchanged, the pins stay at Rust 1.99.1 / `gpui-kit
0.11.0`, and the read-only preview remains the fallback. M9-002..004 remain blocked.

If it passes:

- M9-002 lands the Rust 1.100 + `gpui-kit 0.13.0` upgrade as its own green,
  behaviour-preserving task.
- M9-003 replaces the per-tab note `TextareaState` with zorite `EditorState`. Live is the
  default editing mode; `clear_markdown_style` on the same buffer gives Source mode; the
  existing `TextView` remains the reading view behind `f5`.
- M9-004 routes links, hardens large-file scrolling, checks keybindings, IME, undo and
  accessibility, and records the evidence.
- Save, dirty, external-change conflict, atomic write and quit/close safety keep the
  existing contract. The editor is a surface over the same buffer, not a new storage
  path.

No custom WYSIWYG engine is planned. That would be a much larger, higher-risk project
with its own ADR.

## Spike result — M9-001 (2026-12-10)

**Go.** Measured on this NixOS host (Xwayland) with a release build: Rust 1.100.0,
`gpui-kit 0.13.0`, `gpui-pre 0.3.16`, `zorite-editor 0.11.13`, `gpui-bidi 0.1.3`,
`zorite-markdown 0.10.3`. No fork or patch. The whole workspace builds and the gate
passes. The only app changes 0.13 required were the asynchronous `gpui_kit::open_window`
call in `app-ui/src/lib.rs` and the test-window fixture; `TextMark`/`BlockNode`,
tree-sitter and `InputMode` needed no app change.

Typing latency (keystroke to editor paint), 35–45 samples per position:

| Note | Position | p50 | p95 | Worst |
| --- | --- | ---: | ---: | ---: |
| 10 KB | start | 9.8 ms | 17.5 ms | 18.0 ms |
| 10 KB | middle | 10.5 ms | 18.2 ms | 18.6 ms |
| 10 KB | end | 10.3 ms | 17.9 ms | 18.1 ms |
| 100 KB | start | 12.4 ms | 19.4 ms | 20.2 ms |
| 100 KB | middle | 12.6 ms | 19.5 ms | 20.1 ms |
| 100 KB | end | 12.4 ms | 19.6 ms | 20.4 ms |
| 400 KB | start | 18.5 ms | 25.9 ms | 26.7 ms |
| 400 KB | middle | 18.6 ms | 26.7 ms | 27.4 ms |
| 400 KB | end | 19.3 ms | 26.3 ms | 27.3 ms |

Method: a branch-local example (`app-ui/examples/live_preview.rs`) drives a real window
under X11 with `xdotool type --delay 60`. The host stamps `EditorEvent::Changed`, then a
zero-size `canvas` painted after the editor in the same frame records the elapsed time.
The timer covers input handling through the editor's paint, not a microbenchmark. The
100 KB gate (p95 under 50 ms) passes with margin; 400 KB stays usable.

Reveal-on-caret, caret scroll-into-view, page scrolling, undo/redo (coalesced), selection,
copy/paste and a save/external-change conflict were exercised in the real window. Two
editors in a two-tab window retained text, caret and undo across tab and live/source
switches. `clear_markdown_style` restores raw source. The host must scroll the editor's
auto-growing element itself: `caret_screen_bounds` plus a tracked `ScrollHandle` works,
but the offset is negative-down and the scroll needs an explicit notify afterwards; the
example records the exact sequence for M9-003/004.

Accessibility: this host has no AT-SPI bus (`GTK_A11Y=none`), so the live debug tree is
unavailable. Zorite's custom element publishes no AccessKit role/value, and the app's
current `EditorState` also leaves `InputAccessibility` unset, so there is no regression
and no new exposure. PRODUCT.md keeps keyboard-first as the accessibility requirement;
if a platform a11y API becomes required, M9-004 must add an accessible source editor or
zorite must expose a tree. IME: no fcitx/ibus exists on this host; zorite implements
`EntityInputHandler`, but no live IME round-trip was possible.

Dependencies and licences: one `gpui-pre 0.3.16` in the graph, no `openssl-sys` or
`aws-lc-sys`. `cargo deny` requires the permissive BSL-1.0 for `xxhash-rust` (notify 9
through gpui-component 0.13); `cargo tree -d` shows the usual transitive duplicates but
no duplicate GPUI. `cargo tree -d`, `cargo deny check` and `cargo audit` are recorded in
the task result.

M9-002 landing diff: `rust-toolchain.toml` to 1.100.0, `Cargo.toml`
`rust-version = "1.100"`, `gpui-kit = "=0.13.0"`, regenerate `Cargo.lock`, update
`flake.lock`/`flake.nix` to `rustPackages_1_100` (the current nixpkgs has no Rust 1.100
default), update CI to 1.100.x, land the async `open_window` adaptation and test fixture,
add BSL-1.0 to `deny.toml`, and update AGENTS/stack_revision_2. No zorite in M9-002.

M9-002 landed the upgrade on 2026-12-10: Rust 1.100.0, `gpui-kit 0.13.0`, `gpui-pre
0.3.16`, Nix/CI pins and the async `open_window` adaptation; no zorite yet. Evidence:
`docs/tasks/M9-002-gpui-kit-upgrade.md` Result.

M9-001 evidence: `docs/tasks/M9-001-live-preview-spike.md` Result; latency logs and X11
screenshots under `/tmp/opencode/sic-m9-001-evidence/` (untracked).

## Consequences

The app takes a platform upgrade (Rust 1.100, `gpui-kit 0.13.0`, Nix/CI) before it can
offer true Live Preview. That upgrade touches the whole UI and may surface API or
accessibility regressions even if zorite itself works. Zorite is a single-maintainer
dependency; it stays behind the editor surface so a future swap does not touch storage
or save rules. Its auto-growing layout makes the host responsible for scroll and caret
reveal, and large notes remain the main performance risk.

The M8 tab model is unaffected: it holds whichever editor entity the tab uses. If the
spike is a no-go, tabs still ship and the reading preview remains the editor's second
mode.
