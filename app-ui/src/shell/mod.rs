//! The application shell: sidebar, note list, content pane and status bar.
//!
//! Note bodies are read from the filesystem in the background so a large or slow
//! file never blocks the UI thread. Full-text search reads the persistent SQLite
//! index in the background; the notes themselves remain the source of truth.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use crate::calendar_view::{self, CALENDAR_DIR, CalendarData};
pub(super) use crate::scale;
use app_calendar::{
    CalendarFile, CalendarStore, EventEnd, EventFields, EventTime, Frequency, StoreError,
    StoredCalendar, export_file, import_file,
};
use app_core::index::{Index, Resolver, SearchHit};
use app_core::vault::{NoteContent, Vault, VaultError};
use app_runtime::workspace::{SplitEntry, SplitSide, TabEntry, ViewEntry, Workspace};
use app_runtime::{AppPaths, Keymap};
use gpui_kit::base::{HandleEdge, InteractiveElementExt as _, Selectable, resize_handle};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::dialog::{DialogEntrance, DialogFooter, DialogTitle};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::component::searchable_list::{SearchableGroup, SearchableVec};
use gpui_kit::component::select::{Select, SelectState};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState, SliderValue};
use gpui_kit::component::tab::{Tab as TabItem, TabBar};
use gpui_kit::component::text::{TextView, TextViewState, TextViewStyle};
use gpui_kit::component::{
    ActiveTheme, Icon, IconName, IndexPath, Sizable, WindowExt as _, status_bar::StatusBar,
};
use gpui_kit::{
    Action, Animation, AnimationExt as _, AnyElement, AnyWindowHandle, App, AppContext, Axis,
    Bounds, ClickEvent, Context, CursorStyle, DragMoveEvent, Entity, FocusHandle, Focusable,
    Global, Hsla, IntoElement, KeyBinding, KeyDownEvent, Keystroke, ParentElement, Pixels, Point,
    Render, Role, ScrollEvent, ScrollHandle, SharedString, Styled, Subscription, TestSupportExt,
    UniformListScrollHandle, WeakEntity, Window, div, point, prelude::*, px, relative, rems, size,
    uniform_list,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use zorite_editor::{EditorEvent, EditorState};

gpui_kit::actions!(palette, [DismissPalette, OpenCommands, OpenNotes, Quit]);
gpui_kit::actions!(search, [OpenSearch]);
gpui_kit::actions!(vault, [ReloadNotes]);
gpui_kit::actions!(
    view,
    [
        ShowNotes,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        EditorFontIn,
        EditorFontOut,
        EditorFontReset,
        ToggleFullScreen
    ]
);
gpui_kit::actions!(
    note,
    [
        NewNote,
        SaveNote,
        TogglePreview,
        ToggleSource,
        OpenLink,
        OpenInNewTab,
        OpenDailyNote,
        FindInNote,
        CloseTab,
        NextTab,
        PreviousTab
    ]
);
gpui_kit::actions!(calendar, [ToggleCalendar]);
gpui_kit::actions!(math, [MathNextBox, MathPreviousBox]);

/// Shown when changing the vault would leave an unsaved buffer behind.
const UNSAVED_VAULT: &str = "Unsaved changes: save before changing the vault.";
const LIVE_MODE: &str = "Live";
const SOURCE_MODE: &str = "Source";
const PREVIEW_MODE: &str = "Reading";
/// The pinned renderer keeps roughly 45 KB per rendered block; past this many
/// non-empty lines a preview can cost hundreds of MB, so the editor stays.
// shortcut: a flat line limit, upgrade when the pinned renderer's per-block cost
// drops or a virtualized preview lands.
const PREVIEW_MAX_LINES: usize = 1_000;
/// Base size the zoom level multiplies; keep in step with `theme::init`.
const BASE_FONT_SIZE: f32 = crate::scale::BASE_PX;
/// Sidebar width in rem at first launch, and the bounds a drag clamps to.
const SIDEBAR_WIDTH: f32 = crate::scale::SIDEBAR;
const SIDEBAR_MIN_WIDTH: f32 = crate::scale::SIDEBAR_MIN;
const SIDEBAR_MAX_WIDTH: f32 = crate::scale::SIDEBAR_MAX;

/// Fixed command set; label and action travel together so reordering is safe.
/// Navigation comes first: the palette is also how a keyboard user reaches every
/// pane, not only the ten original note actions.
const COMMANDS: [(&str, CommandId); 30] = [
    ("Go to note", CommandId::Notes),
    ("Go to home", CommandId::Home),
    ("Search notes", CommandId::SearchNotes),
    ("New note", CommandId::NewNote),
    ("New drawing", CommandId::NewDrawing),
    ("New folder", CommandId::NewFolder),
    ("New calendar event", CommandId::NewEvent),
    ("Go to calendar", CommandId::Calendar),
    ("Go to garden", CommandId::Garden),
    (
        "Toggle backlinks, outline and events",
        CommandId::ToggleRightPanel,
    ),
    ("Open in new tab", CommandId::OpenInNewTab),
    ("Toggle source mode", CommandId::ToggleSource),
    ("Reload notes", CommandId::ReloadNotes),
    ("Import ICS", CommandId::ImportIcs),
    ("Export ICS", CommandId::ExportIcs),
    ("Open daily note", CommandId::OpenDailyNote),
    ("New note from template", CommandId::NewFromTemplate),
    // The View menu's toggles, so no layout choice needs the pointer.
    ("Toggle sidebar", CommandId::ToggleSidebar),
    ("Toggle status bar", CommandId::ToggleStatusBar),
    ("Toggle readable line width", CommandId::ToggleReadableWidth),
    ("Toggle smooth scrolling", CommandId::ToggleSmoothScroll),
    ("Toggle garden wind", CommandId::ToggleGardenWind),
    ("Toggle file extensions", CommandId::ToggleShowExtensions),
    ("Choose theme", CommandId::ChooseTheme),
    ("Create a theme", CommandId::CreateTheme),
    ("Toggle dark theme", CommandId::ToggleTheme),
    ("Cycle time of day", CommandId::CycleGardenTime),
    ("Toggle full screen", CommandId::ToggleFullScreen),
    ("Change vault folder", CommandId::ChangeVault),
    ("Quit", CommandId::Quit),
];

/// Commands on the active note, listed only while a note tab is in front.
const NOTE_COMMANDS: [(&str, CommandId); 6] = [
    ("Find in note", CommandId::FindInNote),
    ("Toggle reading view", CommandId::TogglePreview),
    ("Rename note", CommandId::RenameNote),
    ("Move note to folder", CommandId::MoveNote),
    ("Move note to trash", CommandId::TrashNote),
    ("Close tab", CommandId::CloseTab),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommandId {
    MoveNote,
    ReloadFromDisk,
    OverwriteDisk,
    Notes,
    Home,
    ToggleRightPanel,
    ToggleDrawingProps,
    Calendar,
    Garden,
    SearchNotes,
    NewNote,
    NewDrawing,
    ExportDrawingPng,
    NewFolder,
    OpenDailyNote,
    NewFromTemplate,
    NewEvent,
    OpenInNewTab,
    ToggleSource,
    ReloadNotes,
    ImportIcs,
    ExportIcs,
    FindInNote,
    InsertMath,
    InsertEvent,
    TogglePreview,
    RenameNote,
    TrashNote,
    CloseTab,
    ToggleSidebar,
    ToggleStatusBar,
    ToggleReadableWidth,
    ToggleSmoothScroll,
    ToggleGardenWind,
    ToggleShowExtensions,
    ChooseTheme,
    CreateTheme,
    ToggleTheme,
    CycleGardenTime,
    ToggleFullScreen,
    ChangeVault,
    Quit,
}

pub(super) const CONFIGURABLE_ACTIONS: [&str; 11] = [
    "palette::OpenNotes",
    "palette::OpenCommands",
    "search::OpenSearch",
    "note::NewNote",
    "note::SaveNote",
    "note::OpenInNewTab",
    "note::ToggleSource",
    "note::OpenDailyNote",
    "note::FindInNote",
    "calendar::ToggleCalendar",
    "palette::Quit",
];

/// Wait before querying the index, so a fumbled keystroke does not run a search.
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(50);

/// Rows the quick switcher hands to its list. The command list measures every
/// row before its first paint, so handing it a whole 5,000-note vault costs
/// ~340 ms on open and ~190 ms per keystroke. Ranking still sees every note;
/// only the displayed slice is capped.
const PALETTE_ROWS: usize = 100;

/// Hover feedback should read as immediate; the kit's 500 ms default reads as
/// a stall.
const TOOLTIP_SHOW_DELAY: Duration = Duration::from_millis(150);

/// A confirmation toast leaves after this long; its time bar drains over the
/// same span. Refusals stay until the next action, so they get no bar.
const NOTICE_DURATION: Duration = Duration::from_secs(4);
/// How often the shell checks whether the watcher saw files change outside the app.
const WATCH_POLL: Duration = Duration::from_millis(250);

pub fn init(cx: &mut App, keymap: &Keymap) {
    if !cx.has_global::<ShellWindows>() {
        cx.set_global(ShellWindows::default());
    }
    // The editor's own editing keys, scoped to its key context so the app's
    // shortcuts below still win inside a note.
    zorite_editor::bind_keys(cx);
    let mut bindings = vec![
        KeyBinding::new("f5", TogglePreview, None),
        KeyBinding::new("f11", ToggleFullScreen, None),
        KeyBinding::new("ctrl-enter", OpenLink, None),
        KeyBinding::new("ctrl-shift-enter", OpenInNewTab, None),
        KeyBinding::new("ctrl-w", CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
        // Keyboard layouts put "+" behind shift on the same key as "="; keep
        // both spellings so the usual ctrl-+ works without a custom keymap.
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        KeyBinding::new("ctrl-shift-=", EditorFontIn, None),
        KeyBinding::new("ctrl-shift--", EditorFontOut, None),
        KeyBinding::new("ctrl-shift-0", EditorFontReset, None),
        // gpui-component clears a palette query before cancelling. Binding the
        // same context later makes Escape close our overlay on the first press.
        KeyBinding::new("escape", DismissPalette, Some("Command")),
        // Tab walks the visual math editor's boxes; the kit's root binds it to focus.
        KeyBinding::new("tab", MathNextBox, Some(math_form::VISUAL_CONTEXT)),
        KeyBinding::new(
            "shift-tab",
            MathPreviousBox,
            Some(math_form::VISUAL_CONTEXT),
        ),
    ];
    bindings.extend(bind_action(
        cx,
        keymap,
        "palette::OpenNotes",
        "ctrl-p",
        OpenNotes,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "palette::OpenCommands",
        "ctrl-shift-p",
        OpenCommands,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "search::OpenSearch",
        "ctrl-shift-f",
        OpenSearch,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::NewNote",
        "ctrl-shift-n",
        NewNote,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::SaveNote",
        "ctrl-s",
        SaveNote,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::OpenInNewTab",
        "ctrl-shift-enter",
        OpenInNewTab,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::ToggleSource",
        "ctrl-shift-m",
        ToggleSource,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::FindInNote",
        "ctrl-f",
        FindInNote,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "note::OpenDailyNote",
        "ctrl-alt-d",
        OpenDailyNote,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "calendar::ToggleCalendar",
        "ctrl-shift-c",
        ToggleCalendar,
    ));
    bindings.extend(bind_action(cx, keymap, "palette::Quit", "ctrl-q", Quit));

    let unknown = keymap
        .bindings
        .keys()
        .filter(|action| !CONFIGURABLE_ACTIONS.contains(&action.as_str()))
        .map(String::as_str)
        .collect::<Vec<_>>();
    if !unknown.is_empty() {
        tracing::warn!(
            actions = %unknown.join(", "),
            "ignoring unknown keymap actions; configurable actions: {}",
            CONFIGURABLE_ACTIONS.join(", ")
        );
    }
    cx.bind_keys(bindings);
    gpui_kit::base::TooltipDefaults::new()
        .with_show_delay(TOOLTIP_SHOW_DELAY)
        .install(cx);
}

fn bind_action<A: Action>(
    cx: &App,
    keymap: &Keymap,
    action_id: &str,
    default: &'static str,
    action: A,
) -> Vec<KeyBinding> {
    let Some(keys) = keymap.bindings.get(action_id) else {
        return vec![KeyBinding::new(default, action, None)];
    };
    if keys.is_empty() {
        return Vec::new();
    }

    let mut bindings = Vec::new();
    for key in keys {
        let key = key.trim();
        // Chords are deliberately outside M2-008's scope.
        if key.split_whitespace().count() != 1 {
            tracing::warn!(
                action = action_id,
                keystroke = %key,
                "ignoring keymap entry; expected one keystroke, not a chord"
            );
            continue;
        }
        let known = Keystroke::parse_with_os(key, cx.platform_info().os)
            .is_ok_and(|stroke| is_known_key(&stroke.key));
        if !known {
            tracing::warn!(
                action = action_id,
                keystroke = %key,
                "ignoring unknown keymap key; use modifiers such as ctrl-shift followed by a character or named key"
            );
            continue;
        }
        match KeyBinding::load(key, action.boxed_clone(), None, false, None, cx) {
            Ok(binding) => bindings.push(binding),
            Err(error) => tracing::warn!(
                action = action_id,
                keystroke = %key,
                "ignoring unknown keymap key: {error}"
            ),
        }
    }
    if bindings.is_empty() {
        vec![KeyBinding::new(default, action, None)]
    } else {
        bindings
    }
}

// shortcut: standard named keys only, upgrade when platform-specific XKB keys are needed.
fn is_known_key(key: &str) -> bool {
    if key.chars().count() == 1 {
        return true;
    }
    if matches!(
        key,
        "enter"
            | "escape"
            | "tab"
            | "space"
            | "backspace"
            | "delete"
            | "left"
            | "right"
            | "up"
            | "down"
            | "pageup"
            | "pagedown"
            | "insert"
            | "home"
            | "end"
            | "back"
            | "forward"
            | "cut"
            | "copy"
            | "paste"
            | "new"
            | "open"
            | "save"
            | "shift"
            | "control"
            | "alt"
            | "platform"
            | "function"
    ) {
        return true;
    }
    key.strip_prefix('f')
        .and_then(|number| number.parse::<u8>().ok())
        .filter(|number| (1..=35).contains(number))
        .is_some_and(|number| key == format!("f{number}"))
}

pub struct Shell {
    focus: FocusHandle,
    /// The sidebar splitter, so Tab reaches it and the arrows resize.
    sidebar_split: FocusHandle,
    vault: Option<VaultView>,
    error: Option<String>,
    /// App directories for a vault switch; None in unit tests that do not switch.
    app_paths: Option<AppPaths>,
    /// File, View or Settings menu open under the top bar.
    open_menu: Option<TopMenu>,
    /// Keyboard row highlight among the open menu's enabled rows; None for pointer use.
    menu_cursor: Option<usize>,
    /// The open menu's enabled row actions, refilled each render so Enter can run one.
    menu_actions: std::cell::RefCell<Vec<MenuAction>>,
    /// The top-bar menu strip is revealed; false leaves only its trigger.
    menu_bar_open: bool,
    /// A press on the client-decorated top bar is waiting to turn into a window move.
    window_drag: bool,
    /// Every open tab: notes and views (D-0045). The split pane's tab stays in
    /// this list too, hidden from the main strip.
    tabs: Vec<Tab>,
    /// PDF viewer state keyed by vault path, and its page caches.
    pdf: pdf::Pdfs,
    /// The main pane's tab on the content surface; any kind.
    selected: Option<usize>,
    /// The main pane's note tab. It stays put while a view is selected, because
    /// links and the File menu keep acting on it; when a note is selected it is
    /// that note.
    active: Option<usize>,
    /// The one split pane, when one is open: its tab lives in `tabs` and sits on
    /// `side` of the main pane.
    split: Option<SplitPane>,
    /// Keyboard focus and active-tab actions belong to the split pane.
    split_focused: bool,
    /// The tab being dragged, for source dimming and drop matching.
    tab_drag: Option<TabDrag>,
    /// The drop target under the pointer during a tab drag.
    tab_drop: Option<TabDrop>,
    /// Bumped per tab drag so each drag preview's entrance replays.
    tab_drag_seq: u64,
    /// The strip's frame plan and the widths it remembers between frames.
    strip_motion: strip::StripMotion,
    /// Repaints the strip while a slot or the split pane is still moving.
    strip_repaint: motion::Repaint,
    /// The split pane opening, from nothing to its share of the content width.
    split_enter: Option<motion::Tween>,
    /// The split pane closing; it keeps its tab until the figure settles.
    split_exit: Option<split::SplitExit>,
    /// Sequence of the split exit timer, so a stale one does nothing.
    split_exit_seq: u64,
    /// Latest workspace state waiting for its background write, coalescing bursts.
    workspace_pending: std::cell::RefCell<Option<(PathBuf, Workspace)>>,
    /// A background workspace write is in flight.
    workspace_saving: std::cell::Cell<bool>,
    /// A window close from the frame is waiting on the dirty prompt, not a quit.
    quit_closes_window: bool,
    /// Whether this window writes the vault's disposable workspace.json. Torn-off
    /// windows share the file but do not overwrite the original window's state.
    owns_workspace: bool,
    /// A dirty active tab waiting on Save / Discard / Cancel before a replace.
    pending_replace: Option<PendingReplace>,
    /// Vault-relative path of the dirty tab whose close dialog is open.
    close_prompt: Option<String>,
    /// A quit dialog is open; another quit request must not stack one.
    quit_prompt_open: bool,
    tab_scroll: ScrollHandle,
    /// Monotonic tab-read generation; a late result can never match a new tab.
    load_seq: u64,
    palette: Option<Palette>,
    /// The right panel's tab; whether it is open is `layout.right_panel`.
    panel: PanelTab,
    /// The window title last handed to the platform, so it is set only on a change.
    window_title: String,
    /// The one open date picker, over the window; None when closed.
    date_picker: Option<DatePicker>,
    /// The `daily_folder` setting; vault-relative.
    daily_folder: String,
    /// The `garden_time` and `garden_daylight` settings: the Garden's light.
    garden_time: app_runtime::GardenTime,
    garden_daylight: u8,
    /// Notes-pane and vault results or refusals shown as a bottom-right toast.
    notes_notice: Option<Notice>,
    /// Bumped per notice so a stale dismiss timer cannot clear a newer one.
    notice_seq: u64,
    /// New-note, new-folder and rename prompt error, shown under the prompt.
    entry_message: Option<String>,
    /// Import/export prompt error, shown under the prompt until the next attempt.
    ics_message: Option<String>,
    garden_load_id: u64,
    /// One calendar read shared by the Calendar, Home and the right panel.
    calendar_data: CalendarLoad,
    /// Like `load_id`, but for the calendar reload.
    calendar_load_id: u64,
    /// Event form over the calendar; None when closed.
    calendar_editor: Option<CalendarEditor>,
    /// Math form over a note; None when closed.
    math_form: Option<math_form::MathForm>,
    /// A formula's right-click menu; None when closed.
    math_menu: Option<math_form::MathMenu>,
    /// Persistent index shared by search and backlinks.
    index_path: Option<PathBuf>,
    /// The index has been opened and rescanned for the current vault.
    index_ready: bool,
    /// A rescan is in flight; another request is ignored.
    index_rescanning: bool,
    /// Keeps the vault watcher alive; the flag is set when files changed outside.
    watch: Option<app_runtime::VaultWatcher>,
    /// Incremented per watcher start so a stale background start is dropped.
    watch_id: u64,
    /// Incremented per search query so a stale result cannot win.
    search_load_id: u64,
    /// Note path and query whose first match should get the caret after loading.
    pending_caret: Option<(String, String)>,
    /// Backlinks for the active note, shown in the right panel.
    backlinks: BacklinkLoad,
    /// Like `load_id`, but for the backlink query.
    backlink_load_id: u64,
    /// Config directory, for the Settings menu's file links.
    config_dir: Option<PathBuf>,
    /// UI scale; every layout size and text size is relative to the rem size.
    zoom: f32,
    /// Where the zoom preference is kept; None in tests.
    zoom_path: Option<PathBuf>,
    /// Editor text size in px at 100% UI zoom, saved in settings.json.
    editor_font_size: u16,
    /// Sidebar width in rem, changed by the edge handle.
    sidebar_width: f32,
    /// Where the sidebar width is kept; None in tests.
    sidebar_width_path: Option<PathBuf>,
    /// Which chrome panels are shown and which side the sidebar sits on.
    layout: Layout,
    /// Where the layout is kept; None in tests.
    layout_path: Option<PathBuf>,
    /// Sequence of the sidebar's current reveal or collapse; None paints it settled.
    sidebar_motion: Option<u64>,
    /// Sequence of the right panel's current open or close; None paints it settled.
    right_panel_motion: Option<u64>,
    /// Sequence of the drawing inspector's current show or hide; None paints it settled.
    props_motion: Option<u64>,
    /// The drawing inspector's opacity slider; one state shared by open drawings.
    opacity_slider: Entity<SliderState>,
    _opacity_events: Subscription,
    /// The folder whose rows are settling in, with the arm of its timer; None
    /// paints the tree settled.
    tree_reveal: Option<(String, u64)>,
    /// Vault folders the Notes tree keeps folded, by vault-relative path.
    collapsed: BTreeSet<String>,
    /// The flattened Notes tree; rebuilt on a tree change, not on every frame.
    tree: TreeRows,
    tree_scroll: UniformListScrollHandle,
    /// Path of the tree row being dragged, while a tree drag is active.
    tree_drag: Option<SharedString>,
    /// Folder row the active tree drag would drop into, when one is valid.
    tree_drop: Option<SharedString>,
    /// Last pointer position during a tree drag, so edge autoscroll can retarget.
    tree_drag_point: Point<Pixels>,
    /// Scroll direction while a tree drag sits in the top or bottom edge zone.
    tree_drag_scroll: Option<f32>,
    /// Whether the drag-autoscroll follow loop is running.
    tree_drag_scrolling: bool,
    /// Bumped per drag so each preview's entrance replays.
    tree_drag_seq: u64,
    /// The row the tree's one context menu was opened on; None is empty space.
    tree_menu_target: Rc<std::cell::RefCell<Option<TreeMenuTarget>>>,
    /// Scroll areas without a handle of their own, by element id; see `scroll_area`.
    scrolls: std::cell::RefCell<BTreeMap<String, ScrollHandle>>,
    /// A rename or move is running in the background; a second one waits.
    retarget_busy: bool,
    /// The notes Home lists, newest edit first; read in the background on entry.
    home_recent: Vec<String>,
    home_load_id: u64,
    /// ctrl-f's bar over one note editor.
    find: Option<find::Find>,
    /// The note list under an open `[[`, and the `[[` Escape dismissed.
    link_complete: Option<link_complete::LinkComplete>,
    link_dismissed: Option<usize>,
    _link_keys: Subscription,
}

/// Which pane owns keyboard focus and active-tab actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PaneId {
    Main,
    Split,
}

/// The single split pane slot: which tab it shows and which side it sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SplitPane {
    pub(super) tab: usize,
    pub(super) side: SplitSide,
}

/// The tab being dragged from a strip, and where it came from.
#[derive(Clone)]
pub(super) struct TabDrag {
    pub(super) index: usize,
    pub(super) from_split: bool,
    pub(super) label: SharedString,
    pub(super) dirty: bool,
}

/// Where a dragged tab would land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TabDrop {
    /// A new split on the left or right half of the content area.
    SplitLeft,
    SplitRight,
    /// The existing split pane (swap a main tab into it).
    SplitPane,
    /// The main pane (merge a dragged split tab back into the strip).
    MainPane,
}

