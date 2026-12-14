# S2 — Live-preview editor spike

- Date: 2026-11-25
- Task: M2-006
- Status: no-go for `zorite-editor` on `gpui-kit 0.11.0`; fallback chosen
- Decision: [D-0012](../../decisions/0012-live-preview.md)

## Question

Can `zorite-editor 0.11.7` give sic Obsidian-style live preview on top of the M2
editor without changing the `gpui-kit =0.11.0` / `gpui-pre 0.3.14` pins, and if not,
what is the smallest path that still gives v0.1 a preview?

## Candidate and pins

| Crate | Version | Licence | Note |
|---|---|---|---|
| `zorite-editor` | 0.11.7 (2026-11-22) | MIT | depends on `gpui-pre ^0.3.12`, `gpui-bidi ^0.1`, `zorite-markdown ^0.10.1` |
| `gpui-bidi` | 0.1.2 (0.1.0/0.1.1 too) | MIT | `gpui-pre ^0.3` |
| `zorite-markdown` | 0.10.2 | MIT | default features off; pulled in by zorite-editor |
| `gpui-kit` | 0.11.0 | MIT/Apache-2.0 | pins `gpui-pre =0.3.14` |
| `gpui-pre` | 0.3.14 (2026-11-23) | Apache-2.0 | current workspace snapshot |

`zorite-editor`'s own `Cargo.lock` locks `gpui-pre 0.3.12` + `gpui-bidi 0.1.1`.
`gpui-pre 0.3.14` is the newest published snapshot, and `gpui-kit 0.11.0` requires
exactly that version.

## Compatibility: the candidate does not build as published

With `gpui-kit =0.11.0`, `gpui-pre =0.3.14`, `zorite-editor =0.11.7`:

```
error[E0119]: conflicting implementations of trait `IntoElement` for type `RtlText`
   --> gpui-bidi-0.1.2/src/paragraph.rs:632:1
    = note: conflicting implementation in crate `gpui`:
            - impl<T> IntoElement for T
              where T: gpui::Element;
```

All three published `gpui-bidi` versions (`0.1.0`, `0.1.1`, `0.1.2`) fail the same
way. Pinning `gpui-bidi` lower does not help. Vendoring `gpui-bidi` and deleting its
redundant `impl IntoElement for RtlText` gets past that error, then:

```
error[E0119]: conflicting implementations of trait `gpui::IntoElement` for type `element::EditorElement`
  --> zorite-editor-0.11.7/src/element.rs:99:1
```

`gpui-pre 0.3.14` added a blanket `impl<T: Element> IntoElement for T`; `zorite-editor`
and `gpui-bidi` still carry explicit `IntoElement` impls from the 0.3.12 era. Both are
redundant and deleting them is a two-block patch, so the rest of the editor could be
evaluated. **The published candidate needs an upstream fix or a maintained fork to work
with our pins.** Downgrading to `gpui-pre 0.3.12` would require downgrading `gpui-kit`,
which the task forbids.

## Behaviour with a local throwaway patch

Harness: `/tmp` crate depending on `gpui-kit =0.11.0`, `gpui-pre =0.3.14`,
`zorite-editor =0.11.7`, plus path-patched copies of `gpui-bidi` and `zorite-editor`
with the duplicate impls removed. The editor was wired exactly as the crate documents:

```rust
let editor = cx.new(|cx| EditorState::new(window, cx).with_text(text));
editor.update(cx, |ed, cx| ed.set_markdown_style(style(), cx));
cx.subscribe(&editor, |host, editor, event: &EditorEvent, cx| {
    if matches!(event, EditorEvent::Changed) {
        host.dirty = true;                       // save via app_core::Vault::write_note
        host.text = editor.read(cx).text().to_owned();
        cx.notify();
    }
});
// rendered inside: div().id("scroll").overflow_y_scroll().child(editor.clone())
```

Observed on this Linux/X11 host with real key input:

- **Live preview works and looks right.** H1/H2 scale, bold/italic/strikethrough,
  inline code chips, links, `[[wiki-links]]`, `#tags`, clickable task checkboxes,
  a bordered table grid, blockquote bars and a styled rust code fence all render.
- **Marker hiding/reveal works.** `# ` is shown while the caret is on the heading line
  and hidden after the caret moves into a paragraph.
- **Save/dirty fit is good.** `EditorEvent::Changed` fires for typing and undo (not
  just programmatic loads), `EditorState::text()` is the exact buffer, `ctrl-s` wrote
  `14182` bytes through `Vault::write_note` and cleared the dirty flag. No save-contract
  change is needed.
