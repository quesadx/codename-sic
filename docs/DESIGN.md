# ksic — design

<!-- impeccable:design-schema 1 -->

**World:** a code editor's chrome, Zed's language. Panels are flat solid fills cut by
1px hairlines; nothing is rounded; the text is the only decoration. The single accent
marks state (focus, unsaved, today, links) and never fills a surface at full strength.

**Mode:** Operate. Familiar editor conventions beat invention; density and keyboard
reachability are the craft.

## Tokens

Implemented in `app-ui/src/theme.rs`; values are the built-in dark theme (see Themes below for the rest).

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
accent `#2b63d9`). Radius is `0` for every control and surface, `radius_lg` included;
shadows are off; surfaces stay solid. The one exception is the raised button (below). The View menu's checkable **Dark theme** row flips between ksic's own
dark and light at runtime and writes `theme` back to `settings.json`; the app does not
follow the OS appearance.

### Themes

`ksic dark` and `ksic light` (above) are hand-tuned. Beside them ship 373 base16
schemes (`app-ui/assets/themes/`, packed by `scripts/themes.py`, credits in
`CREDITS.md`) and any base16 YAML in a user's themes folder (`<config>/themes/` and
`<vault>/.ksic/themes/`). A scheme supplies eleven colours (base00 page, 01 chrome, 02
selection, 03 quiet text, 05 text, 08/0A/0B/0C/0D/0E red, yellow, green, cyan, blue,
magenta) and `theme::scheme::derive` turns them into every role in the table, so the
anatomy never changes, only the colours:

- Surfaces step from the page by fixed contrast ratios, whatever the scheme: popover
  1.06 (dark) or a wash toward white (light), hover 1.12, active 1.25, hairline 1.3
  from the nearer of page and chrome, field edge 1.9 dark / 1.5 light. Chrome (tab
  strip, title and status bars, sidebar) is base01 when it sits within 1.04-1.9 of the
  page, else a step from the text.
- Text roles (text, muted, accent and links, danger, success, warning, info) are moved
  toward white or black only as far as needed to reach 4.5:1 on every surface they sit
  on (page, chrome, sidebar hover, popover, hover, active, selection). A scheme that
  already reads is untouched. Selection is base02 when it shows (1.2-2.2 against the
  page) and text can reach AA on it, else a tint of the blue.
- The accent is base0D; `ring`, `caret` and `theme::accent` carry it. A filled button is
  the text colour with the page colour on it, as in the built-ins; danger, success,
  warning and info buttons are the kit's tinted fills over the adjusted hues. The
  Garden keeps each scheme's own red, yellow, magenta and green (lightened for heads).
- Light or dark follows the page's luminance (under 0.179 is dark), so the kit's mode
  and the raised edge always match.

A test holds all of this for every bundled scheme. Swatch strips in the welcome step are
the one place literal colours are drawn: they are the data, six flat
12px squares (page, text, red, green, blue, magenta) in a hairline.