/// Live shell windows in this app process, for cross-window close and quit guards.
#[derive(Default)]
pub(crate) struct ShellWindows {
    pub(crate) live: std::cell::RefCell<Vec<(AnyWindowHandle, WeakEntity<Shell>)>>,
}

impl Global for ShellWindows {}

/// What a torn-off window opens: a moved note with its editor state intact, an
/// open PDF with its parsed document and page cache, the Garden with its loaded world,
/// or an entry rebuilt from the vault (views, files and drawings).
enum InitialTab {
    Note(NoteView),
    Pdf { path: String, doc: pdf::PdfDoc },
    Garden(Box<GardenView>),
    Entry(TabEntry),
}

/// Optional app-state locations. Tests omit them or point them at temp directories.
#[derive(Default)]
pub struct ShellPaths {
    /// Persistent search index for the startup vault.
    pub index: Option<PathBuf>,
    pub zoom: Option<PathBuf>,
    pub sidebar_width: Option<PathBuf>,
    /// Config and data directories; without them the shell cannot switch vaults.
    pub app: Option<AppPaths>,
    /// Enable the first-run welcome guide; it opens when a vault is present and
    /// its app-state marker is missing. Tests default off so only guide tests
    /// opt in.
    pub welcome: bool,
}

struct CalendarView {
    span: CalendarSpan,
    anchor: jiff::civil::Date,
    /// Case-insensitive category filter; None shows every event.
    category: Option<String>,
    /// Editor-open or reload error, shown under the header until the next load.
    message: Option<String>,
    /// Last import/export result, kept across the reload that follows it.
    notice: Option<String>,
    /// Keyboard row in the Day panel, for the day it was set on; None keeps the keys
    /// on the grid.
    day_row: Option<(jiff::civil::Date, usize)>,
}