- **Undo works** (`ctrl+z` fired `Changed` and restored the previous byte count).
- **IME was not exercised.** No input method is configured on this host; the editor
  implements `EntityInputHandler`, but this remains unverified (risk 12).
- **Scrolling is host work.** The editor auto-grows and has no inner scrollbar. In an
  `overflow_y_scroll` container, `ctrl+End` moved the caret to the document end but the
  container stayed at the top; a host must implement scroll-into-view (the API exposes
  `caret_screen_bounds` for this). `TextView` has the same shape, so this is not unique
  to zorite, but it is real integration scope.
- **Large files are the blocker.** Typing one character, measured from `Changed`
  timestamps (key events at 100 ms intervals):

  | Note | Bytes | Time per keystroke |
  |---|---|---|
  | `mid.md` | 106,877 | ~0.77 s |
  | `big.md` | 401,302 | ~11 s |

  The editor re-lays out the whole auto-grown document per edit; input queues behind
  it. At the task's ~100 KB threshold it is already laggy, and at a 400 KB note it is
  effectively frozen for typing. This is the stack's risk 9 realised.
- Cosmetic: a narrow table cell wrapped `Engineer` as `Enginee`/`r`; not a blocker.

## Dependency and licence impact (if adopted)

- New packages: `zorite-editor` (MIT), `zorite-markdown` (MIT), `gpui-bidi` (MIT),
  `sha2` (MIT OR Apache-2.0; already used elsewhere at 0.10, this pulls 0.11).
- `cargo tree -d` adds **no new duplicate crate names** versus the workspace graph.
- All licences are on the allow-list; no MPL/GPL, no `unsafe` in zorite-editor outside
  its text primitives (not audited further because the crate is not adopted).
- Build cost is small: with the GPUI graph already cached, the scratch crate plus
  zorite compiled in ~50 s; the crate does not add a second GPUI.

## Alternatives

1. **Custom on `gpui-base::text::editor_host`** (present in our pinned `gpui-base 0.11.0`).
   It parses Markdown to `BlockNode`s, renders them through `TextView`'s pipeline and
   returns per-leaf geometry for a host-owned editor. That is a rendering/geometry seam,
   not an editing engine: the host still owns caret, selection, undo, IME and the
   document model. It is the credible long-term WYSIWYG path, but far larger than M2-007
   and it shares the auto-grow/scroll and large-file questions.
2. **`TextView` preview from the editor buffer** (already shipped in M2-004). Read-only
   rendered Markdown, updated from the live buffer, same bytes that save writes. Zero new
   dependencies, no new compatibility risk, and the raw `Textarea` editor from M2-005 is
   untouched. Preview is not WYSIWYG; the user toggles raw/preview.
3. `gpui-component`'s editor stays raw (already the case); its markdown editor mode is
   not a live-preview surface.

## Recommendation

**No-go for `zorite-editor 0.11.7` now.** It cannot build against the pinned
`gpui-pre 0.3.14` without a fork, and with a patch it is not usable at 100 KB+ notes,
which is the size class the product targets. The smallest v0.1 preview is the
`TextView` fallback: keep the M2-005 raw editor exactly as is and add a toggle that
renders the current buffer with `TextView::markdown`. M2-007 takes that path; re-spike
zorite-editor (or `editor_host`) only if upstream supports the current `gpui-pre` and
fixes large-file editing, or if a future task budgets a virtualized host.

## Reproduction

```
mkdir /tmp/sic-spike && cd /tmp/sic-spike
# Cargo.toml: gpui-kit =0.11.0, gpui-pre =0.3.14, zorite-editor =0.11.7,
#             app-core = { path = "/home/quesadx/github/sic/app-core" }
cargo build                      # fails with E0119 in gpui-bidi (exact error above)
```

Then copy `gpui-bidi 0.1.2` and `zorite-editor 0.11.7` from the registry, delete their
`impl IntoElement for ...` blocks, and add:

```toml
[patch.crates-io]
gpui-bidi = { path = "../gpui-bidi" }
zorite-editor = { path = "../zorite-editor" }
```

Run under X11 (`env -u WAYLAND_DISPLAY`) with fixture notes:
`live.md` (14 KB styling fixture), `mid.md` (107 KB), `big.md` (401 KB). Type into the
focused editor and read the `Changed` timestamps; screenshots of the live preview and
marker hiding were captured for the task log. The harness is intentionally not committed:
it only demonstrates the rejected candidate and would add a fork to the workspace.