**Picker** (`PaletteMode::Themes`, from View > Theme…, the `Choose theme` command and
the welcome guide's Browse all): the command palette with groups Built in, Your themes,
Dark, Light; each row is the name and the kit's check on the saved theme, with no swatch
(the live preview shows the whole theme, and a custom row child is re-laid-out for all 373
rows on every redraw: M56-001, PERFORMANCE.md Run 21). The highlight starts on the saved theme. Moving it previews that theme at once
(the editors' palette follows after 60 ms of stillness); Enter saves it to `theme`;
Escape or any other way out restores the saved one. Typing filters by name, id, `dark`
or `light`. Empty: `No themes match.`; theme files that could not be read are named in
the footer (`Skipped x.yaml: base0D is missing. (+1 more)`).

**Create a theme** (Help, and the palette command): a 32rem dialog with the format, the
eleven keys in a two-column hairline table, and the three steps. `Start from this theme`
(primary) writes the theme in use to `my-theme.yaml` in the config themes folder (never
overwriting) and opens it; `Open themes folder` and `Close` are ghost.

## Type

- One font: IBM Plex Sans (OFL-1.1) for the UI and the editor, bundled so the app does
  not depend on system fonts. Editor 14px.
- UI text has two sizes: 14px controls and body, 12px metadata and status. Every
  button label uses the 14px control size; metadata, section labels and the status bar
  are the only roles that step down. No display sizes and no bold in the UI chrome;
  hierarchy comes from colour and position, never from weight. Markdown content keeps
  its own emphasis. The kit's `DialogTitle` is the one exception: it stays the kit's
  16px semibold (and `Dialog::title` stays plain text) because overriding either drops
  the accessible name (M26-001).
- Section labels (Home sections) use the 12px metadata size, so they
  read as headings while staying quieter than a row title. Item-row markers (an event's
  time) are 12px muted: state, not title text.
- Reading headings follow the Live editor's 1.8 / 1.5 / 1.3 / 1.15 scale, so toggling
  modes never resizes a heading.
- The reading view sets 1.6 line height at a 75-character measure and a 1rem
  paragraph gap; the editor keeps the pinned renderer's tighter 1.45 leading.
  Calendar page titles take the 14px control size in the primary
  text colour, so they lead without stepping up a size.
- Tab and panel titles are sentence case.

## Size scale

Every dimension comes from `app-ui/src/scale.rs`; no surface invents a size. Lengths are
rem at the 16px base, on a 4px rhythm (4, 8, 12, 16, 20, 24, 32, 40, 48, 64, 72, 128),
so zoom scales the whole app.

- `ROW` 24px: list rows, menu rows, the status bar and small text toggles.
- `BAR` 32px: top bar, rail width and cells, tab strip, calendar header.
- `ICON` 14px beside control text, `ICON_SM` 12px beside metadata.
- `MARK` 4px: accent squares, the unsaved dot and the notice time bar.
- Hairlines are one physical pixel, never a rem.
- Panel measures stay on the same rhythm: sidebar 248px (160-480), menus 240px, dialogs
  512px, palette 600px, toast 320px, readable column 512px (75 characters at 14px).

## Structure

- Top bar 32px across the whole window: a 32px trigger carries the three-line
  Lucide `Menu` icon flush at the left, centred on the rail's icon column. Opening it
  slides File, View, Settings and Help out from behind the trigger as one quiet row: no
  dividers, the same 12px leading inset and an even gap between labels, each the full
  bar height. The trigger turns into an X while the strip is out, and the open menu
  takes the active fill. The strip is transient: running a row, or a click anywhere
  outside the top bar, folds it back behind the trigger. File carries the create
  actions (note, folder, from template, daily note), the note
  actions, then Go to note, Search notes, Find in note and Command palette, so every
  keyboard entry point also has a pointer path. Help carries Show welcome guide and Create a theme. The strip is an overlay, so the vault name at the right (12px
  from the edge) and, when a vault is open, the `Search` + **Go to note** control that
  opens the quick switcher stay put: the side regions take equal width to keep the
  control on the window's midline. The bar's bottom hairline paints over the labels, so
  the seam runs unbroken from edge to edge. On Linux with client-side decorations the top
  bar is also the window bar: empty bar drags and double-click zooms, and a trailing group
  cut by a full-height hairline holds 32px square minimize, maximize/restore and close
  cells (14px Lucide icons, muted to foreground on neutral hover/active fills), showing
  only controls the compositor supports. Under server-side decorations the native title
  bar stays and the app shows no window controls unless `run-with-toolbar` forces the bar. There is no `ksic` wordmark in the
  working chrome; the window title carries the app name.
- Welcome guide: the first-run dialog uses the shared 32rem modal shape and a 14.5rem
  live stage inside a hairline border. Four steps (notes, calendar, garden, themes)
  each draw a miniature from the app's own tokens, icons and controls: notes uses the
  real tab strip and one mode cell that cycles Live/Source/Reading;
  calendar draws the month grid with its day strip of event rows; garden
  paints the real isometric beds, plants, labels and trees over a fixed demo vault,
  with the Legend folded at the top right; themes is a real choice: a Dark | Light bar of
  two 32px cells cut by a full-height hairline (ksic dark and light), twelve named
  themes in two columns of 24px rows (name and swatch strip, the saved one filled), and a
  32px footer with the theme count and a `Browse all` cell that closes the guide and opens
  the picker. A click applies and saves at once, and the guide repaints in it. Each stage sits above its 12px muted step label (Notes,
  Calendar, Garden, Themes) and one concise 14px line that names what the stage
  shows; no shortcut text appears in the guide. Nothing in it writes to the vault.
  The footer carries `Skip` and `Step n of 4` at the leading edge, `Back` and `Next`
  (or `Done`) at the trailing edge; Enter advances, Escape or the backdrop dismisses,
  and every dismissal records the state marker so Help > Show welcome guide is how it
  returns.
- A 32px vertical rail runs down the window edge on the sidebar's outer side (it
  follows the sidebar when View moves it to the right): four 32px square view cells at
  the top: Home, then Notes (reveals and focuses the tree), Calendar and Garden (which
  open their tabs), then, pinned to the bottom behind hairlines,
  Hide/Show sidebar, New note, New folder and New drawing (D-0049). A view cell is
  filled while its view is in front and reports a selected state (Notes is in front for a
  note, drawing or other file tab, never for Home, Calendar or Garden, and not merely
  because the sidebar is open); the bottom four are
  actions and never do. Every cell has a tooltip
  in the form `Name - description`. Garden is also reachable from the palette and Home
  (M32-005). The rail shares the sidebar fill and its inner edge is a hairline; the
  sidebar keeps its resize seam hairline against the content. The sidebar navigates, the
  main area shows, and everything in the main area is a tab (D-0045).
- Tabs: a note or drawing is one tab per file and each view (Home, Calendar, Garden)
  is a singleton. Opening what is
  already open selects its tab; the strip keeps the order tabs were opened in, and the
  open tabs, their order and the selected tab persist in `.ksic/workspace.json`. Closing
  a tab returns to the note you were in, else the nearest tab. The strip moves with its
  tabs: a tab that leaves it (split out, closed, torn off) collapses its slot on the
  motion figure while the tabs after it slide over; a tab that rejoins it grows back
  into its place; a new tab fades in; a note replaced in place does not animate. Selecting
  a tab stays instant.
- Splits and tab drag: dragging a tab lifts a tab-shaped popover-fill preview (square,
  1px hairline, same label and unsaved dot) on the shared entrance figure; dimming the
  source is not painted. The content area is the drop target: dragging a main tab over
  the left or right third of the content area (30% each side; the middle cancels)
  outlines that half with the notes tree's `list_active` fill and 1px accent border, at
  once, and dropping opens one split pane there, leaving the tab out of the main strip.
  One split pane exists at a time; it is half the content width, on the chosen side,
  separated by one full-height 1px hairline, and has its own 32px single-tab strip (label,
  unsaved dot, close, drag handle, mode cell) aligned with the main strip. The pane slides
  open from its edge while the main pane gives way. Closing it, or moving its tab back
  into the main strip, keeps the tab on screen until the pane has closed. With a split open,
  dropping a main tab on the split swaps the two tabs, and dropping the split tab on
  the main pane returns it to the main strip. Dragging any tab outside the window tears
  it off into a new window at the drop point (same size, clamped to the display),
  preserving an unsaved note buffer and focusing it; a split tab's pane closes at once. The tab strip context menu also
  offers Split left, Split right, Move to split pane, Move to main pane and Open in new
  window, so the actions do not need a pointer drag. There is no resizable divider.
- Sidebar 248px by default, resized by dragging the edge between pane and content
  (clamped to 160-480px, double-click the edge to reset). It is the Notes tree only: a
  flush 24px-row list, folders before notes at every level, 12px of indent per level, a
  chevron that folds a folder (the folded set persists in the workspace state) and the
  Markdown and SVG suffixes hidden unless View > Show file extensions is on. Every row
  carries a muted 12px Lucide icon before its name: a
  folder (open while expanded), `file-text` for a note, `pen-line` for a drawing, and a
  typed file icon for every other vault file (full name with extension; case-insensitive
  extension, generic `file` fallback), so every label starts at the same inset. Folders
  come before notes, then drawings, then other files. Selecting a folder or note never
  opens another view. `calendar/` and `.ksic/` are
  not tree rows, Garden plants, search hits or tab titles. Right-clicking a note moves
  the tree cursor to that row before its menu opens; a folder clears the note cursor,
  so the highlight always names the row the menu acts on. Right-click a note for Open /
  Open in new tab / Rename / Reveal / Move to trash, a folder for New note / New
  drawing / New folder / Rename / Move / Reveal / Move to trash, another file for Open /
  Reveal in file manager / Move to trash, and the empty list for the three create
  actions; the File menu repeats them for
  keyboard users. Opening a `.pdf` file adds a file tab showing the PDF viewer (see
  below); any other unsupported file opens a tab named for the file whose body says
  `This file type is not supported yet.` in the primary text colour. Dragging a row lifts a popover-fill preview of it (square, 1px
  hairline) on the shared entrance figure, dims the source row to 40%, and gives a
  valid folder target the `list_active` fill with a 1px accent outline; dropping on a
  folder moves the entry inside it, dropping on a non-folder row targets that row's
  folder, and dropping on the empty list area targets the vault root. The same folder
  or a folder inside itself is not a target, and the cursor is the closed hand over a
  valid target and not-allowed elsewhere. Holding a drag within one row of the list's
  top or bottom edge eases the tree toward that edge. A move reuses the rename/move
  link rewrite and tab remap, and its result or refusal arrives as the bottom-right
  notice. Moving to trash renames the entry into `.trash/` in the vault and
  closes its tabs; a dirty buffer refuses it. The rail's Notes cell or the View menu
  hides the sidebar, which can also move to the right edge; the choice persists.
- Right panel: Backlinks, Outline and Events for the active note, toggled from the View menu or
  the palette. It exists only while a note tab is active, and keeps its open or closed
  state while a view tab is selected. The note keeps at least half of the content area:
  when the window is too narrow for both, the panel hides and the toggle asks for a wider
  window, so the buffer never becomes a sliver.
- Home answers "what now?": Today (today's events as item rows that open the Calendar on
  today), recent notes and a quiet Garden link. A vault with no notes adds a New note
  row. With no restored tabs the app opens Home.
- Calendar: a 32px header with previous/title/next, Today, a category filter when the
  loaded events define categories, New event and Month/Week; the grid fills the tab and
  the Day panel is its right column (under the grid when narrow, at most 40% of the pane
  high so the grid stays readable at the minimum window). A month cell lists up
  to three events, then `+n`; today stays accent. The Day panel lists all-day events,
  then timed events, as shared item rows; an event row opens the editor and its link
  button opens the linked note. An empty
  calendar is still a calendar: the grid, the header (with New event) and the Day panel
  always draw, the Day panel reads Nothing on this day, and saving the first event
  creates `calendar/`. The grid holds its place while events load.
- Note tabs: one 32px strip above the content, flush left, with the close control
  revealed when a tab is hovered, an overflow menu, and the Live/Source/Reading mode
  cell at the end. The active tab uses the content fill; the strip shares the sidebar
  fill. An unsaved tab carries a round accent dot; duplicate basenames show the last
  directory and file name, or the full path when those collide. Note tabs hide the
  Markdown suffix, and drawings their SVG suffix, unless View > Show file extensions is
  on; the tree, Home, quick switcher, search paths, link completion and backlinks say
  the same. There is no second
  header row under the tabs. View tabs (Home, Calendar, Garden, drawings, PDFs and other
  unsupported files) sit in the same strip, named for the view or the file (file tabs
  keep their extension), and their close control closes the view.
- Editor: the buffer starts directly under the tab strip. Readable line width (View
  menu, on by default) centers note text in a 512px column with side padding; with it
  off the buffer uses the full pane width. The reading view shares the same measure,
  so long lines stay readable. Live Preview renders Markdown as the buffer changes and
  reveals the caret's construct as source (formatting markers included); Source shows
  the same buffer plain; the mode is per tab and the reading view returns to whichever
  editing mode was active.
- Garden: a dashboard tab showing a small world you pan over, with one isometric soil
  plot per folder, its name and note count (12px, name in foreground, count muted)
  centred under the slab's front corner, and a hairline outline around the slab in
  border steps. Every mark stands for a fact; nothing is
  scenery. Beds are placed first-fit on a golden-angle spiral around the world's
  middle, 0.8 tile apart each side, so they cluster without rows or columns. A slab is
  never perfect: each corner is pushed out a little by its folder's hash. Trees belong
  to a bed: one per three notes and never none, scattered round its rim 0.6 to 1.8
  tiles out and within 15% of one size, each spot drawn from the folder's hash (redrawn
  up to 12 times if it would land on a bed, in front of one, on a label or under
  another canopy), so a busy folder has its own grove that never shuffles and a small
  one has at least one. A pine is a folder with no note edited in 30 days, a round tree
  one in use. Both read in two tones: a round tree has a sunlit patch, a pine three
  chubby tiers (skirts sagging a little, 2.6 tree radii tall) with the left half of each
  tier lit, both in the same batched sunlit path. Both stand on a flat shadow
  and are quieter than plants (40 to 50% success green). A tree never stands on or in
  front of a bed or on a label, and the floor between beds is empty. One plant per note
  on a 2:1 dimetric grid (96px by 48px tile), drawn in code and nudged up to a quarter
  tile off its cell centre by a hash of its path, so no row is ruled and a note keeps
  its place. A note grows a rose, a lily or a sunflower, picked by a hash of its file
  name alone (the folder and the extension do not count, so a move keeps the kind and a
  rename grows another). Resting plants carry no text, so nothing paints over a plant;
  the hovered or selected plant gets one name chip (popover fill, hairline) above its
  tip, as wide as the pane allows around it. The stem scales with note length on a log
  curve (capped at 3rem) and is a tapered shape, 0.11 rem wide at the foot and 0.064 at
  the tip, so it grows with the world's zoom. Leaves are pointed ovals that rise from it,
  alternating sides (a lily's long, slim and steep, a sunflower's broad and low), those on
  the left in a lighter green, and count incoming references (at most 12, fewer on short
  stems). One construction makes every head, lit from the upper left like the trees: a
  silhouette, a lighter copy of it (or, on a star, the petals that face the light) and a
  dark eye, in tones of the kind's own colour. A rose is five rounded lobes round a small
  eye, a lily a slim six-point star with a tiny one, a sunflower ten spiky petals round a
  big dark disc (a seed head's brown). A head is 0.36 to 0.46 rem in radius; three
  references open the bud half as big again; under 5.4 px (zoomed out) it sheds the lit
  copy, and under 3.2 px it is a plain diamond. Heads take the theme's red (rose), light
  magenta (lily) and light yellow (sunflower). The colour fades from success green to
  muted gray over 30 days without an edit, and a head fades from its own flower colour to
  the same gray, so a stale garden is gray whatever grew in it. Stems and leaves batch into
  16 age buckets of two paths per frame, heads into 24 kinds by four ages (dimmed or not)
  of three tones, plus the selected plant's five, so a frame paints at most 109 plant
  paths however many notes there are. A
  bed carries one grass tuft per note,
  placed by the bed's hash so it never shuffles. The garden
  opens undimmed; hover, or the first arrow key, draws accent roots along the plot
  axes to every connected plant, outlines the selection's tile with a 1px accent
  diamond and dims the rest. Arrows walk the grid to the nearest plant on screen
  and pan the selection, its tile and its chip into view. Drag, the wheel or touchpad,
  and Shift+arrows (two tiles a press) pan the world; a pinch, Ctrl or Cmd with the wheel,
  and `+`, `-` and `0` zoom it (50% to 250%, 125% a key press, kept under the pointer or
  at the pane's middle; the garden's own, apart from the window zoom, not saved); a world narrower or shorter than
  the pane stays centred on that axis, and a bigger one can be dragged until its edge
  reaches the pane's middle, so no bed is stuck against the pane edge and none is lost. A
  press that moves under 4px is a click: a click on a plant or its tile, or Enter, opens
  the note, and ctrl-click opens it in a new tab. Escape steps back out of a bed in hand
  and out of Arrange and then does nothing: the tab is closed with its x or Ctrl+W, never
  by a key a hand reaches for while looking around (M37-012). A reload keeps the keyboard
  selection on the same note, and a wheel turn drops the hover so the status bar never
  names a plant that has left the pointer. An arranged bed that grows (new notes) into
  another one (M37-014) keeps its cell; of two beds on one spot the bigger stays, the
  other takes the nearest free cell, and no bed nobody clashes with moves. The
  arrangement file is not rewritten for it, so the bed goes home if the notes go, and a
  reload never slides the world on screen: the pan follows the world's origin. The world is read and laid out in the
  background, once per change of the vault: a return to the tab, a split pane and a
  window the tab is dragged into paint it at once, with its pan, zoom and selection. The status bar carries the name, reference count
  and last edit, and the empty garden offers New note. The Legend docks flush in the
  pane's top-right corner (popover fill, hairlines on its left and bottom, 12px): one
  32px bar with `Arrange` and a `Legend` toggle cut by a full-height hairline, and, open,
  nine 40px rows under it, each a 56px picture beside a name (foreground) and one muted
  line of meaning: plant (a note, taller if longer), flower (rose, lily or sunflower, by
  the note's name), leaf, bloom, gray, roots, bed, tree and pine. A picture is painted by
  the world's own plant, tree and bed pieces, graded by the same hour, so it is the mark
  itself and never a swatch that could drift. The card is 16rem wide, folds to the bar
  alone, scrolls its rows in a short window, and presses on it never reach the world.
  Under the rows one muted 24px line names the wind (`Wind - Windy`). It lists no keys:
  shortcuts stay in tooltips and the keymap. The garden uses only theme colours;
  slab lines are 1px.
- Garden daylight: the world takes the time of day (M37-006, repainted by M37-007). Each
  hour is a light filter of three tones (shade, mid, light). A mark takes the tone that
  matches its own brightness, multiplies it in, and is brought back to its own
  brightness times the hour's glow, so the hour changes hue and never contrast, a
  green mark goes olive or teal and never gray, and any theme works. Chrome (labels,
  chip, the Legend's card and text, status bar) keeps theme colours and is never graded;
  the Legend's pictures are marks and take the hour. Keys over 24
  hours, eased with a smoothstep between them (no kink at a key) and wrapping at
  midnight: night (blue, 0:00 to 4:30 and from 21:30), dawn (plum, coral and peach,
  6:00), morning (cool slate to cream, 8:30), day (no filter, 12:00), afternoon (warm
  brown, amber, gold, 15:30), golden hour (red, orange and yellow at full strength and
  1.3 glow, 18:00), dusk (indigo, magenta, pink, 20:00). Between golden hour and dusk
  the tones pass through crimson and rose. Roles set how much of the hour a mark takes:
  beds, outlines and trunks 90%, foliage and flower heads 55%, the accent and the
  pane's own fill 12%, so the pane barely moves and the world carries the mood. Bright
  colours take up to 65% less, so a light theme lands on pastel (cream, peach, lilac)
  while a dark one keeps its mood. A minute of the clock moves no mark by two of 255
  levels. The pane gets one graded ground fill under the world. Shadows are tiny soft
  pools in two layers (a halo at half the core's alpha) in the hour's shade tone
  darkened to 30% (55% on a bright ground, and fainter), red at golden hour and navy
  at night, never flat black: under every tree and plant, and a strip along each bed's
  two front edges, never under a slab's see-through faces. They lean away from the sun
  (east at dawn, west at golden hour), short at noon and at midnight, taller plants
  throw longer ones; a plant's pool has eight and six corners where a canopy has ten.
  Settings: `garden_time` (`auto`, `dawn`, `day`, `golden`, `dusk`, `night` or `HH:MM`)
  and `garden_daylight` (0 to 100, 0 off); the command `Cycle time of day` steps the
  preset. `auto` repaints once a minute while the Garden is in front; a pinned time
  never ticks. The first-run welcome preview stays in plain daylight.
- Garden wind (M37-010): the world has weather, and it carries no data. The wind is a pure
  function of the local date and the time of day, so the same moment has the same wind in
  every window and on every launch. A day's character is a hash of its date, squared: most
  days are light, about one in four is windy and one in six is nearly still. Through the day
  it follows an afternoon peak (0.4 of its strength at 3:00, all of it at 15:00) and a drift
  of its own every three hours, eased between those knots and joined to the next day's, so
  it never steps at midnight. Over that level three gust waves (2.9, 4.7 and 7.3 seconds)
  cross the world along the day's heading at 8 rem a second, so a bed sways in waves, and
  each flower flutters round its lean (every 1.6 seconds) a little out of step with its
  neighbours. A stem bends with the square of the way up: its tip moves by at most 0.3 of
  the plant's height and sinks as the stem arcs, and its leaves and head ride it. Trees lean
  a fifth of their radius with the gusts and do not flutter, a pine's higher tiers more;
  grass tufts lean with their bed. Hover and click keep a plant's rest position. A still
  day, View > Garden wind switched off (saved in the layout file; the command `Toggle garden
  wind`) and reduced motion all draw the world exactly as before. The welcome preview and
  the Legend's pictures stand in dead air; the Legend's last line names the wind now
  (`Still`, `Light`, `Breezy`, `Windy`, or `Off`).
- Every view header (the Calendar's) is the same 32px bar on
  the content fill, 12px side inset, so it joins its view tab; none carries a Close cell,
  because the tab's close control closes the view. Other toolbars, pane headers and the
  top bar share the sidebar fill; the
  status bar uses the darker chrome fill. Both are cut by a hairline. The status bar is one 24px line of
  12px metadata carrying the active tab's count and the note's word count on the left,
  and the note's character count, the caret's line/column and zoom on the right, each
  fact a cell cut by a full-height hairline. The View menu can hide it.
- Overlays are square popover fill with a 1px border. Dialogs, the command palette, the
  date picker and the pane-scoped event/math forms sit on a dimmed backdrop; top-bar
  menus and `[[` completion are unscrimmed popover panels. The command palette lists
  navigation, create and file commands (all views as `Go to <view>`, New note, New
  drawing, New folder, New calendar event, ICS import/export, daily note, templates,
  Open in new tab, source mode, reload, the View toggles, Garden time, full screen,
  Change vault folder and quit); while a note tab is in front it adds Find in note,
  Toggle reading view, Rename note, Move note to folder/trash and Close tab, and in
  editing view Insert math block and Insert event reference; with a drawing in front it
  adds Toggle drawing properties and Export drawing as PNG. The event form has Date, Time
  and an optional End (a same-day end, HH:MM; clearing it keeps a stored end),
  categories and a grouped Link select (open notes, then all notes; a stored link the
  vault lacks stays as Current link); both show their values as one line. A recurring event's
  editor shows a muted "Series - edits apply to every occurrence" line; a short
  window scrolls the form's fields while the error line, Save and Cancel stay in view.
  List rows, tabs
  and calendar entries carry a right-click menu with the same actions as their keyboard
  and click paths.
- Math (D-0060) renders in Live mode in the note's text colour, display blocks at 1.21×
  the note size. The math form is the event form's twin over the note: title `Math
  block`, `Edit math block` or `Edit inline formula` (a `Role::Dialog`). First the
  visual editor under a muted 12px `Formula *` label (danger `*`, `(required)` in its
  accessible name), focused:
  the typeset formula on the content fill, bordered in the accent while it has focus, a
  thin accent caret and a muted `□` for each empty box; a wide formula shrinks to fit,
  and while the LaTeX does not typeset the last good picture dims to 35%. Typing fills
  boxes the way Word's equation editor does: `/` makes a fraction of the term before it
  (dropping its parentheses), `^` and `_` scripts, `\name` then Space a symbol or
  structure, `<=` `>=` `!=` `->` `=>` `+-` their symbols; arrows walk into and out of
  boxes, Up/Down move between stacked ones, Tab / Shift+Tab go to the next or previous
  box, Home/End to the ends of a box, Backspace removes an empty structure and steps
  into a full one, a click puts the caret in the box under it. Inside a matrix, cases or
  aligned block a row of ghost buttons adds and removes rows and columns, and Enter adds
  a row. Under it, the LaTeX source in mono (2 to 8 lines) with its own `LaTeX *` label;
  either edits the other.
  Six text tabs (Structures, Greek, Operators, Relations, Arrows, Accents) and the
  gallery's wrapping grid of 2.5rem ghost buttons follow, inserting into whichever of
  the two was used last; the preview, source, grid bar, tabs and gallery scroll together
  when the window is short. Below that scroll area one fixed 12px status line
  (the parser's sentence in the danger colour with `Role::Alert`, else a muted
  `Role::Status` hint that says `inserts` or `saves` like the primary) sits above the footer.
  Structures and accents show their own typeset face with empty boxes; symbols show the
  glyph; every button's tooltip is its name and LaTeX. Footer: `Delete` (danger) only when editing,
  `Cancel`, `Insert` / `Save` (disabled while empty). Ctrl/Cmd+Enter commits, Escape
  cancels, the backdrop does not dismiss. A click on a formula opens the form; an arrow
  or word-jump steps past it. Right-clicking a block offers `Edit math…` and `Copy
  LaTeX`; the note's right-click menu has `Insert math block` and `Insert event reference` under `Turn into`.
  The latter opens a palette list of events (upcoming first, then past) and writes
  `[Exam - Wed 16 Dec 14:00](event:UID)` at the caret; clicking it opens the event in
  the Calendar.
- Drawing tab: with nothing selected the inspector is titled Canvas and sets the Background (Theme, White, Paper, Dark; stored in the file, ink follows it) and the Grid. The toolbar is a flush 32px bar on the content fill under the tab
  strip, with tools and history divided by a full-height hairline. The properties
  inspector is snapped to the drawing's left edge at the vertical middle: 14rem wide,
  content height capped to the canvas with scrolling, sidebar fill, hairlines on its
  top, right and bottom (never the canvas edge) and no floating card. The export
  popover and shortcut help dock flush to the right edge the same way. Its header names the tool or selection and carries the hide
  toggle; its sections are divided by hairlines. Hidden, the show toggle is the same
  32px icon cell snapped to the same middle-left edge. A flush 32px bar at the bottom
  carries zoom, Fit and Export as sections divided by full-height hairlines. The
  export popover and shortcut help remain overlays.
- PDF viewer: a `.pdf` file tab keeps the file tab name and shows a flush 32px toolbar
  on the content fill under the tab strip, cut by a bottom hairline. At the leading edge
  are a ghost minus icon cell (Zoom out), a centred 12px muted percentage (2.5rem wide),
  a ghost plus icon cell (Zoom in), a full-height hairline, and the `Fit width` text
  toggle (active at the default 100%); `Page x of n` sits at the trailing edge in 12px
  muted metadata. Below it, pages stack vertically, centred, fit to the pane width with
  a 24px side pad and 16px gaps; each page is a sheet with a 1px hairline border and
  popover fill until its raster arrives. Only pages intersecting the viewport are
  built and rasterised, in a background batch; the page area scrolls on GPUI's scroll
  container and the shared wheel glide (View > Smooth scrolling), Ctrl/Cmd+wheel zooms
  around the pointer, and `-`, `=` and `0` zoom out, in and back to fit width; Page
  Up/Down, Home/End, Up/Down and Left/Right scroll. A page image at a neighbouring zoom level stays
  on screen, scaled, until the requested level renders. Loading is `Loading PDF…`; an
  empty document reads `No pages` with `This PDF has no pages to show.`; a bad file
  shows the danger sentence and `Retry`.
- Empty content states carry their next step: no note offers New note and Go to note, an
  empty calendar offers New event. The state line takes the primary text colour and its
  hint the muted one, so the state reads before the instruction. A first run with no
  vault and no vault-open error opens a separate 720×600 setup window instead of the
  shell. With client-side decorations a 32px bar in the sidebar fill with a bottom hairline
  sits above the panel and form, carrying drag and the same trailing controls; under
  server-side decorations it is absent. A 248px brand panel in the popover fill holds the original ksic logo at
  128px at its top, the lowercase `ksic` wordmark and *A local-first workspace*, and
  one muted line at its foot: no account, no telemetry. The content pane starts on
  the brand panel's top line with one 14px title, one 14px sentence on what a vault
  is, then one form: Vault name, the location field at the home directory with
  Change… inside it, and one action row at the trailing edge — **Open folder…**
  (ghost, the platform picker for an existing folder) beside the primary **Create
  vault**. An inline refusal sits under the action row. The config folder is one
  quiet link at the column's foot, on the panel's foot line.
  Choosing or creating a folder saves it to settings, opens the 1200×800 workspace
  window and closes setup, so the shell is built only once there is something to show.
  A vault-open error from settings keeps the shell and its sidebar message.
- The workspace window has a 640×480 minimum. The setup window opens at 720×600 as a
  dialog, resizes down to 560×480, and keeps its form in a centred 480px column: a
  window manager that gives it more room adds background rather than wider fields.
  Calendar headers wrap to a second row instead of clipping when the
  content pane is narrow.

## Storage

Everything ksic remembers about a vault is JSON in `<vault>/.ksic/` (D-0048):
`settings.json`, `keymap.json` and `garden.json` are durable and commit with the vault;
only `workspace.json` (tabs, filters, layout) is disposable, so delete that one file to
reset the layout. ksic writes `.ksic/.gitignore` listing `workspace.json`. A vault
without its own `settings.json` or `keymap.json` reads the config-directory file.

## Motion

One figure, 150 ms on the kit dropdown's ease-out curve, lives in
`app-ui/src/shell/motion.rs`: `enter()` is the only timing and easing, and entrances
settle 0.5 rem from above. Every transition calls one of its helpers; there are no
other durations, curves, loops or hover motion, and GPUI renders the settled frame
when the platform asks for reduced motion.

- **Entrances.** The top bar's menu strip slides out from behind its trigger while the
  trigger's icon fades into a close mark. The top-bar menus, command palette, date
  picker, event form and math form fade in while settling 0.5 rem from above, and a
  backdrop fades with its panel (top-bar menus have no backdrop). Opening a folder in
  the Notes tree drops its rows in from the same 0.5 rem; folding is instant. A tree
  drag preview fades in while settling 0.5 rem from above on the same figure; dimming
  the source row and outlining a drop target are instant. A tab drag preview enters the
  same way as a tree drag preview, and the split drop zone highlights instantly like a
  folder target. Nothing animates during a drag; the drop itself moves the strip and the
  split pane (below). A notice
  settles 0.5 rem down into the bottom corner; its time bar drains linearly over the
  four seconds it is readable (a refusal stays until the next action and has no bar).
- **Reversible toggles.** Only a user toggle animates a panel out again. The drawing
  inspector slides in from and back out past the canvas's left edge. The sidebar and
  the right panel are the two panes that resize: they give their width to the content
  and take it back on the same curve, with the rail staying put and the right panel
  keeping its seam against the content. The split pane opens and closes on the same
  curve, sharing the content width with the main pane, and keeps its content on screen
  until it has closed; a tab moving back into the strip grows into its slot. Yielding to
  a narrow window, hiding on a view tab and the first frame of a vault are instant.
- **Instant.** Selecting a tab, dialogs (`DialogEntrance::None`), the anchored `[[` completion
  list, the find bar, docked export/help popovers and every overlay dismissal appear
  and disappear at once, so the editor answers the next keystroke, not the last click.
- **Ambient.** The Garden's wind is the one figure with no end. While the Garden is
  rendered in a window someone is using and the day's wind moves, each render asks for one
  more repaint 50 ms later (20 frames a second on a timer, not the display's rate: a slow
  sway reads as smooth at that pace and every frame is a whole window). A still day, an
  inactive window, another tab, View > Garden wind off and reduced motion ask for nothing,
  so the loop ends by itself and a quiet app keeps its few wake-ups a second.
- **Glides.** Mouse-wheel line steps are taken back from GPUI and replayed over 150 ms
  ease-out, and steps add up; touchpad pixel scrolling passes through. The Garden's pan
  eases after its target on the same figure (95% of the gap in 150 ms), and a tree drag
  held near the top or bottom edge advances the list at the same follow pace. View >
  Smooth scrolling (persisted in the layout file) turns smooth wheel scrolling off;
  reduced motion settles both figures immediately. The Reading view scrolls inside the
  kit's list and does not glide. The PDF viewer uses the shared wheel glide for pages;
  its Ctrl/Cmd+wheel zoom and page-image arrivals are instant.

## Building UI

The design system is implemented once in `app-ui/src`; a new module, component or pane
extends it instead of restating it:

| Need | Use |
|---|---|
| Colours | `cx.theme()` roles and `crate::theme::accent(theme)`; never literal hex/rgb (the welcome step's swatch strips are the one exception: they are theme data) |
| Sizes | `scale.rs` constants and 4px-rem helpers (`scale::X*`, `ROW`, `BAR`, `ICON`, `ICON_SM`, `MARK`); 1px seams `px(scale::HAIRLINE_PX)` |
| Seam / group divider | `format::divider(cx)`, full-height in its flex row; never a partial stub |
| Rows | `item_row::item_row` for item rows, `rows::backlink_row` and the tree rows in `tree.rs`; 24px high, `text_sm`, `px_3`, hover `list_hover`, selected `list_active` |
| Buttons | kit `Button` `.primary()` (one result), `.danger()` (destructive), `.ghost()` (usually `.small()` in bars), `.outline()` (form fields); `format::text_button`/`compact_text_button` for toggle cells. **Raised edge** (the logo's tile): `.primary()` and `.danger()` go through `format::raised(button, disabled, cx)`, and an active `text_button` cell draws the same: 3px corners (`scale::BUTTON_RADIUS_PX`, the only rounded corner in the app) and a 1px edge lit from above (`theme::bevel`): a light top, slightly darkened sides and a dark bottom that tapers up round the bottom corners like a soft shadow. The edge is overlaid on the button's border so heights stay on the rhythm. The primary fill is near-white in dark mode and near-black in light mode, so there only the contrasting edge shows (the shadow, then the highlight); on danger fills both do. A disabled button is flat. Ghost, outline (fields), inputs, panels and overlays stay square and flat |
| Dialogs / forms | `dialogs::dialog_footer` + the rules in AGENTS.md; the event and math forms share 32 rem width, popover fill, 1px border, `gap_4`/`p_4`, a fixed error line and `Cancel`/primary footer |
| Overlays | `motion::overlay_enter` for panel and backdrop, popover fill + 1px border; kit dialogs use `DialogEntrance::None` |
| Panes / snapped surfaces | `Shell::panel_surface` for width-animated panes; docked panels flush to the pane edge with hairlines only on open sides; widths from `scale.rs` |
| Action results | `format::Notice` via `show_notice`/`inline_notice`; info drains the 4s bar, danger stays until the next action |
| States | `centered_message` / `centered_hint_message` / `view_error` centred in view tabs; `empty_state_hint` / `sidebar_error` / `empty_state` top-left in narrow panes; `Role::Alert` on errors, `Role::Status` on info and confirmations |
| Motion | `motion.rs` only (`enter`, `overlay_enter`, `width_enter`, `edge_enter`, `row_enter`, `smooth_wheel`, `smooth_wheel_when`, `Tween` for state-driven figures such as the strip's slots and the split pane); update the Motion section for every new animated surface |

Before a new surface is done: it has loading, empty and error states that match the
state table; every control has a role and accessible label (plus selected/expanded
state); colours and sizes come from `theme.rs` and `scale.rs`; seams are full-span
hairlines and docked panels are flush; errors are sentences in danger colour with
`Role::Alert`, outside scrolling fields; motion goes through `motion.rs`; and any new
anatomy is recorded here.

## Rules

- No rounded corners, no pills, no gradients, no blur. A control is a rectangle; state
  dots (the unsaved mark) are the only circles.
- One accent. Never tint a whole panel or a row with it; use it on the caret, focus,
  today, unsaved and links.
- A seam between two components is a 1px hairline that snaps to the shared edge and
  runs its full height. Control groups are separated the same way: a full-height
  divider spans the whole bar or section (the status bar cells, the tab strip's mode
  button, the drawing toolbar and zoom bar). Never draw a short, centred partial stub;
  the shared `divider()` helper stretches to its flex row and never sits at an outer
  edge. Inline prose and list metadata use ` - `; never a `|` glyph.
- Selection is a solid neutral fill, not a blue block and never a side stripe.
- Action results use one notice: muted for a confirmation or status, danger for a
  refusal or failure; a success never reads as an error. Notes-pane results are a square
  bottom-right toast on the popover fill, with a hairline border and 12px text. A
  confirmation leaves after four seconds and drains a 4px bar for its remaining time; a
  refusal stays until the next action and has no bar. Prompt footers keep the inline
  form.
- Dates are day-first and unpadded everywhere: `12 Dec` in rows, `Sat 12 Dec` where the
  weekday helps, `23 Nov - 29 Nov 2026` for a week; the year appears only when it
  disambiguates. Date ranges join with ` - `.
- Loading is `Loading <noun>…`, an error offers Retry, and an empty state names the state
  in the primary colour with a muted hint. A view tab (Calendar, Garden, a note)
  centres all three in its body; only the narrow sidebar tree and side panel keep them
  top-left, above where their rows would be.
- Every surface that loads data has all three states, and a new surface is not done
  until its row below exists. Error is always the danger-coloured message plus one
  `Retry` ghost button that re-runs the load; a failed retry shows the error again.

  | Surface | Loading | Empty (state / hint / action) | Error |
  |---|---|---|---|
  | Note | `Loading note…` | `No note open` / choose or start one / New note | message + Retry |
  | Home Today | `Loading calendar…` | `Nothing today` | message + Retry (inline) |
  | Calendar | `Loading calendar…` | the grid always draws; Day panel `Nothing on this day` | message + Retry |
  | Garden | `Loading garden…` | `No plants yet` / `Every note grows a plant here.` / New note | message + Retry |
  | PDF viewer | `Loading PDF…` | `No pages` / `This PDF has no pages to show.` / n/a | message + Retry |
  | Sidebar tree | n/a | `No notes yet` / `Create one to start writing.` / New note, New folder | message + Retry |
  | Side panel | `Loading backlinks…`, `Loading events…` | `No backlinks`, `No headings`, `No events` + a hint | message + Retry |

  A view tab centres its state; the sidebar and side panel keep it top-left; a section
  inside a larger view (Home Today) renders it inline and left-aligned. Loading lines
  are muted; errors are one sentence in danger colour with `Role::Alert`; info and
  confirmations are muted with `Role::Status`.
- Lists are contiguous rows, 24px high, one line per item, truncated rather than
  wrapped. Rows carry no gaps.
- Icons come from the Lucide set `gpui-component` bundles (plus the app's own
  `icons/list-todo.svg`, `icons/folder-plus.svg` and `icons/plus.svg`) at 14px; no
  Unicode glyphs as icons.
- Placeholders say what goes in a field, in sentence case with no end punctuation, and
  never repeat the field's label or show an example value that could pass for input.
  Search and pick fields name the verb and scope (`Search notes`, `Go to note`,
  `Find in note`, `Run a command`). One-line palette entries name the value, then ` - `
  and where it goes or what empty does (`Note name - in Daily`, `Description - empty
  clears it`). Labelled form fields say what goes in them, or what an empty field
  means (`All day`, `No end`, `No link`, `None`); a format hint follows ` - `. A
  required field puts a danger-coloured `*` right after its label and `(required)` in
  its accessible name; never use `Required` as a placeholder.
- Forms and dialogs: the primary action (`Save`, `Create vault`, `Insert`, a one-line
  prompt's row) is disabled until every required field has a value (`Move` allows an
  empty folder path because that means the vault root). Typing in a required field
  updates the control at once, and a disabled primary never commits. Validation
  errors are one sentence, sentence case ending in a period, in the danger colour with
  `Role::Alert`, on one fixed line above the footer and outside the scrolling fields,
  so a zoomed window cannot hide them.
- Keyboard first, but quiet: shortcuts stay in the keymap and every action is reachable
  from a menu or click path. Do not add shortcut hint rows, cheat-sheet bars or footer
  hint text; shortcuts appear only in tooltips, command-palette `Kbd` chips, the math
  form's status line and the drawing's `?` help panel.
- A surface header may wrap; it never clips. Narrow panes drop no action.