/// Open notes and the rest of the vault, grouped for the event Link picker.
type LinkSelect = SelectState<SearchableVec<SearchableGroup<String>>>;

struct CalendarEditor {
    /// Existing resource; None while creating a new event.
    source: Option<StoredCalendar>,
    uid: String,
    title: Entity<InputState>,
    /// Chosen in the shared date picker, so it is always a valid day.
    date: jiff::civil::Date,
    time: Entity<InputState>,
    /// Same-day or overnight end time. Empty keeps an end the form could not show
    /// (multi-day or a duration) and clears one it did show (`loaded_end`).
    end: Entity<InputState>,
    /// The end the form showed on load. Left as is, the stored end keeps its length
    /// from the start, so moving the start never turns the event inside out.
    loaded_end: Option<jiff::civil::Time>,
    categories: Entity<InputState>,
    /// One line; empty clears `LOCATION`.
    location: Entity<InputState>,
    /// Multi-line `DESCRIPTION`; empty clears it.
    notes: Entity<gpui_kit::component::input::TextareaState>,
    link: Entity<LinkSelect>,
    /// The edited event is a series; only its stored occurrence is shown.
    recurring: bool,
    repeat: calendar::FormChoice<Option<Frequency>>,
    /// Minutes before the start; `None` is no reminder.
    reminder: calendar::FormChoice<Option<u32>>,
    /// The loaded event is timed and has alarms, which clearing Time would silence.
    timed_reminder: bool,
    message: Option<String>,
    /// Kept so replacing the editor removes the input observers.
    _events: Vec<Subscription>,
}

