# sic — design

<!-- impeccable:design-schema 1 -->

**World:** a code editor's chrome, Zed's language. Panels are flat solid fills cut by
1px hairlines; nothing is rounded; the text is the only decoration. The single accent
marks state (focus, unsaved, today, links) and never fills a surface at full strength.

**Mode:** Operate. Familiar editor conventions beat invention; density and keyboard
reachability are the craft.

## Tokens

Implemented in `app-ui/src/theme.rs`; values are the dark theme.

| Role | Value | Used for |
|---|---|---|
| content | `#141518` | editor, active tab, content pane |
| chrome | `#0e0f12` | sidebar, tab bar, toolbars, status bar |
| popover | `#17191e` | command palette, modal forms |
| hairline | `#25272d` | every border and divider |
| hover | `#1a1c21` | row and control hover |
| active | `#22252b` | selected row, active toggle |
| text | `#d4d6db` | primary text |
| muted | `#8a8f99` | secondary text, metadata, hints |
| accent | `#5b9dff` | focus ring, caret, today, unsaved dot |
| danger | `#f07178` | errors and conflicts |

Light mode mirrors the roles (`#fcfcfd` content, `#f2f2f4` chrome, `#d9dbe0` hairline,
accent `#2b63d9`). Radius is `0` for every control, `radius_lg` included; shadows are
off; surfaces stay solid.

## Type

- UI: IBM Plex Sans. Editor: IBM Plex Mono, 14px. Mono is for the buffer and code
  values only, never as a costume for labels.
- UI sizes stay on the existing rem scale: 14px rows and controls, 12px metadata and
  status, 12px breadcrumb. No display sizes inside the app.
- Tab and panel titles are sentence case; the wordmark stays lowercase `sic`.

## Structure

- Sidebar 248px: wordmark row 34px; five 44×26px icon options in a 34px toolbar
  (active option filled, hover fill plus a tooltip naming the pane, what it holds and
  its keybinding); a 26px pane header with the active pane name and count; then a flush
  26px-row list. File rows show the directory muted and the file name in text colour.
  A two-line 12px key-hint footer closes the sidebar.
- Editor: 34px tab bar (unsaved square dot, mode label on the right), 26px breadcrumb,
  then the buffer. Editors use the full width; preview reads in a 760px column centred
  in the pane so long lines stay readable.
- Toolbars and status bar share the chrome fill and a hairline; the status bar is one
  line of 12px metadata.
- Overlays (palette, event form) are square, bordered, and sit above a dimmed backdrop.

## Rules

- No rounded corners, no pills, no gradients, no blur. A control is a rectangle.
- One accent. Never tint a whole panel or a row with it; use it on the caret, focus,
  today, unsaved and links.
- Selection is a solid neutral fill, not a blue block and never a side stripe.
- Lists are contiguous rows, 26px high, one line per item, truncated rather than
  wrapped. Rows carry no gaps.
- Icons come from `gpui-component`'s icon set at 14px; no Unicode glyphs as icons.
- Keyboard first: every surface keeps its key path visible as a muted hint line.
