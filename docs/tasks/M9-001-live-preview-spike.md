---
id: M9-001
title: Live Preview stack and editor spike
phase: M9
status: done
depends_on: []
parallel: true
branch: task/M9-001-live-preview-spike
---

## Goal

Decide whether true Obsidian-style Live Preview is viable with `zorite-editor 0.11.13`
on the stack: rendered Markdown while typing, with the construct under the caret
revealing its source. The spike must prove the build, the 100 KB typing cost, scroll,
undo, IME, save safety and accessibility. No production dependency or behavior change
lands until M9-002; downstream tasks stay blocked unless this spike says go.

## Context

- D-0012 rejected `zorite-editor 0.11.7` against `gpui-kit 0.11.0`: the published crates
  failed to compile, and a patched local build took ~0.77 s per keystroke at 107 KB. The
  latest zorite now has a shaping window and windowed paint; that is the key thing to
  re-measure.
- Current pins: Rust `1.99.1`, `gpui-kit =0.11.0`, `gpui-pre 0.3.14`.
- `zorite-editor 0.11.13` (2026-12-08) requires `gpui-pre ^0.3.16`.
- `gpui-kit 0.13.0` pins `gpui-pre =0.3.16` and requires Rust 1.100.
- Zorite is MIT; its normal dependencies are `gpui-bidi 0.1.3` (MIT) and
  `zorite-markdown 0.10.3` (MIT), plus `unicode-segmentation`. It auto-grows; the host
  owns the scroll container and caret reveal. The README describes reveal-on-caret,
  headings, emphasis, links/wikilinks, tasks, tables and code. Images/math/Mermaid/
  transclusion providers are optional and out of scope.
- The user approved planning this migration, but the exact pins and Rust 1.100 are a
  stack change: write a **proposed** ADR and do not merge the spike branch. M9-002 lands
  the upgrade only after a go.
- Tabs (M8) are independent and may be in flight in another worktree. Use a separate
  worktree/branch for this spike.

## Scope

In:

- Worktree branch `task/M9-001-live-preview-spike`.
- Write or update `docs/decisions/0035-live-preview-editor.md` with status `proposed`:
  the exact pins, the go/no-go gates, the fallback (D-0012 remains) and the integration
  scope. If 0035 is already taken, use the next free decision number.
- Upgrade the worktree only: `rust-toolchain.toml` to Rust 1.100.x, the Nix dev shell /
  flake input as needed, `Cargo.toml` `rust-version`, `gpui-kit = "=0.13.0"` and the
  lockfile. Compile the **whole app**, not only a scratch crate. Adapt the known 0.13
  breaking changes as they appear: asynchronous `open_window`, dialog ids, `TextMark` /
  `BlockNode` fields, tree-sitter 0.27 and `InputMode` extras. The app must pass
  `cargo test --workspace` and `./scripts/check.sh` on this branch for a go.
- Add `zorite-editor = "=0.11.13"` on the spike branch and integrate enough to open a
  real note in a real window (a branch-local example or editor swap; do not merge it).
  Call `zorite_editor::bind_keys(cx)` once, install a `SyntaxStyle` derived from the app
  theme, and focus the editor.
- Measure on this host, from a real UI session, not a synthetic microbenchmark:
  - typing at the start, middle and end of 10 KB, 100 KB and 400 KB notes; record p50,
    p95 and worst observed keystroke-to-paint latency and the method used;
  - marker reveal under the caret and re-render when the caret leaves;
  - caret scroll-into-view, page scrolling and the last line of a large note;
  - undo/redo, selection, paste, IME availability (note if no IME exists on this host),
    and a save plus external-change conflict;
  - two tabs with different notes and a mode switch, to confirm the editor entity can
    live for the tab lifetime;
  - accessibility: whether the editor exposes a usable tree/role and text value to
    accesskit; if it does not, record the regression and treat it as a gate failure for
    the default mode.
- Dependency and licence evidence: `cargo tree -d`, `cargo deny`, `cargo audit` as the
  check runs them; confirm no fork, one `gpui-pre` version, no `openssl-sys`/`aws-lc-sys`
  and only permissive licences.
- Go/no-go in the ADR and task result. Go only if the app builds, the save/undo/tab
  contract is intact, accessibility is not a regression, and 100 KB typing meets the
  agreed target (**p95 under 50 ms**, 400 KB still usable). If no-go, record the exact
  failure, keep D-0012, leave the pins unchanged, and keep M9-002..004 blocked.
