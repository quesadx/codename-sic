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
| content | `#24272e` | editor, active tab, content pane |
| chrome | `#15171b` | status bar, title bar, window frame |
| sidebar | `#1b1e24` | sidebar, top bar, tab strip, pane headers |
| popover | `#2e3139` | command palette, modal forms, menus |
| hairline | `#3d414a` | every border and divider |
| hover | `#2b2e35` | row and control hover |
| active | `#363a43` | selected row, active toggle |
| text | `#e4e6ec` | primary text |
| muted | `#a6acb8` | secondary text, metadata, hints |
| accent | `#5b9dff` | focus ring, caret, today, unsaved dot |
| danger | `#f07178` | errors and conflicts |

The dark theme is a layered gray, not near-black: content, sidebar and chrome each
get their own step so panels read as separate surfaces and hairlines stay visible.
Light mode mirrors the roles (`#fcfcfd` content, `#f2f2f4` chrome, `#d9dbe0` hairline,
accent `#2b63d9`). Radius is `0` for every control, `radius_lg` included; shadows are
off; surfaces stay solid.

## Type

- One font: Lilex (OFL-1.1) for the UI and the editor, bundled so the app does not
  depend on system fonts. Editor 14px.
- UI sizes stay on the existing rem scale: 14px rows and controls, 12px metadata and
  status. No display sizes inside the app.
- Tab and panel titles are sentence case.

## Structure

- Top bar 34px across the whole window: the File/View/Settings menus and the vault name
  muted at the right. There is no `sic` wordmark; the window title carries the app name.
- Sidebar 248px by default, resized by dragging its outer edge (clamped to
  160–480px, double-click the edge to reset): five icon options in a 34px toolbar
  (active option filled, hover fill plus a tooltip naming the pane and what it holds),
  then a flush 26px-row list. The View menu can hide the sidebar or move it to the
  right edge; the choice persists. The status bar counts the active pane; the toolbar
  icon marks which one. File rows show the directory muted and the file name in text
  colour, truncated with an ellipsis.
- Note tabs: one 34px strip above the content, flush left, with the close control on
  each tab, an overflow menu and the Raw/Preview cell at the end. The active tab uses the
  content fill; the strip shares the sidebar fill. An unsaved tab carries the square
  dot; duplicate basenames show the last directory and file name, or the full path when
  those collide. There is no second header row under the tabs.
- Editor: the buffer starts directly under the tab strip and uses the full width;
  preview reads in a 760px column centred in the pane so long lines stay readable.
- Project dashboard: a 14px title with List/Board/Timeline buttons at the right, the
  status and source path, a 12px key hint, then the owners, milestones, repositories and
  tasks sections. An empty board is one line, not three empty columns.
- Toolbars, pane headers and the top bar share the sidebar fill; the status bar uses the
  darker chrome fill. Both are cut by a hairline. The status bar is one 26px line of
  12px metadata carrying the active pane's count and the note's word and character
  counts, each fact a cell cut by a full-height hairline. The View menu can hide it.
- Overlays (menus, palette, event form) are square, bordered, and sit above a dimmed
  backdrop. List rows, tabs and calendar entries carry a right-click menu with the same
  actions as their keyboard and click paths.

## Rules

- No rounded corners, no pills, no gradients, no blur. A control is a rectangle.
- One accent. Never tint a whole panel or a row with it; use it on the caret, focus,
  today, unsaved and links.
- A seam between two components is a 1px hairline that snaps to the shared edge and
  runs its full height. Inline prose and list metadata use `·`; never a `|` glyph.
- Selection is a solid neutral fill, not a blue block and never a side stripe.
- Lists are contiguous rows, 26px high, one line per item, truncated rather than
  wrapped. Rows carry no gaps.
- Icons come from `gpui-component`'s icon set at 14px; no Unicode glyphs as icons.
- Keyboard first, but quiet: shortcuts stay in the keymap and every action is reachable
  from a menu or click path; no surface prints shortcut text or a hint line.