impl CalendarView {
    fn new(anchor: jiff::civil::Date) -> Self {
        Self {
            span: CalendarSpan::Month,
            anchor,
            category: None,
            message: None,
            notice: None,
            day_row: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CalendarSpan {
    Month,
    Week,
}

#[derive(Debug)]
enum CalendarLoad {
    Loading,
    Loaded(CalendarData),
    Error(String),
}

type MenuAction = Rc<dyn Fn(&mut Shell, &mut Window, &mut Context<Shell>)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopMenu {
    File,
    View,
    Settings,
    Help,
}

/// What the right panel shows for the active note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelTab {
    Backlinks,
    Outline,
    Events,
}

/// The tree row whose context menu is open, captured when the row is pressed.
#[derive(Clone)]
pub(super) enum TreeMenuTarget {
    Folder(SharedString),
    Note(SharedString),
    Drawing(SharedString),
    File(SharedString),
}

/// Drag payload for the sidebar edge; only carried, never painted.
#[derive(Clone)]
struct SidebarResize;

impl Render for SidebarResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[derive(Debug)]
enum BacklinkLoad {
    Loading,
    Loaded(Vec<String>),
    Error(String),
}

#[derive(Clone)]
struct VaultView {
    vault: Vault,
    name: String,
    notes: Vec<String>,
    /// Drawings (`.svg` files ksic wrote), sorted. They are not notes: no index, no links.
    drawings: Vec<String>,
    /// Other files ksic lists in the tree but cannot open, sorted.
    files: Vec<String>,
    /// Folders listed even while empty, so a new one shows before its first note.
    folders: Vec<String>,
    selected: Option<usize>,
}

impl VaultView {
    fn selected_path(&self) -> Option<&str> {
        self.notes.get(self.selected?).map(String::as_str)
    }
}

#[derive(Debug)]
pub(super) struct NoteView {
    path: String,
    body: NoteBody,
    /// Kept so replacing the view removes the change observers.
    _editor_events: Vec<Subscription>,
    /// Word count, recomputed for the active tab each frame it changes.
    words: WordCount,
    /// Cached dirty state, settled at the frame that paints the tab.
    dirty: bool,
    /// What `words` and `dirty` were last settled against: the editor's content
    /// generation plus the saved text's address and length (a save or reload swaps the
    /// `String`). Unchanged means the frame skips the whole-buffer scans.
    counted: Option<(u64, usize, usize)>,
    /// Set when the on-disk bytes changed under us; save asks the user to choose.
    conflict: bool,
    /// A background save is writing; a second save waits for it.
    saving: bool,
    /// Inline save/switch error, cleared on the next successful action.
    message: Option<String>,
    /// Reading mode: the rendered view replaces the editor.
    preview: bool,
    /// The editing mode to return to from Reading: Live when true, Source when
    /// false.
    live: bool,
    /// A change or selection move asked the next frame to scroll the caret in.
    reveal_caret: bool,
    /// Host scroll for the auto-growing editor; kept per tab.
    scroll: ScrollHandle,
    /// Keeps the reading scroll across mode and tab switches.
    preview_state: Entity<TextViewState>,
    /// Incremented per read so a stale result cannot populate this tab.
    load_id: u64,
}

/// Why a background save did not write.
enum SaveError {
    /// The file changed on disk since it was loaded.
    Conflict,
    Write(String),
}

/// Word and character counts for one editor buffer, cached once per edit or frame.
#[derive(Debug, Default)]
struct WordCount {
    count: usize,
    chars: usize,
}

impl WordCount {
    /// One pass for both counts (two passes cost 5 ms on a 1 MB note, per keystroke).
    fn new(text: &str) -> Self {
        let (mut count, mut chars, mut in_word) = (0, 0, false);
        for c in text.chars() {
            chars += 1;
            let space = c.is_whitespace();
            count += usize::from(!space && !in_word);
            in_word = !space;
        }
        Self { count, chars }
    }

    fn count(&self) -> usize {
        self.count
    }

    fn chars(&self) -> usize {
        self.chars
    }
}

/// The active tab a dirty replace would overwrite, and the note to open.
struct PendingReplace {
    tab: usize,
    target: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpenMode {
    Replace,
    NewTab,
}

/// One tab in the strip (D-0045). A view kind is a singleton and a note is one tab
/// per file; opening what is already
/// open selects its tab.
enum Tab {
    Note(NoteView),
    /// What now: today's events and recent notes. A singleton.
    Home,
    Calendar(CalendarView),
    Garden(GardenView),
    /// A drawing, one tab per file.
    Drawing(DrawingTab),
    /// A file ksic lists but cannot open, or a PDF shown in the viewer; one tab per file.
    File(String),
}

/// Subscribe a shell to one note editor's events, so a moved tab re-binds to its
/// new window and shell.
fn editor_subscriptions(
    editor: &Entity<EditorState>,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Vec<Subscription> {
    vec![cx.subscribe_in(
        editor,
        window,
        |shell, editor, event: &EditorEvent, window, cx| {
            match event {
                EditorEvent::Changed => {
                    shell.note_changed(editor, cx);
                    shell.find_buffer_changed(editor, cx);
                    shell.link_complete_update(editor, cx);
                }
                EditorEvent::SelectionChanged => {
                    shell.note_caret_moved(editor);
                    shell.link_complete_update(editor, cx);
                }
                EditorEvent::OpenWikiLink(target) => {
                    shell.follow_wikilink(target, OpenMode::Replace, window, cx)
                }
                EditorEvent::OpenLink(target) => shell.open_markdown_link(target, window, cx),
                // A click on a formula opens the math form on it.
                EditorEvent::EditMath {
                    range,
                    source,
                    inline,
                    pointer: true,
                    ..
                } => {
                    shell.focus_pane_of(editor);
                    let target = math_form::MathTarget::Edit {
                        range: range.clone(),
                        source: source.to_string(),
                        inline: *inline,
                    };
                    shell.open_math_form(editor.clone(), target, window, cx);
                }
                EditorEvent::InsertMath => {
                    shell.open_math_insert(editor.clone(), window, cx);
                }
                EditorEvent::InsertEvent => shell.open_event_picker(window, cx),
                EditorEvent::MathMenu {
                    range,
                    source,
                    position,
                } => shell.open_math_menu(
                    editor.clone(),
                    range.clone(),
                    source.clone(),
                    *position,
                    window,
                    cx,
                ),
                // The form is modal and the property editor does not exist,
                // so a caret arriving by arrow or word-jump steps past the
                // construct in the direction it was moving.
                EditorEvent::EditMath { range, at_end, .. }
                | EditorEvent::EditProperties { range, at_end, .. } => {
                    let offset = if *at_end { range.start } else { range.end };
                    editor.update(cx, |editor, cx| editor.set_cursor(offset, cx));
                }
                _ => return,
            }
            cx.notify();
        },
    )]
}

impl NoteView {
    fn loading(path: String, cx: &mut Context<Shell>) -> Self {
        Self {
            path,
            body: NoteBody::Loading,
            _editor_events: Vec::new(),
            words: WordCount::default(),
            dirty: false,
            counted: None,
            conflict: false,
            saving: false,
            message: None,
            preview: false,
            live: true,
            reveal_caret: false,
            scroll: ScrollHandle::new(),
            preview_state: cx.new(|cx| TextViewState::markdown("", cx)),
            load_id: 0,
        }
    }

    fn new(
        path: String,
        result: Result<NoteContent, VaultError>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> Self {
        let mut view = Self::loading(path, cx);
        view.set_loaded(result, window, cx);
        view
    }

    /// Replace the body with a freshly read note, clearing the previous state.
    fn set_loaded(
        &mut self,
        result: Result<NoteContent, VaultError>,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) {
        let mut preview_refused = None;
        let (body, editor_events, words) = match result {
            Ok(content) => {
                let NoteContent { text, hash } = content;
                let editor = cx.new(|cx| {
                    let mut editor = EditorState::new(window, cx).with_text(text);
                    // ksic hides the gutter drag grip; see vendor/zorite-editor.
                    editor.set_grip_visible(false);
                    images::install_image_provider(&mut editor, &self.path, cx);
                    math::install_math_provider(&mut editor, cx);
                    editor
                });
                if self.live {
                    let style = crate::theme::syntax_style(cx);
                    editor.update(cx, |editor, cx| editor.set_markdown_style(style, cx));
                }
                let events = editor_subscriptions(&editor, window, cx);
                // Only a tab in reading mode renders the preview, and switching to
                // it re-syncs from the editor, so opening a note parses no Markdown.
                if self.preview {
                    let text = editor.read(cx).text().to_owned();
                    let lines = preview_line_count(&text);
                    if lines > PREVIEW_MAX_LINES {
                        self.preview = false;
                        preview_refused = Some(preview_limit_message(lines));
                    } else {
                        self.preview_state.update(cx, |state, cx| {
                            state.set_text(preview_body(&text), cx);
                        });
                    }
                }
                let words = WordCount::new(editor.read(cx).text());
                let saved = SavedText::of(editor.read(cx).text());
                (
                    NoteBody::Loaded {
                        saved,
                        hash,
                        editor,
                    },
                    events,
                    words,
                )
            }
            Err(error) => (
                NoteBody::Error(error.to_string()),
                Vec::new(),
                WordCount::default(),
            ),
        };
        self.body = body;
        self._editor_events = editor_events;
        self.words = words;
        self.dirty = false;
        self.counted = None;
        self.conflict = false;
        self.message = preview_refused;
    }

    /// A background save of `snapshot` landed with `hash`. The tab is saved as of that
    /// text; anything typed since stays dirty.
    fn finish_save(&mut self, snapshot: String, hash: blake3::Hash, cx: &App) {
        let NoteBody::Loaded {
            saved,
            hash: loaded_hash,
            editor,
        } = &mut self.body
        else {
            return;
        };
        self.dirty = editor.read(cx).text() != snapshot;
        *saved = SavedText {
            len: snapshot.len(),
            hash,
        };
        *loaded_hash = hash;
        self.message = None;
    }

    fn is_dirty(&self, cx: &App) -> bool {
        if !self.dirty {
            return false;
        }
        match &self.body {
            // A different length is dirty without a buffer pass; deleting back to
            // the saved length needs the compare.
            NoteBody::Loaded { saved, editor, .. } => !saved.matches(editor.read(cx).text()),
            _ => false,
        }
    }

    /// Refresh the reading view from a newly loaded or externally written body.
    fn sync_preview(&self, text: &str, cx: &mut Context<Shell>) {
        if !self.preview {
            return;
        }
        self.preview_state
            .update(cx, |state, cx| state.set_text(preview_body(text), cx));
    }
}

/// Length and BLAKE3 of a note's last saved text. Keeping the hash instead of a second
/// copy of the text saves one note size per open tab; a compare costs one hash pass
/// (about 0.3 ms per MB) and only when the length matches.
#[derive(Clone, Copy, Debug)]
struct SavedText {
    len: usize,
    hash: blake3::Hash,
}

impl SavedText {
    fn of(text: &str) -> Self {
        Self {
            len: text.len(),
            hash: blake3::hash(text.as_bytes()),
        }
    }

    fn matches(&self, text: &str) -> bool {
        text.len() == self.len && blake3::hash(text.as_bytes()) == self.hash
    }

    /// A cheap stand-in for "the saved text changed", for frame caches.
    fn key(&self) -> (usize, usize) {
        let head = self.hash.as_bytes()[..8].try_into().unwrap_or([0; 8]);
        (self.len, u64::from_le_bytes(head) as usize)
    }
}

#[cfg(test)]
mod word_count_tests {
    use super::WordCount;

    #[test]
    fn counts_like_split_whitespace() {
        for text in [
            "",
            "one",
            "  two  words\n",
            "tab\tsep\u{a0}nbsp\u{2003}em\u{3000}ideo",
            "línea con acentos y ñ\r\nsegunda línea",
            "emoji 🙂 here",
        ] {
            let counted = WordCount::new(text);
            assert_eq!(counted.count, text.split_whitespace().count(), "{text:?}");
            assert_eq!(counted.chars, text.chars().count(), "{text:?}");
        }
    }
}

#[cfg(test)]
mod saved_text_tests {
    use super::SavedText;

    #[test]
    fn matches_only_the_exact_text() {
        let saved = SavedText::of("hello\n");
        assert!(saved.matches("hello\n"));
        assert!(!saved.matches("hello"), "different length");
        assert!(!saved.matches("jello\n"), "same length, different bytes");
        assert!(SavedText::of("").matches(""));
    }
}

#[derive(Clone, Debug)]
enum NoteBody {
    Loading,
    Loaded {
        /// The text last read or written, as length and hash; the editor holds the
        /// only copy of the text.
        saved: SavedText,
        hash: blake3::Hash,
        editor: Entity<EditorState>,
    },
    Error(String),
}

struct Palette {
    state: Entity<CommandState>,
    mode: PaletteMode,
    /// Note paths in the order the component shows them.
    ranked: Vec<String>,
    /// Full-text hits for `Search`, in the order the component shows them.
    hits: Vec<SearchHit>,
    /// Search hit count, indexing notice, or a search error.
    status: Option<Notice>,
    /// Give focus back to the editor when this palette closes; the shell when false.
    return_to_editor: bool,
    /// Folder a new entry goes in, or the note a rename starts from.
    target: Option<String>,
    /// New note only: the template whose text the note starts from.
    template: Option<String>,
    /// `Themes` only: the rows, and what to put back if none is chosen.
    themes: Option<themes::ThemePicker>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PaletteMode {
    Notes,
    Commands,
    Search,
    NewNote,
    NewDrawing,
    NewFolder,
    MoveEntry,
    RenameNote,
    ImportIcs,
    ExportIcs,
    /// Pick a note from `Templates/` before the new-note prompt.
    Templates,
    /// Pick a calendar event to reference at the caret.
    InsertEvent,
    /// Pick a colour theme, previewing each as the highlight moves.
    Themes,
}

impl Shell {
    /// A vertical scroll area named `key`, with wheel steps that follow
    /// View > Smooth scrolling. The handle outlives the frame, as the element
    /// state it replaces did.
    // shortcut: handles are never dropped (one per area or week day seen), upgrade
    // when a view mints keys without bound.
    pub(super) fn scroll_area<E: StatefulInteractiveElement + Styled>(
        &self,
        element: E,
        key: impl Into<String>,
    ) -> E {
        let handle = self
            .scrolls
            .borrow_mut()
            .entry(key.into())
            .or_default()
            .clone();
        let element = element.overflow_y_scroll().track_scroll(&handle);
        motion::smooth_wheel(element, &handle, self.layout.smooth_scroll)
    }

    pub fn new(
        vault: Option<PathBuf>,
        paths: ShellPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_inner(vault, None, paths, None, window, cx)
    }

    /// Build a torn-off window with one initial tab, skipping workspace restore
    /// and reusing the source window's vault listing.
    fn new_with_tab(
        vault: VaultView,
        paths: ShellPaths,
        start: InitialTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_inner(None, Some(vault), paths, Some(start), window, cx)
    }

    fn new_inner(
        vault_path: Option<PathBuf>,
        torn_vault: Option<VaultView>,
        paths: ShellPaths,
        start: Option<InitialTab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fresh = start.is_some();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let ShellPaths {
            index: index_path,
            zoom: zoom_path,
            sidebar_width: sidebar_width_path,
            app,
            welcome,
        } = paths;
        let zoom = zoom_path.as_deref().map_or(1.0, load_zoom);
        let sidebar_width = sidebar_width_path
            .as_deref()
            .map_or(SIDEBAR_WIDTH, load_sidebar_width);
        let layout_path = zoom_path.as_ref().map(|path| path.with_file_name("layout"));
        let layout = layout_path.as_deref().map(Layout::load).unwrap_or_default();

        let (mut vault, error) = match (torn_vault, vault_path.map(|path| open_vault(&path))) {
            (Some(mut view), _) => {
                view.selected = None;
                images::set_image_root(view.vault.root(), cx);
                (Some(view), None)
            }
            (None, None) => (None, None),
            (None, Some(Ok(opened))) => {
                images::set_image_root(opened.vault.root(), cx);
                (
                    Some(VaultView {
                        vault: opened.vault,
                        name: opened.name,
                        notes: opened.notes,
                        drawings: opened.drawings,
                        files: opened.files,
                        folders: opened.folders,
                        selected: None,
                    }),
                    None,
                )
            }
            (None, Some(Err(error))) => (None, Some(error)),
        };
        let config = vault_config(app.as_ref(), vault.as_ref().map(|view| view.vault.root()));
        let editor_font_size = config.settings.editor_font_size;
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = px(editor_font_size as f32 * zoom);
        });
        window.set_rem_size(px(BASE_FONT_SIZE * zoom));
        let workspace = if fresh {
            Workspace::default()
        } else {
            vault
                .as_ref()
                .map(|view| Workspace::load(view.vault.root()))
                .unwrap_or_default()
        };
        let collapsed = vault.as_ref().map_or_else(BTreeSet::new, |view| {
            workspace
                .collapsed
                .iter()
                .filter(|folder| view.folders.binary_search(folder).is_ok())
                .cloned()
                .collect()
        });
        let mut initial_pdf = None;
        let mut restored = match start {
            Some(InitialTab::Note(mut note)) => {
                if let NoteBody::Loaded { editor, .. } = &note.body {
                    note._editor_events = editor_subscriptions(editor, window, cx);
                }
                Restored {
                    tabs: vec![Tab::Note(note)],
                    selected: Some(0),
                    active: Some(0),
                    split: None,
                }
            }
            Some(InitialTab::Pdf { path, doc }) => {
                initial_pdf = Some((path.clone(), doc));
                Restored {
                    tabs: vec![Tab::File(path)],
                    selected: Some(0),
                    active: None,
                    split: None,
                }
            }
            Some(InitialTab::Garden(view)) => Restored {
                tabs: vec![Tab::Garden(view.carried())],
                selected: Some(0),
                active: None,
                split: None,
            },
            Some(InitialTab::Entry(entry)) => {
                vault.as_ref().map_or_else(Restored::default, |view| {
                    restore_one(&entry, view, window, cx)
                })
            }
            None => vault.as_ref().map_or_else(Restored::default, |view| {
                restore_tabs(view, &workspace, window, cx)
            }),
        };
        if restored.tabs.is_empty()
            && let Some(view) = vault.as_ref()
        {
            restored = opening_tabs(view, window, cx);
        }
        let Restored {
            tabs,
            selected,
            active,
            split,
        } = restored;
        if let Some(view) = vault.as_mut() {
            view.selected = active
                .and_then(|index| match tabs.get(index) {
                    Some(Tab::Note(note)) => Some(note),
                    _ => None,
                })
                .and_then(|note| view.notes.binary_search(&note.path).ok());
        }
        let tree = vault.as_ref().map_or_else(TreeRows::default, |view| {
            TreeRows::build(view, &collapsed, layout.show_extensions)
        });
        let config_dir = app.as_ref().map(|paths| paths.config_dir().to_path_buf());
        let config_notice = config_notice(&config.warnings);
        let (opacity_slider, opacity_events) = Self::drawing_opacity_slider(window, cx);
        let mut shell = Self {
            focus,
            vault,
            error,
            app_paths: app,
            open_menu: None,
            menu_cursor: None,
            menu_actions: Default::default(),
            menu_bar_open: false,
            window_drag: false,
            tabs,
            pdf: pdf::Pdfs::default(),
            selected,
            active,
            split,
            split_focused: false,
            tab_drag: None,
            tab_drop: None,
            tab_drag_seq: 0,
            strip_motion: strip::StripMotion::default(),
            strip_repaint: motion::Repaint::default(),
            split_enter: None,
            split_exit: None,
            split_exit_seq: 0,
            workspace_pending: std::cell::RefCell::new(None),
            workspace_saving: std::cell::Cell::new(false),
            quit_closes_window: false,
            owns_workspace: !fresh,
            pending_replace: None,
            close_prompt: None,
            quit_prompt_open: false,
            tab_scroll: ScrollHandle::new(),
            load_seq: 0,
            palette: None,
            panel: PanelTab::Backlinks,
            window_title: String::new(),
            date_picker: None,
            daily_folder: config.settings.daily_folder,
            garden_time: config.settings.garden_time,
            garden_daylight: config.settings.garden_daylight,
            notes_notice: None,
            notice_seq: 0,
            entry_message: None,
            ics_message: None,
            garden_load_id: 0,
            calendar_data: CalendarLoad::Loading,
            calendar_load_id: 0,
            calendar_editor: None,
            math_form: None,
            math_menu: None,
            index_path,
            index_ready: false,
            index_rescanning: false,
            watch: None,
            watch_id: 0,
            search_load_id: 0,
            pending_caret: None,
            backlinks: BacklinkLoad::Loaded(Vec::new()),
            backlink_load_id: 0,
            config_dir,
            zoom,
            zoom_path,
            editor_font_size,
            sidebar_split: cx.focus_handle().tab_stop(true),
            sidebar_width,
            sidebar_width_path,
            layout,
            layout_path,
            sidebar_motion: None,
            right_panel_motion: None,
            props_motion: None,
            opacity_slider,
            _opacity_events: opacity_events,
            tree_reveal: None,
            collapsed,
            tree,
            tree_scroll: UniformListScrollHandle::new(),
            tree_drag: None,
            tree_drop: None,
            tree_drag_point: point(px(0.), px(0.)),
            tree_drag_scroll: None,
            tree_drag_scrolling: false,
            tree_drag_seq: 0,
            tree_menu_target: Rc::new(std::cell::RefCell::new(None)),
            scrolls: Default::default(),
            retarget_busy: false,
            home_recent: Vec::new(),
            home_load_id: 0,
            find: None,
            link_complete: None,
            link_dismissed: None,
            _link_keys: Self::link_complete_intercept(cx),
        };
        if let Some((path, doc)) = initial_pdf {
            shell.pdf.insert(path, doc);
        }
        shell.register_window(window, cx);
        // An unreadable settings or keymap file keeps defaults; say so where it is seen.
        if let Some(notice) = config_notice {
            shell.show_notice(notice, cx);
        }
        // A restored view tab loads its data like any other entry into it.
        shell.enter_selected_view(window, cx);
        shell.prime_split_view(window, cx);
        if fresh {
            shell.focus_active_note(window, cx);
        }
        shell.start_watch(window, cx);
        shell.start_daylight_tick(cx);
        if welcome {
            // The dialog layer is owned by the window root, which exists only
            // after the builder returns this shell.
            let weak = cx.entity().downgrade();
            window.defer(cx, move |window, cx| {
                let _ = weak.update(cx, |shell, cx| {
                    let seen = shell.app_paths.as_ref().is_some_and(AppPaths::welcome_seen);
                    if !seen && shell.vault.is_some() {
                        shell.open_welcome(window, cx);
                    }
                });
            });
        }
        // The strip reveals the selected tab on a click; a resize is not a click, so
        // a narrower window would hide the tab you are in.
        let window_path = shell
            .zoom_path
            .as_ref()
            .map(|path| path.with_file_name("window"));
        cx.observe_window_bounds(window, move |this, window, cx| {
            // shortcut: one small state write per resize or move event, debounce if a
            // slow state directory makes it visible.
            if let Some(path) = &window_path
                && let Err(error) =
                    app_core::fs::write(path, crate::window_text(window.window_bounds()))
            {
                tracing::warn!(%error, path = %path.display(), "could not save the window size");
            }
            if let Some(index) = this.selected {
                this.tab_scroll.scroll_to_item(index);
                cx.notify();
            }
        })
        .detach();
        shell
    }

    /// Watch the open vault and reload when files change outside the app. Replacing
    /// `self.watch` drops the old watcher, which closes its channel and ends the loop.
    fn start_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.watch = None;
        self.watch_id += 1;
        let id = self.watch_id;
        let (Some(view), Some(index_path)) = (&self.vault, &self.index_path) else {
            return;
        };
        let (vault, index_path) = (view.vault.clone(), index_path.clone());
        // The test scheduler rejects a task woken from another thread, which is what the
        // watcher's thread does. The reload is tested through `external_change` and the
        // channel through `wake`'s own test.
        if cfg!(test) {
            return;
        }
        let (changed, wake) = crate::wake::channel();
        cx.spawn_in(window, async move |this, cx| {
            // Arming walks every folder and opens the index: about 100 ms on a
            // 5,000-note vault, so it stays off the first frame.
            let started = cx
                .background_spawn(async move {
                    app_runtime::VaultWatcher::start_notify(&vault, &index_path, move || {
                        changed.send();
                    })
                })
                .await;
            let watcher = match started {
                Ok(watcher) => watcher,
                Err(error) => {
                    tracing::warn!(%error, "not watching the vault; use reload to refresh");
                    return;
                }
            };
            let current = this.update(cx, |shell, _| {
                (shell.watch_id == id).then(|| shell.watch = Some(watcher))
            });
            if !matches!(current, Ok(Some(()))) {
                return;
            }
            // Sleeps until the watcher reports a change; dropping the watcher ends it.
            while wake.recv().await {
                // Let a burst of events land, then reload once for all of them.
                cx.background_executor().timer(WATCH_POLL).await;
                wake.clear();
                let ok = this.update_in(cx, |shell, window, cx| {
                    shell.external_change(window, cx);
                });
                if ok.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    /// Show an action result as the window's one toast. A confirmation schedules
    /// its own dismissal; a refusal stays until the next action clears it.
    fn show_notice(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let dismisses = notice.tone == NoticeTone::Info;
        self.notes_notice = Some(notice);
        self.notice_seq = self.notice_seq.wrapping_add(1);
        if !dismisses {
            return;
        }
        let seq = self.notice_seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_DURATION).await;
            this.update(cx, |this, cx| {
                if this.notice_seq == seq {
                    this.notes_notice = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn vault_root(&self) -> Option<&Path> {
        self.vault.as_ref().map(|view| view.vault.root())
    }

    /// The main pane's note: the selected note, or the one kept behind a selected view.
    fn main_active_tab(&self) -> Option<&NoteView> {
        self.note(self.active?)
    }

    /// Persist open tabs, the selected tab and folded folders in the vault's
    /// `.ksic/workspace.json`. The atomic write (with its fsyncs) runs in the
    /// background; rapid changes coalesce into one latest pending write.
    fn save_workspace(&self, cx: &mut Context<Self>) {
        // shortcut: torn-off windows share workspace.json but only the original
        // window writes it; upgrade when multi-window restore lands.
        if !self.owns_workspace {
            return;
        }
        let Some(view) = self.vault.as_ref() else {
            return;
        };
        let split = self.split.and_then(|split| {
            let tab = self.tabs.get(split.tab)?.entry()?;
            Some(SplitEntry {
                tab,
                side: split.side,
            })
        });
        let workspace = Workspace {
            tabs: self.tabs.iter().filter_map(Tab::entry).collect(),
            active: self
                .selected
                .and_then(|index| self.tabs.get(index))
                .and_then(Tab::entry),
            split,
            collapsed: self.collapsed.clone(),
        };
        // shortcut: a write still queued when the process exits is dropped; the
        // last complete workspace.json stays valid (disposable state, D-0048).
        *self.workspace_pending.borrow_mut() = Some((view.vault.root().to_path_buf(), workspace));
        if self.workspace_saving.get() {
            return;
        }
        self.workspace_saving.set(true);
        cx.spawn(async move |this, cx| {
            loop {
                let next = this
                    .update(cx, |this, _| this.workspace_pending.borrow_mut().take())
                    .ok()
                    .flatten();
                let Some((root, workspace)) = next else {
                    let _ = this.update(cx, |this, _| this.workspace_saving.set(false));
                    break;
                };
                let result = cx
                    .background_spawn(async move { workspace.save(&root) })
                    .await;
                if let Err(error) = result {
                    tracing::warn!(%error, "could not save workspace state");
                }
            }
        })
        .detach();
    }

    fn active_tab_mut(&mut self) -> Option<&mut NoteView> {
        let index = self.focused_active_index()?;
        self.note_mut(index)
    }

    fn tab_for_editor(&mut self, editor: &Entity<EditorState>) -> Option<&mut NoteView> {
        self.notes_mut().find(|tab| {
            matches!(
                &tab.body,
                NoteBody::Loaded { editor: tab_editor, .. }
                    if tab_editor.entity_id() == editor.entity_id()
            )
        })
    }

    /// A user edit landed in the buffer: settle dirty and words at once so a
    /// close or tab switch in the same turn still sees the unsaved bytes.
    fn note_changed(&mut self, editor: &Entity<EditorState>, cx: &App) {
        if let Some(note) = self.tab_for_editor(editor) {
            note.reveal_caret = true;
            if let NoteBody::Loaded { saved, editor, .. } = &note.body {
                let editor = editor.read(cx);
                let text = editor.text();
                note.dirty = !saved.matches(text);
                note.words = WordCount::new(text);
                // The next frame's `refresh_word_counts` would redo both scans for this edit.
                let (len, head) = saved.key();
                note.counted = Some((editor.content_generation(), len, head));
            }
        }
    }

    /// An edit or caret move asks the next frame to scroll the caret into view.
    fn note_caret_moved(&mut self, editor: &Entity<EditorState>) {
        if let Some(note) = self.tab_for_editor(editor) {
            note.reveal_caret = true;
        }
    }

    /// Settle the active tab's buffer: dirty, word and character counts for this frame.
    ///
    /// The scans (compare with the saved text, word and char counts) run only when the
    /// editor's content generation or the saved text changed; an idle frame costs nothing.
    /// Before, they ran every painted frame: about 1.6 ms for a 1 MB note.
    fn refresh_word_counts(&mut self, cx: &App) {
        let Some(note) = self.active_tab_mut() else {
            return;
        };
        let NoteBody::Loaded { saved, editor, .. } = &note.body else {
            return;
        };
        let editor = editor.read(cx);
        let (len, head) = saved.key();
        let key = (editor.content_generation(), len, head);
        if note.counted == Some(key) {
            return;
        }
        let text = editor.text();
        note.dirty = !saved.matches(text);
        note.words = WordCount::new(text);
        note.counted = Some(key);
    }

    /// Point the sidebar highlight at the focused note, when it is listed.
    fn sync_selection(&mut self) {
        let Some(path) = self.active_tab().map(|tab| tab.path.clone()) else {
            return;
        };
        if let Some(vault) = &mut self.vault {
            // `notes` is sorted, so search it instead of scanning on every tab move.
            vault.selected = vault
                .notes
                .binary_search_by(|note| note.as_str().cmp(&path))
                .ok();
        }
    }
}

pub(super) fn open_vault(path: &Path) -> Result<OpenedVault, String> {
    let vault = Vault::open(path).map_err(|error| error.to_string())?;
    let name = vault
        .root()
        .file_name()
        .and_then(|name| name.to_str())
        .map_or_else(|| vault.root().display().to_string(), str::to_owned);
    let entries = vault.list_entries().map_err(|error| error.to_string())?;
    Ok(OpenedVault {
        vault,
        name,
        notes: entries.notes,
        drawings: entries.drawings,
        files: entries.files,
        folders: entries.folders,
    })
}

/// The tabs a saved workspace reopens, with the selected tab and the note you are in.
#[derive(Default)]
struct Restored {
    tabs: Vec<Tab>,
    selected: Option<usize>,
    active: Option<usize>,
    split: Option<SplitPane>,
}

/// Reopen the saved tabs in order, skipping notes that are gone, repeated entries
/// and view kinds this build does not know; no saved tabs means none, which lets a
/// vault switch start clean.
fn restore_tabs(
    view: &VaultView,
    workspace: &Workspace,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Restored {
    let mut entries: Vec<&TabEntry> = Vec::new();
    for entry in &workspace.tabs {
        let keep = match entry {
            TabEntry::Note(path) => view.notes.binary_search(path).is_ok(),
            TabEntry::View(ViewEntry::Unknown) => false,
            TabEntry::View(ViewEntry::Drawing { path }) => {
                view.drawings.binary_search(path).is_ok()
            }
            TabEntry::View(ViewEntry::File { path }) => view.files.binary_search(path).is_ok(),
            TabEntry::View(_) => true,
        };
        if keep && !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    let split_index = workspace.split.as_ref().and_then(|split| {
        entries
            .iter()
            .position(|entry| **entry == split.tab)
            .map(|index| {
                (
                    index,
                    workspace
                        .split
                        .as_ref()
                        .map_or(SplitSide::Right, |split| split.side),
                )
            })
    });
    let selected = workspace
        .active
        .as_ref()
        .and_then(|active| entries.iter().position(|entry| *entry == active))
        .filter(|index| split_index.is_none_or(|(split, _)| *index != split))
        .or_else(|| {
            entries
                .iter()
                .enumerate()
                .position(|(index, _)| split_index.is_none_or(|(split, _)| index != split))
        });
    // shortcut: restored tabs read on the UI thread like the startup note; upgrade
    // if a large workspace of big notes makes startup visible.
    let tabs: Vec<Tab> = entries
        .into_iter()
        .filter_map(|entry| tab_from_entry(entry, view, window, cx))
        .collect();
    // The note you are in is the selected note, else the last note before it, else
    // the first note: a restored view has no remembered note to sit on.
    let active = selected
        .filter(|&index| matches!(tabs[index], Tab::Note(_)))
        .or_else(|| {
            let from = selected.unwrap_or(0);
            tabs[..from]
                .iter()
                .enumerate()
                .rev()
                .find_map(|(index, tab)| {
                    (matches!(tab, Tab::Note(_))
                        && split_index.is_none_or(|(split, _)| index != split))
                    .then_some(index)
                })
                .or_else(|| {
                    tabs.iter().enumerate().find_map(|(index, tab)| {
                        (matches!(tab, Tab::Note(_))
                            && split_index.is_none_or(|(split, _)| index != split))
                        .then_some(index)
                    })
                })
        });
    let split = split_index.map(|(tab, side)| SplitPane { tab, side });
    Restored {
        tabs,
        selected,
        active,
        split,
    }
}

/// Rebuild one tab from its saved entry, if its file is still in the vault.
fn tab_from_entry(
    entry: &TabEntry,
    view: &VaultView,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Option<Tab> {
    Some(match entry {
        TabEntry::Note(path) => Tab::Note(NoteView::new(
            path.clone(),
            view.vault.read_note(path),
            window,
            cx,
        )),
        TabEntry::View(ViewEntry::Calendar) => {
            Tab::Calendar(CalendarView::new(jiff::ZonedDateTime::now().date()))
        }
        TabEntry::View(ViewEntry::Home) => Tab::Home,
        TabEntry::View(ViewEntry::Garden) => Tab::Garden(GardenView::default()),
        TabEntry::View(ViewEntry::Drawing { path }) => {
            Tab::Drawing(DrawingTab::read(path.clone(), &view.vault))
        }
        TabEntry::View(ViewEntry::File { path }) => Tab::File(path.clone()),
        TabEntry::View(ViewEntry::Unknown) => return None,
    })
}

/// A fresh window's one initial entry tab, selected.
fn restore_one(
    entry: &TabEntry,
    view: &VaultView,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Restored {
    let Some(tab) = tab_from_entry(entry, view, window, cx) else {
        return Restored::default();
    };
    let is_note = matches!(tab, Tab::Note(_));
    Restored {
        tabs: vec![tab],
        selected: Some(0),
        active: is_note.then_some(0),
        split: None,
    }
}

/// What a vault with nothing to restore opens: Home, the empty-state tab (D-0045).
fn opening_tabs(view: &VaultView, window: &mut Window, cx: &mut Context<Shell>) -> Restored {
    // Most shell tests predate Home and start on the first note; they set this
    // switch, the app never does.
    #[cfg(test)]
    if START_ON_FIRST_NOTE.with(std::cell::Cell::get) {
        return match view.notes.first() {
            Some(first) => Restored {
                tabs: vec![Tab::Note(NoteView::new(
                    first.clone(),
                    view.vault.read_note(first),
                    window,
                    cx,
                ))],
                selected: Some(0),
                active: Some(0),
                split: None,
            },
            None => Restored::default(),
        };
    }
    let _ = (view, window, cx);
    Restored::home()
}

impl Restored {
    /// Home alone, selected.
    fn home() -> Self {
        Self {
            tabs: vec![Tab::Home],
            selected: Some(0),
            active: None,
            split: None,
        }
    }
}

#[cfg(test)]
thread_local! {
    static START_ON_FIRST_NOTE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A freshly read vault: the handle plus the lists the tree renders.
pub(super) struct OpenedVault {
    vault: Vault,
    name: String,
    notes: Vec<String>,
    drawings: Vec<String>,
    files: Vec<String>,
    folders: Vec<String>,
}

mod background;
mod calendar;
mod commands;
mod content;
mod date_picker;
mod daylight;
mod dialogs;
pub(super) mod drawing;
mod drawing_tiles;
mod editor;
mod find;
pub(crate) mod format;
mod garden;
mod home;
mod images;
mod item_row;
mod layout;
mod link_complete;
mod math;
mod math_form;
mod math_palette;
mod math_tree;
mod motion;
mod palette;
mod panel;
mod panes;
mod pdf;
mod render;
mod rows;
mod sidebar;
mod split;
mod status_bar;
mod strip;
mod tabs;
#[cfg(test)]
mod tests;
mod themes;
mod top_bar;
mod tree;
mod vault;
mod welcome;

use date_picker::{DatePicker, DateTarget};
use dialogs::UnsavedPrompt;
use drawing::DrawingTab;
use format::*;
use garden::GardenView;
use item_row::*;
use layout::*;
use rows::*;
use split::attach_tab_drag;
use tree::*;