- If go, describe the M9-002 landing diff and unblock M9-002 (status `todo`); leave
  M9-003/004 blocked until M9-002 is done.

Out:

- Merging the Rust/gpui-kit pins or zorite into `main`; that is M9-002.
- The production editor swap, link routing, scroll polish and tests; that is M9-003/004.
- Image, math, Mermaid, transclusion, property-panel and spell-check providers.
- Tab work (M8); do not mix the branches.

## Acceptance criteria

- [x] The app compiles against `gpui-kit 0.13.0` / `gpui-pre 0.3.16` or the exact
      compile failure is recorded; no fork or local patch is used.
- [x] Zorite 0.11.13 builds and renders a real note with Live Preview, or the exact
      failure is recorded.
- [x] 10/100/400 KB typing, caret reveal, scroll, undo, save/conflict and two-tab
      evidence are recorded with the measurement method.
- [x] Dependency, licence, duplicate-crate and accessibility evidence is recorded.
- [x] The proposed ADR states go/no-go; on no-go D-0012 stays and M9-002..004 remain
      blocked; on go M9-002 is marked todo.
- [x] The spike does not merge stack or editor changes; `main` stays green.

## Verification

```
nix develop -c cargo test --workspace
nix develop -c ./scripts/check.sh
nix develop -c cargo tree -d
nix develop -c cargo deny check
SIC_CONFIG_DIR=/tmp/opencode/sic-m9-001-config \
  nix develop -c cargo run -p app-ui -- /tmp/opencode/sic-m9-001-vault
```

Record the Rust/gpui-kit/zorite versions, exact build result, latency table, UI notes,
accessibility result, ADR path and the branch diff summary.

## Log

- 2026-12-08 agent: cut as the parallel post-v1 spike. User approved planning the Rust
  1.100 + gpui-kit 0.13.0 + zorite 0.11.13 path; this task is the gate before any pin
  change. The target is true Live Preview, not the existing reading view.

## Result

**Go on 2026-12-10.** Branch `task/M9-001-live-preview-spike`; the stack and zorite
changes stay on that branch and are not merged.

Build: Rust 1.100.0 (Nix `rustPackages_1_100`), `gpui-kit 0.13.0`, `gpui-pre 0.3.16`,
`zorite-editor 0.11.13`, `gpui-bidi 0.1.3`, `zorite-markdown 0.10.3`. No fork or patch.
`cargo test --workspace` and `./scripts/check.sh` pass on the branch. The only app-side
0.13 changes were the asynchronous `gpui_kit::open_window` in `app-ui/src/lib.rs` and the
test-window fixture in `app-ui/src/shell/tests.rs`.

Typing latency (keystroke to paint) at 35–45 samples per position: 10 KB p95 17.5–18.2 ms
(worst 18.6); 100 KB p95 19.4–19.6 ms (worst 20.4); 400 KB p95 25.9–26.7 ms (worst
27.4). The 100 KB p95 target is under 50 ms. Method: release build under X11; `xdotool
type --delay 60`; timestamp at `EditorEvent::Changed`, read by a zero-size `canvas`
painted after the editor in the same frame.

Live Preview renders headings, emphasis, inline code, links/wikilinks, tasks, alerts,
code and tables; the heading marker reveals under the caret and hides again when it
leaves. `End` in the 400 KB note scrolls to the last paragraphs. Undo removed the last
coalesced run and redo restored it; Ctrl-A/C/V and the save/external-change conflict
worked (a conflict copy was written, the external file was preserved). Two editors kept
text, caret and undo across tab and live/source switches.

Accessibility: no AT-SPI bus on this host (`GTK_A11Y=none`), so the live tree is
unavailable. Zorite's element has no AccessKit role/value and the current app editor also
leaves `InputAccessibility` unset: no regression, but no programmatic a11y either. IME:
no fcitx/ibus on the host; `EntityInputHandler` is implemented but untested live.
Dependencies: one `gpui-pre 0.3.16`, no `openssl-sys`/`aws-lc-sys`; BSL-1.0 was added to
`deny.toml` for `xxhash-rust` (notify 9 via gpui-component). `cargo deny check` passes;
`cargo audit` reports 10 allowed unmaintained warnings and no vulnerabilities; `cargo
tree -d` has the usual transitive duplicates and no duplicate GPUI.

D-0035 records the go and the exact M9-002 landing diff; M9-002 is `todo`, M9-003/004
stay blocked. Evidence logs and screenshots: `/tmp/opencode/sic-m9-001-evidence/`
(untracked).
