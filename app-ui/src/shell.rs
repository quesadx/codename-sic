//! The application shell: sidebar, note list, content pane and status bar.
//!
//! Note bodies are read from the filesystem in the background so a large or slow
//! file never blocks the UI thread. Full-text search reads the persistent SQLite
//! index in the background; the notes themselves remain the source of truth.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use crate::calendar_view::{self, CALENDAR_DIR, CalendarData};
use app_calendar::{
    CalendarFile, CalendarStore, EventFields, EventTime, StoreError, StoredCalendar, export_file,
    import_file,
};
use app_core::index::{Index, Resolver, SearchHit, TaskQuery, TaskRecord};
use app_core::task::TaskStatus;
use app_core::vault::{NoteContent, Vault, VaultError};
use app_git::{
    FollowUp, FollowUpState, Forge, GitHubForge, LinkState, RepoSnapshot, parse_follow_up,
};
use app_projects::{self, Project, ProjectList, ProjectRecord};
use app_runtime::Keymap;
use app_sync::secrets::{self, SecretKind};
use gpui_kit::base::{HandleEdge, InteractiveElementExt as _, Selectable, resize_handle};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme, Icon, IconName, IndexPath, Sizable, status_bar::StatusBar};
use gpui_kit::{
    Action, AnyElement, App, AppContext, Axis, ClickEvent, Context, DragMoveEvent, Entity,
    FocusHandle, Focusable, Hsla, IntoElement, KeyBinding, KeyDownEvent, Keystroke, ParentElement,
    Render, Role, ScrollHandle, Styled, Subscription, TestSupportExt, Window, div, prelude::*, px,
    relative, rems,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

gpui_kit::actions!(palette, [DismissPalette, OpenCommands, OpenNotes, Quit]);
gpui_kit::actions!(search, [OpenSearch]);
gpui_kit::actions!(vault, [ReloadNotes]);
gpui_kit::actions!(view, [ShowNotes, ZoomIn, ZoomOut, ZoomReset]);
gpui_kit::actions!(
    note,
    [NewNote, SaveNote, TogglePreview, OpenLink, OpenInNewTab]
);
gpui_kit::actions!(tasks, [ToggleTasks, ToggleAgenda, QuickCapture]);
gpui_kit::actions!(projects, [ToggleProjects]);
gpui_kit::actions!(followups, [RefreshFollowUps]);
gpui_kit::actions!(calendar, [ToggleCalendar]);

/// Shown when a task toggle would race an unsaved buffer in its note.
const UNSAVED_TASK_TOGGLE: &str = "Unsaved changes: save before toggling tasks.";
/// Shown when capture would race an unsaved buffer in the capture note.
const UNSAVED_CAPTURE: &str = "Unsaved changes: save before capturing.";
/// Shown when quitting would lose an unsaved buffer or event draft.
const UNSAVED_QUIT: &str = "Unsaved changes: save before quitting.";
const STALE_TASK: &str = "Task changed on disk; tasks refreshed.";
const STALE_CAPTURE: &str = "Inbox changed on disk; try again.";
const RAW_MODE: &str = "RAW · f5 preview";
const PREVIEW_MODE: &str = "PREVIEW · f5 edit";
/// Base sizes the zoom level multiplies; keep in step with `theme::init`.
const BASE_FONT_SIZE: f32 = 16.;
const BASE_MONO_SIZE: f32 = 14.;
/// Sidebar width in rem at first launch, and the bounds a drag clamps to.
const SIDEBAR_WIDTH: f32 = 15.5;
const SIDEBAR_MIN_WIDTH: f32 = 10.;
const SIDEBAR_MAX_WIDTH: f32 = 30.;

/// shortcut: one fixed capture note at the vault root, upgrade when settings gain a
/// configurable capture target or daily notes.
const CAPTURE_NOTE: &str = "Inbox.md";

/// Fixed command set; command registration is outside M2-008's scope.
const COMMANDS: [&str; 10] = [
    "Reload notes",
    "New note",
    "Open in new tab",
    "Search notes",
    "Capture task",
    "Show notes",
    "Toggle calendar",
    "Import ICS",
    "Export ICS",
    "Quit",
];

const CONFIGURABLE_ACTIONS: [&str; 13] = [
    "palette::OpenNotes",
    "palette::OpenCommands",
    "search::OpenSearch",
    "note::NewNote",
    "note::SaveNote",
    "note::OpenInNewTab",
    "tasks::ToggleTasks",
    "tasks::ToggleAgenda",
    "tasks::QuickCapture",
    "projects::ToggleProjects",
    "followups::RefreshFollowUps",
    "calendar::ToggleCalendar",
    "palette::Quit",
];

/// Wait before querying the index, so a fumbled keystroke does not run a search.
const SEARCH_DEBOUNCE: Duration = Duration::from_millis(120);

pub fn init(cx: &mut App, keymap: &Keymap) {
    let mut bindings = vec![
        KeyBinding::new("f5", TogglePreview, None),
        KeyBinding::new("ctrl-enter", OpenLink, None),
        KeyBinding::new("ctrl-shift-enter", OpenInNewTab, None),
        // Keyboard layouts put "+" behind shift on the same key as "="; keep
        // both spellings so the usual ctrl-+ works without a custom keymap.
        KeyBinding::new("ctrl-=", ZoomIn, None),
        KeyBinding::new("ctrl-+", ZoomIn, None),
        KeyBinding::new("ctrl-shift-=", ZoomIn, None),
        KeyBinding::new("ctrl--", ZoomOut, None),
        KeyBinding::new("ctrl-0", ZoomReset, None),
        // gpui-component clears a palette query before cancelling. Binding the
        // same context later makes Escape close our overlay on the first press.
        KeyBinding::new("escape", DismissPalette, Some("Command")),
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
        "tasks::ToggleTasks",
        "ctrl-t",
        ToggleTasks,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "tasks::ToggleAgenda",
        "ctrl-g",
        ToggleAgenda,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "tasks::QuickCapture",
        "ctrl-n",
        QuickCapture,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "projects::ToggleProjects",
        "ctrl-shift-b",
        ToggleProjects,
    ));
    bindings.extend(bind_action(
        cx,
        keymap,
        "followups::RefreshFollowUps",
        "ctrl-shift-r",
        RefreshFollowUps,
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
    vault: Option<VaultView>,
    error: Option<String>,
    /// File, View or Settings menu open under the top bar.
    open_menu: Option<TopMenu>,
    /// Open note tabs in strip order; each keeps its own editor and mode.
    tabs: Vec<NoteView>,
    active: Option<usize>,
    /// A dirty active tab waiting on Save / Discard / Cancel before a replace.
    pending_replace: Option<PendingReplace>,
    tab_scroll: ScrollHandle,
    /// Monotonic tab-read generation; a late result can never match a new tab.
    load_seq: u64,
    palette: Option<Palette>,
    pane: SidebarPane,
    tasks: TaskList,
    task_selected: usize,
    /// Inline task-pane error or refusal, cleared on the next successful toggle.
    task_message: Option<String>,
    /// Like `load_id`, but for the task query.
    task_load_id: u64,
    /// Capture error or refusal, shown under the prompt until the next attempt.
    capture_message: Option<String>,
    /// New-note prompt error, shown under the prompt until the next attempt.
    new_note_message: Option<String>,
    /// Import/export prompt error, shown under the prompt until the next attempt.
    ics_message: Option<String>,
    /// Calendar replaces the note content while open; the note view stays loaded.
    calendar: Option<CalendarView>,
    /// Event form over the calendar; None when closed.
    calendar_editor: Option<CalendarEditor>,
    /// Persistent index shared by search and backlinks.
    index_path: Option<PathBuf>,
    /// The index has been opened and rescanned for the current vault.
    index_ready: bool,
    /// A rescan is in flight; another request is ignored.
    index_rescanning: bool,
    /// Incremented per search query so a stale result cannot win.
    search_load_id: u64,
    /// Note path and query whose first match should get the caret after loading.
    pending_caret: Option<(String, String)>,
    /// Backlinks for the open note, shown in the Links pane.
    backlinks: BacklinkLoad,
    backlink_selected: usize,
    /// Like `load_id`, but for the backlink query.
    backlink_load_id: u64,
    /// Config directory, for the Settings menu's file links.
    config_dir: Option<PathBuf>,
    /// UI scale; every layout size and text size is relative to the rem size.
    zoom: f32,
    /// Where the zoom preference is kept; None in tests.
    zoom_path: Option<PathBuf>,
    /// Sidebar width in rem, changed by the edge handle.
    sidebar_width: f32,
    /// Where the sidebar width is kept; None in tests.
    sidebar_width_path: Option<PathBuf>,
    /// Project notes and load state for the Projects pane.
    projects: ProjectState,
    project_selected: usize,
    /// Path of the project whose dashboard is open; None shows the project list.
    project_open: Option<String>,
    /// Index into `tasks` for the dashboard's task selection.
    project_task_selected: usize,
    /// Like `load_id`, but for the project query.
    project_load_id: u64,
    /// Git snapshots for the open project's `repos:` entries.
    repo_load: RepoLoad,
    /// Project path the snapshots belong to.
    repo_project: Option<String>,
    /// List, board or timeline for the open project.
    project_view: ProjectView,
    /// Index into the project's milestones for the timeline selection.
    project_milestone_selected: usize,
    /// First month shown on the timeline.
    timeline_anchor: jiff::civil::Date,
    /// Resolved states for task `follow-up:` links, keyed by the raw URL.
    follow_ups: FollowUpLoad,
    /// Last refresh result or error, shown in the sidebar.
    follow_ups_message: Option<String>,
    /// Injectable forge for tests and future providers; GitHub when None.
    forge: Option<Arc<dyn Forge>>,
}

struct CalendarView {
    span: CalendarSpan,
    anchor: jiff::civil::Date,
    data: CalendarLoad,
    /// Editor-open or reload error, shown under the header until the next load.
    message: Option<String>,
    /// Last import/export result, kept across the reload that follows it.
    notice: Option<String>,
    /// Like `load_id`, but for the calendar reload.
    load_id: u64,
}

struct CalendarEditor {
    /// Existing resource; None while creating a new event.
    source: Option<StoredCalendar>,
    uid: String,
    title: Entity<InputState>,
    date: Entity<InputState>,
    time: Entity<InputState>,
    message: Option<String>,
    /// Kept so replacing the editor removes the input observers.
    _events: Vec<Subscription>,
}

impl CalendarView {
    fn new(anchor: jiff::civil::Date) -> Self {
        Self {
            span: CalendarSpan::Month,
            anchor,
            data: CalendarLoad::Loading,
            message: None,
            notice: None,
            load_id: 0,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopMenu {
    File,
    View,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarPane {
    Notes,
    Tasks,
    Agenda,
    Projects,
    Links,
}

impl SidebarPane {
    fn label(self) -> &'static str {
        match self {
            Self::Notes => "Notes",
            Self::Tasks => "Tasks",
            Self::Agenda => "Agenda",
            Self::Projects => "Projects",
            Self::Links => "Links",
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Notes => IconName::FileText,
            Self::Tasks => IconName::CircleCheck,
            Self::Agenda => IconName::Calendar,
            Self::Projects => IconName::Folder,
            Self::Links => IconName::ExternalLink,
        }
    }

    /// One line for the pane tooltip: what it holds, not what it is called.
    fn info(self) -> &'static str {
        match self {
            Self::Notes => "All notes in the vault",
            Self::Tasks => "Every task in the vault",
            Self::Agenda => "Open tasks by date",
            Self::Projects => "Milestones, repos and follow-ups",
            Self::Links => "Notes that link to this one",
        }
    }

    /// The binding that opens this pane, when one exists.
    fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::Notes | Self::Links => None,
            Self::Tasks => Some("ctrl-t"),
            Self::Agenda => Some("ctrl-g"),
            Self::Projects => Some("ctrl-shift-b"),
        }
    }

    /// One muted line naming the keys the pane itself owns.
    fn hint(self) -> &'static str {
        match self {
            Self::Notes => "enter open · ctrl-p switcher",
            Self::Tasks | Self::Agenda => "space toggle · enter open",
            Self::Projects => "enter open · esc notes",
            Self::Links => "enter open · esc notes",
        }
    }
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

#[derive(Debug)]
enum ProjectState {
    Loading,
    Loaded(ProjectList),
    Error(String),
}

#[derive(Debug)]
enum RepoLoad {
    Idle,
    Loading,
    Loaded(Vec<RepoView>),
}

#[derive(Clone, Debug)]
struct RepoView {
    /// Entry as written in the project note.
    declared: String,
    path: String,
    result: Result<RepoSnapshot, String>,
}

#[derive(Debug, Default)]
enum FollowUpLoad {
    #[default]
    Idle,
    Loading,
    Loaded(BTreeMap<String, FollowUpView>),
}

#[derive(Clone, Debug)]
struct FollowUpView {
    result: Result<FollowUpState, String>,
}

impl FollowUpLoad {
    /// Short label appended to a task row, when a state is known for `raw`.
    fn state(&self, raw: Option<&str>) -> Option<String> {
        let raw = raw?;
        let FollowUpLoad::Loaded(states) = self else {
            return None;
        };
        Some(match &states.get(raw)?.result {
            Ok(state) => format!("follow-up {}", state.state.as_str()),
            Err(_) => "follow-up error".to_owned(),
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ProjectView {
    #[default]
    List,
    Board,
    Timeline,
}

#[derive(Debug)]
enum TaskList {
    Loading,
    Loaded(Vec<TaskRecord>),
    Error(String),
}

struct VaultView {
    vault: Vault,
    name: String,
    notes: Vec<String>,
    selected: Option<usize>,
}

impl VaultView {
    fn selected_path(&self) -> Option<&str> {
        self.notes.get(self.selected?).map(String::as_str)
    }
}

#[derive(Debug)]
struct NoteView {
    path: String,
    body: NoteBody,
    /// Kept so replacing the view removes the change observer.
    _editor_events: Option<Subscription>,
    /// Set when the on-disk bytes changed under us; save asks the user to choose.
    conflict: bool,
    /// Inline save/switch error, cleared on the next successful action.
    message: Option<String>,
    /// Raw editor or rendered Markdown, per tab.
    preview: bool,
    /// Keeps the reading scroll across mode and tab switches.
    preview_state: Entity<TextViewState>,
    /// Incremented per read so a stale result cannot populate this tab.
    load_id: u64,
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

impl NoteView {
    fn loading(path: String, cx: &mut Context<Shell>) -> Self {
        Self {
            path,
            body: NoteBody::Loading,
            _editor_events: None,
            conflict: false,
            message: None,
            preview: false,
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
        let (body, editor_events) = match result {
            Ok(content) => {
                let text = content.text.clone();
                let editor =
                    cx.new(|cx| TextareaState::new(window, cx).default_value(text.clone()));
                let events = cx.subscribe(&editor, |_, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        cx.notify();
                    }
                });
                self.preview_state
                    .update(cx, |state, cx| state.set_text(&text, cx));
                (NoteBody::Loaded { content, editor }, Some(events))
            }
            Err(error) => (NoteBody::Error(error.to_string()), None),
        };
        self.body = body;
        self._editor_events = editor_events;
        self.conflict = false;
        self.message = None;
    }

    fn is_dirty(&self, cx: &App) -> bool {
        match &self.body {
            NoteBody::Loaded { content, editor } => {
                editor.read(cx).value().as_str() != content.text
            }
            _ => false,
        }
    }

    /// Refresh the reading view from a newly loaded or externally written body.
    fn sync_preview(&self, text: &str, cx: &mut Context<Shell>) {
        self.preview_state
            .update(cx, |state, cx| state.set_text(preview_body(text), cx));
    }
}

#[derive(Clone, Debug)]
enum NoteBody {
    Loading,
    Loaded {
        content: NoteContent,
        editor: Entity<TextareaState>,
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
    status: Option<String>,
    /// Give focus back to the editor when this palette closes; the shell when false.
    return_to_editor: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PaletteMode {
    Notes,
    Commands,
    Search,
    NewNote,
    Capture,
    ImportIcs,
    ExportIcs,
}

impl Shell {
    // The paths are independent state files; grouping them would hide that.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        vault: Option<PathBuf>,
        index_path: Option<PathBuf>,
        zoom_path: Option<PathBuf>,
        sidebar_width_path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let zoom = zoom_path.as_deref().map(load_zoom).unwrap_or(1.0);
        let sidebar_width = sidebar_width_path
            .as_deref()
            .map(load_sidebar_width)
            .unwrap_or(SIDEBAR_WIDTH);
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = px(BASE_MONO_SIZE * zoom);
        });
        window.set_rem_size(px(BASE_FONT_SIZE * zoom));

        let (vault, error) = match vault.map(|path| open_vault(&path)) {
            None => (None, None),
            Some(Ok((vault, name, notes))) => {
                let selected = (!notes.is_empty()).then_some(0);
                (
                    Some(VaultView {
                        vault,
                        name,
                        notes,
                        selected,
                    }),
                    None,
                )
            }
            Some(Err(error)) => (None, Some(error)),
        };
        let tab = vault.as_ref().and_then(|view| {
            let path = view.selected_path()?.to_owned();
            Some(NoteView::new(
                path.clone(),
                view.vault.read_note(&path),
                window,
                cx,
            ))
        });
        let active = tab.is_some().then_some(0);
        let tabs = tab.into_iter().collect();
        Self {
            focus,
            vault,
            error,
            open_menu: None,
            tabs,
            active,
            pending_replace: None,
            tab_scroll: ScrollHandle::new(),
            load_seq: 0,
            palette: None,
            pane: SidebarPane::Notes,
            tasks: TaskList::Loading,
            task_selected: 0,
            task_message: None,
            task_load_id: 0,
            capture_message: None,
            new_note_message: None,
            ics_message: None,
            calendar: None,
            calendar_editor: None,
            index_path,
            index_ready: false,
            index_rescanning: false,
            search_load_id: 0,
            pending_caret: None,
            backlinks: BacklinkLoad::Loaded(Vec::new()),
            backlink_selected: 0,
            backlink_load_id: 0,
            config_dir: app_runtime::AppPaths::resolve()
                .ok()
                .map(|paths| paths.config_dir().to_path_buf()),
            zoom,
            zoom_path,
            sidebar_width,
            sidebar_width_path,
            projects: ProjectState::Loading,
            project_selected: 0,
            project_open: None,
            project_task_selected: 0,
            project_load_id: 0,
            repo_load: RepoLoad::Idle,
            repo_project: None,
            project_view: ProjectView::List,
            project_milestone_selected: 0,
            timeline_anchor: jiff::ZonedDateTime::now().date().first_of_month(),
            follow_ups: FollowUpLoad::Idle,
            follow_ups_message: None,
            forge: None,
        }
    }

    fn active_tab(&self) -> Option<&NoteView> {
        self.tabs.get(self.active?)
    }

    fn active_tab_mut(&mut self) -> Option<&mut NoteView> {
        self.tabs.get_mut(self.active?)
    }

    fn tab_index(&self, path: &str) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.path == path)
    }

    /// A dashboard replaces the note content while a tab stays active.
    fn is_dashboard_open(&self) -> bool {
        self.calendar.is_some()
            || (self.pane == SidebarPane::Projects && self.project_open.is_some())
    }

    /// Point the sidebar highlight at the active tab, when its note is listed.
    fn sync_selection(&mut self) {
        let Some(path) = self.active_tab().map(|tab| tab.path.clone()) else {
            return;
        };
        if let Some(vault) = &mut self.vault {
            vault.selected = vault.notes.iter().position(|note| note == &path);
        }
    }

    /// Read a tab's file without blocking the UI thread; a stale result is ignored.
    fn start_load(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        self.load_seq = self.load_seq.wrapping_add(1);
        let load_id = self.load_seq;
        let tab = &mut self.tabs[index];
        tab.load_id = load_id;
        tab.body = NoteBody::Loading;
        tab.conflict = false;
        tab.message = None;
        cx.spawn_in(window, async move |this, cx| {
            let read_path = path.clone();
            let result = cx
                .background_spawn(async move { vault.read_note(&read_path) })
                .await;
            let _ = this.update_in(cx, |shell, window, cx| {
                let Some(tab) = shell.tabs.get_mut(index) else {
                    return;
                };
                if tab.load_id != load_id || tab.path != path {
                    return;
                }
                tab.set_loaded(result, window, cx);
                if shell.active == Some(index) {
                    shell.focus_active_note(window, cx);
                }
                shell.apply_pending_caret(window, cx);
                shell.refresh_links_if_visible(window, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Put a pending search caret in the active tab once its note is loaded.
    fn apply_pending_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((path, query)) = self.pending_caret.clone() else {
            return false;
        };
        let offset = {
            let Some(tab) = self.active_tab() else {
                self.pending_caret = None;
                return false;
            };
            if tab.path != path {
                return false;
            }
            match &tab.body {
                NoteBody::Loaded { content, .. } => match_offset(&content.text, &query),
                // The caret waits for this note's background read to finish.
                NoteBody::Loading => return false,
                NoteBody::Error(_) => None,
            }
        };
        let Some(offset) = offset else {
            self.pending_caret = None;
            return false;
        };
        let Some(NoteView {
            body: NoteBody::Loaded { editor, .. },
            ..
        }) = self.active_tab()
        else {
            return false;
        };
        editor.update(cx, |state, cx| state.set_selected_range(offset..offset, cx));
        self.pending_caret = None;
        self.focus_active_note(window, cx);
        true
    }

    /// Activate a tab and leave the calendar or project dashboard.
    fn activate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.tabs.get(index).is_none() {
            return;
        }
        self.active = Some(index);
        self.pending_replace = None;
        let stale_caret = self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending != &self.tabs[index].path);
        if stale_caret {
            self.pending_caret = None;
        }
        self.tab_scroll.scroll_to_item(index);
        self.calendar = None;
        self.project_open = None;
        self.clear_repos();
        self.pane = SidebarPane::Notes;
        self.sync_selection();
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// Open a note in the active tab or a new one, never duplicating a path.
    ///
    /// Returns false when a dirty active tab needs the replace prompt first, or when
    /// the calendar event editor owns the window.
    fn open_note(
        &mut self,
        path: String,
        mode: OpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return false;
        }
        // A prompt for a previous target is stale; a caret for another note would
        // land in whatever opens next.
        self.pending_replace = None;
        if self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending != &path)
        {
            self.pending_caret = None;
        }
        if let Some(index) = self.tab_index(&path) {
            self.activate_tab(index, window, cx);
            return true;
        }
        self.calendar = None;
        self.project_open = None;
        self.clear_repos();
        self.pane = SidebarPane::Notes;
        let index = match mode {
            OpenMode::Replace => match self.active {
                Some(index) if self.tabs.get(index).is_some_and(|tab| tab.is_dirty(cx)) => {
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.message = None;
                    }
                    self.pending_replace = Some(PendingReplace {
                        tab: index,
                        target: path,
                    });
                    cx.notify();
                    return false;
                }
                Some(index) => {
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.path = path;
                    }
                    index
                }
                None => {
                    self.tabs.push(NoteView::loading(path, cx));
                    self.tabs.len() - 1
                }
            },
            OpenMode::NewTab => {
                self.tabs.push(NoteView::loading(path, cx));
                self.tabs.len() - 1
            }
        };
        self.active = Some(index);
        self.tab_scroll.scroll_to_item(index);
        self.sync_selection();
        self.start_load(index, window, cx);
        true
    }

    /// Close a tab; a dirty tab is refused until M8-002 adds the close prompt.
    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let path = tab.path.clone();
        if tab.is_dirty(cx) {
            self.show_tab_message(index, "Unsaved changes: save before closing.", window, cx);
            return;
        }
        let closed_active = self.active == Some(index);
        self.pending_replace = None;
        if self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending == &path)
        {
            self.pending_caret = None;
        }
        self.tabs.remove(index);
        if let Some(active) = self.active {
            self.active = if index < active {
                Some(active - 1)
            } else if index == active {
                (index < self.tabs.len())
                    .then_some(index)
                    .or_else(|| index.checked_sub(1))
            } else {
                Some(active)
            };
        }
        if let Some(active) = self.active {
            self.tab_scroll.scroll_to_item(active);
        }
        self.sync_selection();
        if closed_active {
            self.focus_active_note(window, cx);
        }
        cx.notify();
    }

    /// Reveal a tab and put a message in its inline banner, leaving any dashboard.
    fn show_tab_message(
        &mut self,
        index: usize,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activate_tab(index, window, cx);
        self.pending_replace = None;
        self.pending_caret = None;
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.message = Some(message.to_owned());
        }
        cx.notify();
    }

    /// Sync a tab with bytes written outside its editor, without dirtying it.
    fn apply_tab_text(
        &mut self,
        path: &str,
        content: NoteContent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = content.text.clone();
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.path == path) else {
            return;
        };
        if let NoteBody::Loaded {
            content: loaded,
            editor,
        } = &mut tab.body
        {
            editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
            loaded.text.clone_from(&content.text);
            loaded.hash = content.hash;
        }
        tab.sync_preview(&text, cx);
    }

    /// Index of a tab with unsaved text for `path`, active or not.
    fn dirty_tab(&self, path: &str, cx: &App) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.path == path && tab.is_dirty(cx))
    }

    fn save_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_replace.take() else {
            return;
        };
        self.active = Some(pending.tab);
        if !self.try_save_active(window, cx) {
            // The target never opened, so a search caret for it is stale.
            self.pending_caret = None;
            self.focus_active_note(window, cx);
            cx.notify();
            return;
        }
        if let Some(tab) = self.tabs.get_mut(pending.tab) {
            tab.path = pending.target;
        }
        self.sync_selection();
        self.start_load(pending.tab, window, cx);
        self.refresh_tasks_if_visible(window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    fn discard_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_replace.take() else {
            return;
        };
        self.active = Some(pending.tab);
        if let Some(tab) = self.tabs.get_mut(pending.tab) {
            tab.path = pending.target;
        }
        self.sync_selection();
        self.start_load(pending.tab, window, cx);
    }

    fn cancel_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_replace = None;
        self.pending_caret = None;
        self.sync_selection();
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// Build a throwaway index off the UI thread and query every task.
    ///
    /// The shared on-disk index is a CLI concern for now; the view only needs a
    /// consistent read of the current vault.
    // shortcut: full in-memory rebuild per pane open, upgrade when a vault read is
    // slow enough to notice or live task updates are needed; then share the persistent
    // index and watcher with app-runtime.
    fn load_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.task_load_id = self.task_load_id.wrapping_add(1);
        let load_id = self.task_load_id;
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.tasks = TaskList::Loaded(Vec::new());
            cx.notify();
            return;
        };
        self.tasks = TaskList::Loading;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let mut index = Index::open_in_memory()?;
                    index.rebuild(&vault)?;
                    index.tasks(&TaskQuery::default())
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.task_load_id != load_id {
                    return;
                }
                shell.tasks = match result {
                    Ok(mut tasks) => {
                        sort_tasks(&mut tasks);
                        TaskList::Loaded(tasks)
                    }
                    Err(error) => TaskList::Error(error.to_string()),
                };
                shell.clamp_task_selection();
                shell.clamp_project_task_selection();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Build the index off the UI thread and load project notes.
    ///
    /// The dashboard reuses the task list from `load_tasks`, so both are requested
    /// together when the pane opens.
    fn load_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.project_load_id = self.project_load_id.wrapping_add(1);
        let load_id = self.project_load_id;
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.projects = ProjectState::Loaded(ProjectList::default());
            cx.notify();
            return;
        };
        self.projects = ProjectState::Loading;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let mut index = Index::open_in_memory().map_err(|error| error.to_string())?;
                    index.rebuild(&vault).map_err(|error| error.to_string())?;
                    app_projects::load(&vault, &index).map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.project_load_id != load_id {
                    return;
                }
                shell.projects = match result {
                    Ok(mut list) => {
                        sort_projects(&mut list.projects);
                        ProjectState::Loaded(list)
                    }
                    Err(error) => ProjectState::Error(error),
                };
                shell.clamp_project_state();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Read git facts for the open project's `repos:` entries off the UI thread.
    fn load_repos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.open_project_record() else {
            self.repo_load = RepoLoad::Idle;
            self.repo_project = None;
            return;
        };
        let project_path = project.path.clone();
        let declared = project.project.repos.clone();
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            self.repo_load = RepoLoad::Idle;
            self.repo_project = None;
            return;
        };

        self.repo_project = Some(project_path.clone());
        self.repo_load = RepoLoad::Loading;
        cx.spawn_in(window, async move |this, cx| {
            let views = cx
                .background_spawn(async move {
                    declared
                        .into_iter()
                        .filter_map(|declared| {
                            let path = app_projects::repo_path(&root, &declared)?;
                            let result =
                                app_git::snapshot(&path, 5).map_err(|error| error.to_string());
                            Some(RepoView {
                                declared,
                                path: path.to_string_lossy().into_owned(),
                                result,
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.repo_project.as_deref() != Some(project_path.as_str()) {
                    return;
                }
                shell.repo_load = RepoLoad::Loaded(views);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn clear_repos(&mut self) {
        self.repo_load = RepoLoad::Idle;
        self.repo_project = None;
    }

    /// ctrl-shift-r: resolve every `follow-up:` link, show states and complete closed
    /// tasks in their notes.
    fn refresh_follow_ups(
        &mut self,
        _: &RefreshFollowUps,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || matches!(self.follow_ups, FollowUpLoad::Loading) {
            return;
        }
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let forge = match self.forge.clone() {
            Some(forge) => forge,
            None => {
                let token = match secrets::resolve(SecretKind::GitHub) {
                    Ok(token) => token,
                    Err(error) => {
                        let message = error.to_string();
                        self.follow_ups = FollowUpLoad::Idle;
                        self.follow_ups_message = Some(message);
                        cx.notify();
                        return;
                    }
                };
                match GitHubForge::new(token.as_ref().map(|secret| secret.expose())) {
                    Ok(forge) => Arc::new(forge),
                    Err(error) => {
                        let message = error.to_string();
                        self.follow_ups = FollowUpLoad::Idle;
                        self.follow_ups_message = Some(message);
                        cx.notify();
                        return;
                    }
                }
            }
        };

        self.follow_ups = FollowUpLoad::Loading;
        self.follow_ups_message = None;
        cx.spawn_in(window, async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let mut index = Index::open_in_memory()?;
                    index.rebuild(&vault)?;
                    let mut tasks = index.tasks(&TaskQuery::default())?;
                    sort_tasks(&mut tasks);

                    let mut links: Vec<FollowUp> = Vec::new();
                    let mut skipped = 0usize;
                    for task in &tasks {
                        let Some(raw) = task.follow_up.as_deref() else {
                            continue;
                        };
                        match parse_follow_up(raw) {
                            Ok(link) => {
                                if !links.contains(&link) {
                                    links.push(link);
                                }
                            }
                            Err(_) => skipped += 1,
                        }
                    }

                    let mut results: BTreeMap<FollowUp, Result<FollowUpState, String>> =
                        BTreeMap::new();
                    for link in &links {
                        results.insert(
                            link.clone(),
                            forge.resolve(link).map_err(|error| error.to_string()),
                        );
                    }

                    let mut states = BTreeMap::new();
                    for task in &tasks {
                        let Some(raw) = task.follow_up.as_deref() else {
                            continue;
                        };
                        if let Ok(link) = parse_follow_up(raw)
                            && let Some(result) = results.get(&link)
                        {
                            states.insert(
                                raw.to_owned(),
                                FollowUpView {
                                    result: result.clone(),
                                },
                            );
                        }
                    }
                    Ok::<_, app_core::index::IndexError>((tasks, states, skipped))
                })
                .await;

            let _ = this.update_in(cx, |shell, window, cx| {
                match outcome {
                    Ok((tasks, states, skipped)) => {
                        let resolved = states.values().filter(|view| view.result.is_ok()).count();
                        let failed = states.values().filter(|view| view.result.is_err()).count();
                        let first_error = states
                            .values()
                            .find_map(|view| view.result.as_ref().err().cloned());
                        shell.follow_ups = FollowUpLoad::Loaded(states);
                        shell.tasks = TaskList::Loaded(tasks);
                        shell.clamp_task_selection();
                        let (completed, failures) = shell.complete_follow_ups(window, cx);
                        let mut message = format!(
                            "{} resolved · {} completed",
                            count_label(resolved, "follow-up"),
                            count_label(completed, "task")
                        );
                        if skipped > 0 {
                            message.push_str(&format!(
                                " · {} unsupported",
                                count_label(skipped, "link")
                            ));
                        }
                        if failed > 0 {
                            message.push_str(&format!(" · {} failed", count_label(failed, "link")));
                        }
                        if let Some(error) = first_error.or_else(|| failures.first().cloned()) {
                            message.push_str(&format!(" · {error}"));
                        }
                        shell.follow_ups_message = Some(message);
                        match shell.pane {
                            SidebarPane::Tasks | SidebarPane::Agenda => {
                                shell.load_tasks(window, cx)
                            }
                            SidebarPane::Projects => {
                                shell.load_tasks(window, cx);
                                shell.load_projects(window, cx);
                            }
                            SidebarPane::Notes | SidebarPane::Links => {}
                        }
                    }
                    Err(error) => {
                        let message = error.to_string();
                        shell.follow_ups = FollowUpLoad::Idle;
                        shell.follow_ups_message = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Complete `todo` tasks whose follow-up is closed or merged.
    ///
    /// Each note is re-read, matching tasks by start offset and title; only the state
    /// byte changes and each note is written at most once.
    fn complete_follow_ups(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (usize, Vec<String>) {
        let FollowUpLoad::Loaded(states) = &self.follow_ups else {
            return (0, Vec::new());
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return (0, Vec::new());
        };
        let mut plan: BTreeMap<String, Vec<TaskRecord>> = BTreeMap::new();
        for task in tasks {
            if task.status != TaskStatus::Todo.as_str() {
                continue;
            }
            let Some(raw) = task.follow_up.as_deref() else {
                continue;
            };
            let Some(view) = states.get(raw) else {
                continue;
            };
            let Ok(state) = &view.result else {
                continue;
            };
            if !matches!(state.state, LinkState::Closed | LinkState::Merged) {
                continue;
            }
            plan.entry(task.path.clone())
                .or_default()
                .push(task.clone());
        }
        if plan.is_empty() {
            return (0, Vec::new());
        }
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return (0, Vec::new());
        };
        let mut completed = 0;
        let mut failures = Vec::new();
        for (path, targets) in plan {
            if self.dirty_tab(&path, cx).is_some() {
                failures.push(format!("{path}: unsaved changes"));
                continue;
            }
            let disk = match vault.read_note(&path) {
                Ok(content) => content,
                Err(error) => {
                    failures.push(format!("{path}: {error}"));
                    continue;
                }
            };
            let parsed = app_core::task::parse(&disk.text);
            let mut positions: Vec<usize> = targets
                .iter()
                .filter_map(|target| {
                    parsed
                        .iter()
                        .find(|task| {
                            task.range.start == target.start
                                && task.title == target.title
                                && task.status == TaskStatus::Todo
                        })
                        .map(|task| task.state_range.start)
                })
                .collect();
            positions.sort_unstable();
            positions.dedup();
            if positions.is_empty() {
                continue;
            }
            let Some(text) = apply_task_completions(&disk.text, &positions) else {
                failures.push(format!("{path}: task lines changed on disk"));
                continue;
            };
            match vault.write_note(&path, &text) {
                Ok(hash) => {
                    completed += positions.len();
                    let content = NoteContent { text, hash };
                    self.apply_tab_text(&path, content, window, cx);
                }
                Err(error) => failures.push(format!("{path}: {error}")),
            }
        }
        (completed, failures)
    }

    fn show_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Tasks;
        self.task_message = None;
        window.focus(&self.focus, cx);
        self.load_tasks(window, cx);
    }

    fn show_agenda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Agenda;
        self.task_message = None;
        window.focus(&self.focus, cx);
        self.load_tasks(window, cx);
    }

    fn show_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Projects;
        self.calendar = None;
        self.calendar_editor = None;
        window.focus(&self.focus, cx);
        self.load_projects(window, cx);
        self.load_tasks(window, cx);
    }

    fn show_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Notes;
        self.calendar = None;
        self.calendar_editor = None;
        self.focus_editor(window, cx);
        cx.notify();
    }

    fn show_notes_action(&mut self, _: &ShowNotes, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_none() {
            self.show_notes(window, cx);
        }
    }

    fn zoom_in(&mut self, _: &ZoomIn, window: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(self.zoom + 0.1, window, cx);
    }

    fn zoom_out(&mut self, _: &ZoomOut, window: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(self.zoom - 0.1, window, cx);
    }

    fn zoom_reset(&mut self, _: &ZoomReset, window: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(1.0, window, cx);
    }

    fn set_zoom(&mut self, zoom: f32, window: &mut Window, cx: &mut Context<Self>) {
        let zoom = clamp_zoom(zoom);
        if (zoom - self.zoom).abs() < 0.001 {
            return;
        }
        self.zoom = zoom;
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = px(BASE_MONO_SIZE * zoom);
        });
        window.set_rem_size(px(BASE_FONT_SIZE * zoom));
        window.refresh();
        if let Some(path) = &self.zoom_path
            && let Err(error) = std::fs::write(path, format!("{zoom:.2}\n"))
        {
            tracing::warn!(%error, path = %path.display(), "could not save zoom");
        }
        cx.notify();
    }

    /// Follow the pointer's window x; the sidebar starts at the left edge.
    fn resize_sidebar(
        &mut self,
        event: &DragMoveEvent<SidebarResize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rem = f32::from(window.rem_size());
        if rem <= 0. {
            return;
        }
        let x = f32::from(event.event.position.x) - f32::from(event.bounds.origin.x);
        self.set_sidebar_width(x / rem, cx);
    }

    fn set_sidebar_width(&mut self, width: f32, cx: &mut Context<Self>) {
        let width = clamp_sidebar_width(width);
        if (width - self.sidebar_width).abs() < 0.01 {
            return;
        }
        self.sidebar_width = width;
        // shortcut: one small state write per drag step; debounce if a slow
        // state directory makes it visible.
        if let Some(path) = &self.sidebar_width_path
            && let Err(error) = std::fs::write(path, format!("{width:.2}\n"))
        {
            tracing::warn!(%error, path = %path.display(), "could not save sidebar width");
        }
        cx.notify();
    }

    /// Show backlinks for the open note, rebuilding the index first if needed.
    fn show_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Links;
        window.focus(&self.focus, cx);
        if self.index_path.is_none() {
            self.backlinks =
                BacklinkLoad::Error("Links are unavailable: no index path.".to_owned());
            cx.notify();
            return;
        }
        self.backlinks = BacklinkLoad::Loading;
        self.rescan_index(window, cx);
    }

    /// Query the persistent index for notes linking to the open note.
    fn load_backlinks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.backlink_load_id = self.backlink_load_id.wrapping_add(1);
        let load_id = self.backlink_load_id;
        let Some(path) = self.active_tab().map(|tab| tab.path.clone()) else {
            self.backlinks = BacklinkLoad::Loaded(Vec::new());
            cx.notify();
            return;
        };
        let Some(index_path) = self.index_path.clone() else {
            self.backlinks =
                BacklinkLoad::Error("Links are unavailable: no index path.".to_owned());
            cx.notify();
            return;
        };

        self.backlinks = BacklinkLoad::Loading;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    Index::open(&index_path)
                        .and_then(|index| index.backlinks(&path))
                        .map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                shell.apply_backlinks(load_id, result, cx)
            });
        })
        .detach();
        cx.notify();
    }

    /// Apply one background backlink query, unless a newer one superseded it.
    fn apply_backlinks(
        &mut self,
        load_id: u64,
        result: Result<Vec<String>, String>,
        cx: &mut Context<Self>,
    ) {
        if self.backlink_load_id != load_id {
            return;
        }
        self.backlinks = match result {
            Ok(paths) => BacklinkLoad::Loaded(paths),
            Err(error) => BacklinkLoad::Error(error),
        };
        self.clamp_backlink_selection();
        cx.notify();
    }

    fn clamp_backlink_selection(&mut self) {
        let count = match &self.backlinks {
            BacklinkLoad::Loaded(paths) => paths.len(),
            _ => 0,
        };
        self.backlink_selected = self.backlink_selected.min(count.saturating_sub(1));
    }

    /// Re-query when the pane is visible; note changes do not alter the index.
    fn refresh_links_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == SidebarPane::Links && self.index_ready {
            self.load_backlinks(window, cx);
        }
    }

    /// Request an index refresh when the pane is visible, e.g. after a save.
    fn reindex_links_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == SidebarPane::Links {
            self.rescan_index(window, cx);
        }
    }

    fn move_backlink_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let BacklinkLoad::Loaded(paths) = &self.backlinks else {
            return;
        };
        let Some(last) = paths.len().checked_sub(1) else {
            return;
        };
        let next = match key {
            "up" => self.backlink_selected.saturating_sub(1),
            "down" => (self.backlink_selected + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        if next != self.backlink_selected {
            self.backlink_selected = next;
            cx.notify();
        }
    }

    /// Enter or click on a backlink row: open that note.
    fn open_backlink(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = (match &self.backlinks {
            BacklinkLoad::Loaded(paths) => paths.get(index).cloned(),
            _ => None,
        }) else {
            return;
        };
        let Some(note_index) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.iter().position(|note| note == &path))
        else {
            return;
        };
        self.pane = SidebarPane::Notes;
        self.select(note_index, window, cx);
        cx.notify();
    }

    /// ctrl-enter: open or create the `[[wikilink]]` under the caret.
    fn open_link(&mut self, _: &OpenLink, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_link(OpenMode::Replace, window, cx);
    }

    fn open_in_new_tab(&mut self, _: &OpenInNewTab, window: &mut Window, cx: &mut Context<Self>) {
        self.open_selected_in_new_tab(window, cx);
    }

    /// Ctrl-enter on the link under the caret, in the active mode.
    fn follow_link(&mut self, mode: OpenMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.active_tab().is_some_and(|tab| tab.preview) {
            return;
        }
        let Some(link) = self.link_under_caret(cx) else {
            self.set_active_message("No link under the cursor.".to_owned(), cx);
            return;
        };
        let Some(name) = link
            .target
            .split(['#', '^'])
            .next()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            self.set_active_message("Link has no note target.".to_owned(), cx);
            return;
        };

        let resolved = self.vault.as_ref().and_then(|vault| {
            Resolver::new(&vault.notes)
                .wikilink(&link.target)
                .map(str::to_owned)
        });
        let (path, created) = match resolved {
            Some(path) => (path, false),
            None => {
                let relative = if name.ends_with(".md") {
                    name.to_owned()
                } else {
                    format!("{name}.md")
                };
                let created =
                    self.vault
                        .as_mut()
                        .map(|view| match view.vault.create_note(&relative, "") {
                            Ok(_) | Err(VaultError::AlreadyExists(_)) => Ok(relative),
                            Err(error) => Err(error.to_string()),
                        });
                match created {
                    Some(Ok(path)) => (path, true),
                    Some(Err(message)) => {
                        self.set_active_message(message, cx);
                        return;
                    }
                    None => return,
                }
            }
        };
        // A created note is not in the remembered list yet.
        if let Some(vault) = &mut self.vault
            && !vault.notes.iter().any(|note| note == &path)
        {
            vault.notes.push(path.clone());
            vault.notes.sort();
        }
        let mode = if created { OpenMode::NewTab } else { mode };
        self.open_note(path, mode, window, cx);
    }

    fn set_active_message(&mut self, message: String, cx: &mut Context<Self>) {
        if let Some(note) = self.active_tab_mut() {
            note.message = Some(message);
        }
        cx.notify();
    }

    /// Ctrl-shift-enter and the palette command: selected row or caret link in a tab.
    fn open_selected_in_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(palette) = &self.palette {
            let Some(selected) = palette.state.read(cx).selected_index() else {
                return;
            };
            let mode = palette.mode;
            let path = palette.ranked.get(selected.row).cloned();
            let hit = palette.hits.get(selected.row).cloned();
            let query = palette.state.read(cx).query(cx).to_string();
            match mode {
                PaletteMode::Notes => {
                    if let Some(path) = path {
                        self.close_palette(window, cx);
                        self.open_note(path, OpenMode::NewTab, window, cx);
                    }
                }
                PaletteMode::Search => {
                    if let Some(hit) = hit {
                        self.close_palette(window, cx);
                        self.pending_caret = Some((hit.path.clone(), query));
                        if self.open_note(hit.path, OpenMode::NewTab, window, cx) {
                            self.apply_pending_caret(window, cx);
                        } else {
                            self.pending_caret = None;
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        self.open_context_in_new_tab(window, cx);
    }

    /// Open the focused link or the selected row in a new tab.
    fn open_context_in_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar.is_some() {
            return;
        }
        // In the editor, ctrl-shift-enter follows the link under the caret.
        let editor_focused = self.active_tab().is_some_and(|tab| {
            matches!(&tab.body, NoteBody::Loaded { editor, .. }
                if editor.read(cx).focus_handle(cx).is_focused(window))
        });
        if editor_focused {
            self.follow_link(OpenMode::NewTab, window, cx);
            return;
        }
        let path = match self.pane {
            SidebarPane::Notes => self
                .vault
                .as_ref()
                .and_then(|vault| vault.selected_path().map(str::to_owned)),
            SidebarPane::Links => match &self.backlinks {
                BacklinkLoad::Loaded(paths) => paths.get(self.backlink_selected).cloned(),
                _ => None,
            },
            SidebarPane::Tasks | SidebarPane::Agenda => match &self.tasks {
                TaskList::Loaded(tasks) => {
                    tasks.get(self.task_selected).map(|task| task.path.clone())
                }
                _ => None,
            },
            SidebarPane::Projects if self.project_open.is_some() => match &self.tasks {
                TaskList::Loaded(tasks) => tasks
                    .get(self.project_task_selected)
                    .map(|task| task.path.clone()),
                _ => None,
            },
            SidebarPane::Projects => self
                .project_at(self.project_selected)
                .map(|record| record.path.clone()),
        };
        if let Some(path) = path {
            self.open_note(path, OpenMode::NewTab, window, cx);
        }
    }

    /// The wikilink fact whose source range contains the editor caret.
    fn link_under_caret(&self, cx: &App) -> Option<app_core::markdown::Wikilink> {
        let note = self.active_tab()?;
        let NoteBody::Loaded { editor, .. } = &note.body else {
            return None;
        };
        let state = editor.read(cx);
        let caret = state.cursor();
        app_core::markdown::parse(&state.value())
            .wikilinks
            .into_iter()
            .find(|link| link.range.start <= caret && caret <= link.range.end)
    }

    fn toggle_tasks(&mut self, _: &ToggleTasks, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        match self.pane {
            SidebarPane::Notes
            | SidebarPane::Agenda
            | SidebarPane::Projects
            | SidebarPane::Links => self.show_tasks(window, cx),
            SidebarPane::Tasks => self.show_notes(window, cx),
        }
    }

    /// ctrl-g: toggle the agenda, which groups open tasks by due date.
    fn toggle_agenda(&mut self, _: &ToggleAgenda, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        match self.pane {
            SidebarPane::Agenda => self.show_notes(window, cx),
            SidebarPane::Notes
            | SidebarPane::Tasks
            | SidebarPane::Projects
            | SidebarPane::Links => self.show_agenda(window, cx),
        }
    }

    /// ctrl-shift-b: toggle the Projects pane and its dashboard.
    fn toggle_projects(&mut self, _: &ToggleProjects, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        if self.pane == SidebarPane::Projects {
            self.project_open = None;
            self.show_notes(window, cx);
        } else {
            self.show_projects(window, cx);
        }
    }

    /// ctrl-shift-c: swap the content pane to the read-only calendar and back.
    fn toggle_calendar(&mut self, _: &ToggleCalendar, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        if self.calendar_editor.is_some() {
            self.set_calendar_message(
                "Save or cancel the event before leaving the calendar.".to_owned(),
                cx,
            );
            return;
        }
        if self.calendar.is_some() {
            self.close_calendar(window, cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.calendar = Some(CalendarView::new(jiff::ZonedDateTime::now().date()));
        window.focus(&self.focus, cx);
        self.load_calendar(window, cx);
    }

    fn close_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.calendar_editor = None;
        if self.calendar.take().is_none() {
            return;
        }
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// Read every visible `.ics` resource off the UI thread.
    fn load_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
        else {
            return;
        };
        let Some(view) = self.calendar.as_mut() else {
            return;
        };
        view.load_id = view.load_id.wrapping_add(1);
        let load_id = view.load_id;
        view.data = CalendarLoad::Loading;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move { calendar_view::load(&root) })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                let Some(view) = shell.calendar.as_mut() else {
                    return;
                };
                if view.load_id != load_id {
                    return;
                }
                view.data = match result {
                    Ok(data) => {
                        view.message = None;
                        CalendarLoad::Loaded(data)
                    }
                    Err(error) => CalendarLoad::Error(error),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn select_calendar_day(&mut self, date: jiff::civil::Date, cx: &mut Context<Self>) {
        if let Some(view) = &mut self.calendar {
            view.anchor = date;
            cx.notify();
        }
    }

    fn move_calendar_day(&mut self, days: i64, cx: &mut Context<Self>) {
        if let Some(view) = &mut self.calendar {
            view.anchor = view
                .anchor
                .checked_add(jiff::Span::new().days(days))
                .unwrap_or(view.anchor);
            cx.notify();
        }
    }

    fn step_calendar(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(view) = &mut self.calendar {
            let amount = if forward { 1 } else { -1 };
            let span = match view.span {
                CalendarSpan::Month => jiff::Span::new().months(amount),
                CalendarSpan::Week => jiff::Span::new().weeks(amount),
            };
            view.anchor = view.anchor.checked_add(span).unwrap_or(view.anchor);
            cx.notify();
        }
    }

    fn calendar_today(&mut self, cx: &mut Context<Self>) {
        self.select_calendar_day(jiff::ZonedDateTime::now().date(), cx);
    }

    fn set_calendar_span(&mut self, span: CalendarSpan, cx: &mut Context<Self>) {
        if let Some(view) = &mut self.calendar {
            view.span = span;
            cx.notify();
        }
    }

    fn calendar_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            "escape" => self.close_calendar(window, cx),
            "left" => self.move_calendar_day(-1, cx),
            "right" => self.move_calendar_day(1, cx),
            "up" => self.move_calendar_day(-7, cx),
            "down" => self.move_calendar_day(7, cx),
            "pageup" => self.step_calendar(false, cx),
            "pagedown" => self.step_calendar(true, cx),
            "t" => self.calendar_today(cx),
            "m" => self.set_calendar_span(CalendarSpan::Month, cx),
            "w" => self.set_calendar_span(CalendarSpan::Week, cx),
            "r" => self.load_calendar(window, cx),
            "n" => self.new_calendar_event(window, cx),
            "enter" => self.edit_selected_calendar_event(window, cx),
            "i" => self.open_ics_prompt(PaletteMode::ImportIcs, window, cx),
            "e" => self.open_ics_prompt(PaletteMode::ExportIcs, window, cx),
            _ => {}
        }
    }

    fn set_calendar_message(&mut self, message: String, cx: &mut Context<Self>) {
        if let Some(view) = &mut self.calendar {
            view.message = Some(message);
            cx.notify();
        }
    }

    fn set_calendar_notice(&mut self, notice: String, cx: &mut Context<Self>) {
        if let Some(view) = &mut self.calendar {
            view.notice = Some(notice);
            cx.notify();
        }
    }

    /// `i`/`e` and the palette commands: type a path in the one-line prompt.
    fn open_ics_prompt(&mut self, mode: PaletteMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.vault.is_none() || self.calendar_editor.is_some() {
            return;
        }
        if self.calendar.is_none() {
            self.calendar = Some(CalendarView::new(jiff::ZonedDateTime::now().date()));
            self.load_calendar(window, cx);
        }
        if let Some(view) = &mut self.calendar {
            view.notice = None;
        }
        self.open_palette(mode, window, cx);
    }

    fn import_ics(&mut self, input: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = input.trim();
        if input.is_empty() {
            self.ics_message = Some("Enter a path to an .ics file.".to_owned());
            cx.notify();
            return;
        }
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
        else {
            self.ics_message = Some("No vault is open.".to_owned());
            cx.notify();
            return;
        };
        let path = PathBuf::from(input);
        let result = CalendarStore::create(root)
            .map_err(|error| error.to_string())
            .and_then(|store| import_file(&store, &path).map_err(|error| error.to_string()));
        match result {
            Ok(report) => {
                self.close_palette(window, cx);
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("file")
                    .to_string();
                let mut notice = format!(
                    "Imported {} from {name}",
                    count_label(report.components, "item")
                );
                if !report.skipped.is_empty() {
                    notice.push_str(&format!(" · {} skipped", report.skipped.len()));
                }
                if !report.warnings.is_empty() {
                    notice.push_str(&format!(" · {} warnings", report.warnings.len()));
                }
                self.set_calendar_notice(notice, cx);
                self.load_calendar(window, cx);
            }
            Err(message) => {
                self.ics_message = Some(message);
                cx.notify();
            }
        }
    }

    fn export_ics(&mut self, input: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = input.trim();
        if input.is_empty() {
            self.ics_message = Some("Enter a path for the .ics file.".to_owned());
            cx.notify();
            return;
        }
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
        else {
            self.ics_message = Some("No vault is open.".to_owned());
            cx.notify();
            return;
        };
        let path = PathBuf::from(input);
        let store = match CalendarStore::open(root) {
            Ok(store) => store,
            Err(StoreError::FolderNotFound(_)) => {
                self.ics_message = Some("No calendar folder to export.".to_owned());
                cx.notify();
                return;
            }
            Err(error) => {
                self.ics_message = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        match export_file(&store, &path) {
            Ok(report) => {
                self.close_palette(window, cx);
                let mut notice = format!(
                    "Exported {} to {}",
                    count_label(report.components, "item"),
                    path.display()
                );
                if !report.warnings.is_empty() {
                    notice.push_str(&format!(" · {} warnings", report.warnings.len()));
                }
                self.set_calendar_notice(notice, cx);
            }
            Err(error) => {
                self.ics_message = Some(error.to_string());
                cx.notify();
            }
        }
    }

    /// `n`: start a new event on the selected day. The folder is created on save.
    fn new_calendar_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(anchor) = self.calendar.as_ref().map(|view| view.anchor) else {
            return;
        };
        // A timestamp + pid is unique enough for one local writer; the UID is the name.
        let uid = format!(
            "{}-{}@sic",
            jiff::Timestamp::now().as_nanosecond(),
            std::process::id()
        );
        self.calendar_editor = Some(new_calendar_editor(
            window,
            cx,
            None,
            uid,
            String::new(),
            anchor,
            String::new(),
        ));
        cx.notify();
    }

    /// `enter`: edit the first event on the selected day.
    fn edit_selected_calendar_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = match &self.calendar {
            Some(view) => match &view.data {
                CalendarLoad::Loaded(data) => data
                    .events_on(view.anchor)
                    .next()
                    .map(|item| (item.name.clone(), item.uid.clone())),
                _ => None,
            },
            None => None,
        };
        if let Some((name, uid)) = target {
            self.edit_calendar_event(name, uid, window, cx);
        }
    }

    /// Re-read the resource and edit one VEVENT in place, keeping its other properties.
    fn edit_calendar_event(
        &mut self,
        name: String,
        uid: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
        else {
            return;
        };
        let store = match CalendarStore::open(root) {
            Ok(store) => store,
            Err(error) => {
                self.set_calendar_message(error.to_string(), cx);
                return;
            }
        };
        let source = match store.read_calendar(&name) {
            Ok(source) => source,
            Err(error) => {
                self.set_calendar_message(error.to_string(), cx);
                return;
            }
        };
        let event = {
            let mut matching = source
                .calendar
                .events()
                .filter_map(Result::ok)
                .filter(|event| event.uid == uid);
            let Some(event) = matching.next() else {
                self.set_calendar_message(format!("{uid} is no longer in {name}"), cx);
                return;
            };
            if matching.next().is_some() {
                self.set_calendar_message(
                    "This event has recurrence exceptions; editing them is not supported yet."
                        .to_owned(),
                    cx,
                );
                return;
            }
            event
        };
        let (date, time) = match &event.start {
            EventTime::Date(date) => (*date, String::new()),
            EventTime::DateTime { local, .. } => {
                (local.date(), local.strftime("%H:%M").to_string())
            }
        };
        self.calendar_editor = Some(new_calendar_editor(
            window,
            cx,
            Some(source),
            uid,
            event.summary.clone(),
            date,
            time,
        ));
        cx.notify();
    }

    /// Enter or Save: write the form, or keep it open with the error.
    fn save_calendar_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut editor) = self.calendar_editor.take() else {
            return;
        };
        match self.write_calendar_event(&mut editor, cx) {
            Ok(()) => {
                window.focus(&self.focus, cx);
                self.load_calendar(window, cx);
                cx.notify();
            }
            Err(message) => {
                editor.message = Some(message);
                self.calendar_editor = Some(editor);
                cx.notify();
            }
        }
    }

    fn write_calendar_event(&self, editor: &mut CalendarEditor, cx: &App) -> Result<(), String> {
        let summary = editor.title.read(cx).value().trim().to_string();
        if summary.is_empty() {
            return Err("An event needs a title.".to_string());
        }
        let date = editor
            .date
            .read(cx)
            .value()
            .trim()
            .parse::<jiff::civil::Date>()
            .map_err(|_| "Date must be YYYY-MM-DD.".to_string())?;
        let time_text = editor.time.read(cx).value().trim().to_string();
        let time = if time_text.is_empty() {
            None
        } else {
            Some(
                time_text
                    .parse::<jiff::civil::Time>()
                    .map_err(|_| "Time must be HH:MM or empty.".to_string())?,
            )
        };
        let fields = EventFields {
            summary,
            date,
            time,
        };
        let root = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
            .ok_or_else(|| "No vault is open.".to_string())?;
        match &mut editor.source {
            Some(source) => {
                let store = CalendarStore::open(root).map_err(|error| error.to_string())?;
                source
                    .calendar
                    .update_event(&editor.uid, &fields)
                    .map_err(|error| error.to_string())?;
                store
                    .update_calendar(&source.name, &source.calendar, &source.hash)
                    .map_err(|error| match error {
                        StoreError::Conflict { .. } => {
                            "Event changed on disk; reload the calendar and try again.".to_string()
                        }
                        other => other.to_string(),
                    })?;
            }
            None => {
                let calendar = CalendarFile::from_event(&editor.uid, &fields)
                    .map_err(|error| error.to_string())?;
                let store = CalendarStore::create(root).map_err(|error| error.to_string())?;
                store
                    .create_calendar(&format!("{}.ics", editor.uid), &calendar)
                    .map_err(|error| error.to_string())?;
            }
        }
        Ok(())
    }

    /// Delete the edited event's resource after the store's hash check.
    fn delete_calendar_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut editor) = self.calendar_editor.take() else {
            return;
        };
        let Some(source) = &editor.source else {
            self.calendar_editor = Some(editor);
            return;
        };
        if source.calendar.component_count() != 1 {
            editor.message = Some(
                "This .ics file holds several events; deleting it would remove them all. \
                 Edit the file directly."
                    .to_owned(),
            );
            self.calendar_editor = Some(editor);
            cx.notify();
            return;
        }
        let result = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
            .ok_or_else(|| "No vault is open.".to_string())
            .and_then(|root| CalendarStore::open(root).map_err(|error| error.to_string()))
            .and_then(|store| {
                store
                    .delete_calendar(&source.name, &source.hash)
                    .map_err(|error| error.to_string())
            });
        match result {
            Ok(()) => {
                window.focus(&self.focus, cx);
                self.load_calendar(window, cx);
                cx.notify();
            }
            Err(message) => {
                editor.message = Some(message);
                self.calendar_editor = Some(editor);
                cx.notify();
            }
        }
    }

    fn close_calendar_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.take().is_none() {
            return;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn calendar_editor_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(editor) = &self.calendar_editor else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let foreground = theme.foreground;
        let accent = crate::theme::accent(theme);
        let hover = theme.list_hover;
        let overlay = theme.overlay;

        let label = |text: &'static str| {
            div()
                .text_xs()
                .text_color(muted)
                .child(text)
                .into_any_element()
        };

        let mut buttons = vec![
            div()
                .id("calendar-editor-save")
                .test_support()
                .aria_label("Save")
                .px_3()
                .py_1()
                .text_sm()
                .text_color(accent)
                .hover(move |button| button.bg(hover))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.save_calendar_event(window, cx);
                }))
                .child("Save")
                .into_any_element(),
        ];
        if editor.source.is_some() {
            buttons.push(
                div()
                    .id("calendar-editor-delete")
                    .test_support()
                    .aria_label("Delete")
                    .px_3()
                    .py_1()
                    .text_sm()
                    .text_color(danger)
                    .hover(move |button| button.bg(hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.delete_calendar_event(window, cx);
                    }))
                    .child("Delete")
                    .into_any_element(),
            );
        }
        buttons.push(
            div()
                .id("calendar-editor-cancel")
                .test_support()
                .aria_label("Cancel")
                .px_3()
                .py_1()
                .text_sm()
                .text_color(foreground)
                .hover(move |button| button.bg(hover))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_calendar_editor(window, cx);
                }))
                .child("Cancel")
                .into_any_element(),
        );

        div()
            .id("calendar-editor-overlay")
            .test_support()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(rems(4.5))
            .bg(overlay)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_calendar_editor(window, cx);
                    // Keep the same Escape from also closing the calendar now that
                    // the editor is gone.
                    cx.stop_propagation();
                }
            }))
            .child(
                div()
                    .id("calendar-editor")
                    .test_support()
                    .w(rems(28.75))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .border_1()
                    .border_color(border)
                    .bg(theme.popover)
                    .text_color(foreground)
                    .child(div().id("calendar-editor-heading").text_sm().child(
                        if editor.source.is_some() {
                            "Edit event"
                        } else {
                            "New event"
                        },
                    ))
                    .child(label("Title"))
                    .child(
                        div().id("calendar-editor-title").test_support().child(
                            Input::new(&editor.title)
                                .aria_label("Event title")
                                .text_sm(),
                        ),
                    )
                    .child(label("Date (YYYY-MM-DD)"))
                    .child(
                        div()
                            .id("calendar-editor-date")
                            .test_support()
                            .child(Input::new(&editor.date).aria_label("Event date").text_sm()),
                    )
                    .child(label("Time (HH:MM, empty means all day)"))
                    .child(
                        div()
                            .id("calendar-editor-time")
                            .test_support()
                            .child(Input::new(&editor.time).aria_label("Event time").text_sm()),
                    )
                    .when_some(editor.message.clone(), |form, message| {
                        form.child(
                            div()
                                .id("calendar-editor-message")
                                .test_support()
                                .aria_label(message.clone())
                                .text_xs()
                                .text_color(danger)
                                .child(message),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .id("calendar-editor-hint")
                                    .test_support()
                                    .aria_label("enter save · esc cancel")
                                    .text_xs()
                                    .text_color(muted)
                                    .child("enter save · esc cancel"),
                            )
                            .child(div().flex().gap_2().children(buttons)),
                    ),
            )
            .into_any_element()
    }

    /// ctrl-n: open the one-line capture prompt.
    fn quick_capture(&mut self, _: &QuickCapture, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.vault.is_none() {
            return;
        }
        self.open_palette(PaletteMode::Capture, window, cx);
    }

    fn new_note_prompt(&mut self, _: &NewNote, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.vault.is_none() || self.calendar_editor.is_some() {
            return;
        }
        self.open_palette(PaletteMode::NewNote, window, cx);
    }

    fn select_pane(&mut self, pane: SidebarPane, window: &mut Window, cx: &mut Context<Self>) {
        match pane {
            SidebarPane::Notes => self.show_notes(window, cx),
            SidebarPane::Tasks => self.show_tasks(window, cx),
            SidebarPane::Agenda => self.show_agenda(window, cx),
            SidebarPane::Projects => self.show_projects(window, cx),
            SidebarPane::Links => self.show_links(window, cx),
        }
    }

    fn project_count(&self) -> usize {
        match &self.projects {
            ProjectState::Loaded(list) => list.projects.len(),
            _ => 0,
        }
    }

    fn project_at(&self, index: usize) -> Option<&ProjectRecord> {
        match &self.projects {
            ProjectState::Loaded(list) => list.projects.get(index),
            _ => None,
        }
    }

    fn open_project_record(&self) -> Option<&ProjectRecord> {
        let path = self.project_open.as_deref()?;
        match &self.projects {
            ProjectState::Loaded(list) => list.projects.iter().find(|record| record.path == path),
            _ => None,
        }
    }

    fn clamp_project_state(&mut self) {
        let count = self.project_count();
        if count == 0 {
            self.project_selected = 0;
            self.project_open = None;
        } else {
            self.project_selected = self.project_selected.min(count - 1);
            if self.open_project_record().is_none() {
                self.project_open = None;
            }
        }
        self.clamp_project_task_selection();
    }

    fn move_project_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(last) = self.project_count().checked_sub(1) else {
            return;
        };
        let current = self.project_selected;
        let next = match key {
            "up" => current.saturating_sub(1),
            "down" => (current + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        if next != current {
            self.project_selected = next;
            cx.notify();
        }
    }

    /// Task indices belonging to the open project, in `sort_tasks` order.
    fn project_task_indices(&self) -> Vec<usize> {
        let Some(record) = self.open_project_record() else {
            return Vec::new();
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return Vec::new();
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| task_belongs(task, record))
            .map(|(index, _)| index)
            .collect()
    }

    fn move_project_task_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let visible = self.project_task_indices();
        let Some(&last) = visible.last() else {
            return;
        };
        let current = visible
            .iter()
            .position(|&index| index == self.project_task_selected);
        let next = match key {
            "up" => current.map_or(last, |position| visible[position.saturating_sub(1)]),
            "down" => current.map_or(visible[0], |position| {
                visible[(position + 1).min(visible.len() - 1)]
            }),
            "home" => visible[0],
            "end" => last,
            _ => return,
        };
        if next != self.project_task_selected {
            self.project_task_selected = next;
            cx.notify();
        }
    }

    fn clamp_project_task_selection(&mut self) {
        let visible = self.project_task_indices();
        if visible.is_empty() {
            self.project_task_selected = 0;
        } else if !visible.contains(&self.project_task_selected) {
            self.project_task_selected = visible[0];
        }
    }

    /// Enter in the Projects pane: open the selected project's dashboard.
    fn open_project(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = self.project_at(index) else {
            return;
        };
        let path = record.path.clone();
        let anchor = milestone_anchor(&record.project);
        let selected = dated_milestone_indices(&record.project)
            .first()
            .copied()
            .unwrap_or(0);
        self.project_selected = index;
        self.project_open = Some(path);
        self.project_milestone_selected = selected;
        self.timeline_anchor = anchor;
        self.clamp_project_task_selection();
        self.load_repos(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn cycle_project_view(&mut self, cx: &mut Context<Self>) {
        self.project_view = match self.project_view {
            ProjectView::List => ProjectView::Board,
            ProjectView::Board => ProjectView::Timeline,
            ProjectView::Timeline => ProjectView::List,
        };
        cx.notify();
    }

    fn move_milestone_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(project) = self.open_project_record().map(|record| &record.project) else {
            return;
        };
        let visible = dated_milestone_indices(project);
        let Some(&last) = visible.last() else {
            return;
        };
        let current = visible
            .iter()
            .position(|&index| index == self.project_milestone_selected);
        let next = match key {
            "up" => current.map_or(last, |position| visible[position.saturating_sub(1)]),
            "down" => current.map_or(visible[0], |position| {
                visible[(position + 1).min(visible.len() - 1)]
            }),
            "home" => visible[0],
            "end" => last,
            _ => return,
        };
        if next != self.project_milestone_selected {
            self.project_milestone_selected = next;
            cx.notify();
        }
    }

    fn shift_timeline(&mut self, months: i64, cx: &mut Context<Self>) {
        if self.project_view != ProjectView::Timeline {
            return;
        }
        self.timeline_anchor = self
            .timeline_anchor
            .checked_add(jiff::Span::new().months(months))
            .unwrap_or(self.timeline_anchor)
            .first_of_month();
        cx.notify();
    }

    /// `e` in the dashboard: open the project note itself.
    fn open_project_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.open_project_record().map(|record| record.path.clone()) else {
            return;
        };
        let Some(note_index) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.iter().position(|note| note == &path))
        else {
            return;
        };
        self.project_open = None;
        self.clear_repos();
        self.pane = SidebarPane::Notes;
        self.select(note_index, window, cx);
        cx.notify();
    }

    /// Enter on a dashboard task: open its source note.
    fn open_project_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks
                .get(self.project_task_selected)
                .map(|task| task.path.clone()),
            _ => None,
        }) else {
            return;
        };
        let Some(note_index) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.iter().position(|note| note == &path))
        else {
            return;
        };
        self.project_open = None;
        self.clear_repos();
        self.pane = SidebarPane::Notes;
        self.select(note_index, window, cx);
        cx.notify();
    }

    /// escape in the dashboard: return to the note view.
    fn close_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_open.take().is_none() {
            return;
        }
        self.clear_repos();
        self.show_notes(window, cx);
    }

    fn move_task_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let visible = self.visible_task_indices();
        let Some(&last) = visible.last() else {
            return;
        };
        let current = visible
            .iter()
            .position(|&index| index == self.task_selected);
        let next = match key {
            "up" => current.map_or(last, |position| visible[position.saturating_sub(1)]),
            "down" => current.map_or(visible[0], |position| {
                visible[(position + 1).min(visible.len() - 1)]
            }),
            "home" => visible[0],
            "end" => last,
            _ => return,
        };
        if next != self.task_selected {
            self.task_selected = next;
            cx.notify();
        }
    }

    /// Task indices visible in the current pane. The agenda hides closed tasks.
    fn visible_task_indices(&self) -> Vec<usize> {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return Vec::new();
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| {
                self.pane != SidebarPane::Agenda || task.status == TaskStatus::Todo.as_str()
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Keep the selection on a row the current pane renders.
    fn clamp_task_selection(&mut self) {
        let visible = self.visible_task_indices();
        if visible.is_empty() {
            self.task_selected = 0;
        } else if !visible.contains(&self.task_selected) {
            self.task_selected = visible
                .iter()
                .copied()
                .find(|&index| index > self.task_selected)
                .or_else(|| visible.last().copied())
                .unwrap_or(0);
        }
    }

    /// Open a task's source note through the normal selection path.
    fn open_task(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(index).map(|task| task.path.clone()),
            _ => None,
        }) else {
            return;
        };
        let Some(note_index) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.iter().position(|note| note == &path))
        else {
            return;
        };
        self.pane = SidebarPane::Notes;
        self.select(note_index, window, cx);
        cx.notify();
    }

    /// Space: flip the selected task's checkbox in its source note.
    ///
    /// Only the state byte is rewritten; the rest of the note stays byte-identical.
    // shortcut: the read, rewrite and write run on the UI thread; move them to the
    // background executor when notes grow large.
    fn toggle_task(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(record) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(index).cloned(),
            _ => None,
        }) else {
            return;
        };
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        if self.dirty_tab(&record.path, cx).is_some() {
            self.task_message = Some(UNSAVED_TASK_TOGGLE.to_owned());
            cx.notify();
            return;
        }

        // Re-read so the toggle starts from the bytes on disk, not a stale index row.
        let disk = match vault.read_note(&record.path) {
            Ok(content) => content,
            Err(error) => {
                self.task_message = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        let task = app_core::task::parse(&disk.text)
            .into_iter()
            .find(|task| task.range.start == record.start && task.title == record.title);
        let Some(task) = task else {
            self.task_message = Some(STALE_TASK.to_owned());
            self.load_tasks(window, cx);
            return;
        };
        let status = if task.status == TaskStatus::Todo {
            TaskStatus::Done
        } else {
            TaskStatus::Todo
        };
        let Some(text) = task.set_status(&disk.text, status) else {
            self.task_message = Some(STALE_TASK.to_owned());
            self.load_tasks(window, cx);
            return;
        };
        match vault.write_note(&record.path, &text) {
            Ok(hash) => {
                self.task_message = None;
                let content = NoteContent { text, hash };
                self.apply_tab_text(&record.path, content, window, cx);
            }
            Err(error) => self.task_message = Some(error.to_string()),
        }
        cx.notify();
        self.load_tasks(window, cx);
    }

    /// Enter in the capture prompt: append one task to the vault's Inbox note.
    ///
    /// The prompt stays open with its title on failure, so the user can retry.
    /// Create a note from a typed name and open it. An existing note is opened
    /// rather than overwritten.
    fn new_note(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        let title = title.trim();
        if title.is_empty() {
            self.new_note_message = Some("Enter a note name.".to_owned());
            cx.notify();
            return;
        }
        if title
            .split(['/', '\\'])
            .any(|part| part.is_empty() || part.starts_with('.'))
        {
            self.new_note_message =
                Some("Use a name without empty or dot-prefixed path segments.".to_owned());
            cx.notify();
            return;
        }
        if self.calendar_editor.is_some() {
            self.new_note_message = Some("Save or cancel the event first.".to_owned());
            cx.notify();
            return;
        }

        let relative = if title.ends_with(".md") {
            title.to_owned()
        } else {
            format!("{title}.md")
        };
        let result = {
            let Some(view) = self.vault.as_mut() else {
                self.close_palette(window, cx);
                return;
            };
            match view.vault.create_note(&relative, "") {
                Ok(_) => {
                    let index = view
                        .notes
                        .partition_point(|note| note.as_str() < relative.as_str());
                    view.notes.insert(index, relative.clone());
                    view.selected = Some(index);
                    Ok(())
                }
                Err(VaultError::AlreadyExists(_)) => {
                    match view.notes.iter().position(|note| note == &relative) {
                        Some(index) => {
                            view.selected = Some(index);
                            Ok(())
                        }
                        None => Err(format!("{relative} already exists.")),
                    }
                }
                Err(error) => Err(error.to_string()),
            }
        };

        match result {
            Ok(()) => {
                self.pane = SidebarPane::Notes;
                self.calendar = None;
                self.calendar_editor = None;
                self.new_note_message = None;
                self.close_palette(window, cx);
                self.open_note(relative, OpenMode::NewTab, window, cx);
            }
            Err(message) => {
                self.new_note_message = Some(message);
                cx.notify();
            }
        }
    }

    fn capture_task(&mut self, title: &str, window: &mut Window, cx: &mut Context<Self>) {
        if title.trim().is_empty() {
            self.close_palette(window, cx);
            return;
        }
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.close_palette(window, cx);
            return;
        };
        if self.dirty_tab(CAPTURE_NOTE, cx).is_some() {
            self.capture_message = Some(UNSAVED_CAPTURE.to_owned());
            cx.notify();
            return;
        }
        let existing = if vault.root().join(CAPTURE_NOTE).is_file() {
            match vault.read_note(CAPTURE_NOTE) {
                Ok(content) => content.text,
                Err(error) => {
                    self.capture_message = Some(error.to_string());
                    cx.notify();
                    return;
                }
            }
        } else {
            String::new()
        };
        let Some(text) = app_core::task::append_capture(&existing, title) else {
            self.close_palette(window, cx);
            return;
        };
        // Like save: refuse when the file changed between the append and the write.
        let unchanged = if vault.root().join(CAPTURE_NOTE).is_file() {
            vault
                .read_note(CAPTURE_NOTE)
                .is_ok_and(|latest| latest.text == existing)
        } else {
            existing.is_empty()
        };
        if !unchanged {
            self.capture_message = Some(STALE_CAPTURE.to_owned());
            cx.notify();
            return;
        }
        match vault.write_note(CAPTURE_NOTE, &text) {
            Ok(hash) => {
                if let Some(view) = &mut self.vault
                    && !view.notes.iter().any(|note| note == CAPTURE_NOTE)
                {
                    let index = view
                        .notes
                        .partition_point(|note| note.as_str() < CAPTURE_NOTE);
                    if let Some(selected) = view
                        .selected
                        .as_mut()
                        .filter(|selected| index <= **selected)
                    {
                        *selected += 1;
                    }
                    view.notes.insert(index, CAPTURE_NOTE.to_owned());
                }
                let content = NoteContent { text, hash };
                self.apply_tab_text(CAPTURE_NOTE, content, window, cx);
                self.capture_message = None;
                self.close_palette(window, cx);
                self.refresh_tasks_if_visible(window, cx);
            }
            Err(error) => {
                self.capture_message = Some(error.to_string());
                cx.notify();
            }
        }
    }

    fn refresh_tasks_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.pane {
            SidebarPane::Tasks | SidebarPane::Agenda => self.load_tasks(window, cx),
            SidebarPane::Projects => {
                self.load_projects(window, cx);
                self.load_tasks(window, cx);
            }
            SidebarPane::Notes | SidebarPane::Links => {}
        }
    }

    /// Open the selected note in the active tab, prompting when it is dirty.
    ///
    /// Returns whether the target became active (an existing tab or a started load).
    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return false;
        }
        let Some(path) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.get(index).cloned())
        else {
            return false;
        };
        if let Some(vault) = &mut self.vault {
            vault.selected = Some(index);
        }
        self.open_note(path, OpenMode::Replace, window, cx)
    }

    fn refuse_editor_switch(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.calendar_editor.as_mut() {
            editor.message = Some("Save or cancel the event first.".to_owned());
        }
        cx.notify();
    }

    /// Whether the app may exit without losing an unsaved buffer or event draft.
    ///
    /// Returns false after showing the reason, so both the Quit action and the window
    /// close button use the same rule.
    pub(crate) fn can_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut allowed = true;
        if let Some(index) = self.tabs.iter().position(|tab| tab.is_dirty(cx)) {
            self.show_tab_message(index, UNSAVED_QUIT, window, cx);
            allowed = false;
        }
        if let Some(editor) = self.calendar_editor.as_mut() {
            editor.message = Some("Unsaved event: save or cancel before quitting.".to_owned());
            allowed = false;
        }
        if !allowed {
            // Do not leave the reason behind the command palette.
            self.palette = None;
            if self.calendar_editor.is_none() {
                self.focus_active_note(window, cx);
            }
            cx.notify();
        }
        allowed
    }

    fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_quit(window, cx) {
            cx.quit();
        }
    }

    /// The active tab's live buffer differs from the bytes we loaded or last wrote.
    fn is_dirty(&self, cx: &App) -> bool {
        self.active_tab().is_some_and(|tab| tab.is_dirty(cx))
    }

    /// Whether the active raw editor owns keyboard focus.
    fn editor_focused(&self, window: &Window, cx: &App) -> bool {
        self.active_tab().is_some_and(|note| {
            !note.preview
                && match &note.body {
                    NoteBody::Loaded { editor, .. } => {
                        editor.read(cx).focus_handle(cx).is_focused(window)
                    }
                    _ => false,
                }
        })
    }

    /// Hand keyboard focus to the active tab's editor when its buffer is visible.
    fn focus_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.is_dashboard_open() {
            return;
        }
        if let Some(note) = self.active_tab()
            && !note.preview
            && let NoteBody::Loaded { editor, .. } = &note.body
        {
            editor.update(cx, |state, cx| state.focus(window, cx));
        }
    }

    /// Focus the visible buffer, or the shell for a preview, dashboard or empty pane.
    fn focus_active_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.calendar_editor.is_some() {
            return;
        }
        let editor_visible =
            !self.is_dashboard_open() && self.active_tab().is_some_and(|tab| !tab.preview);
        if editor_visible {
            self.focus_editor(window, cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    /// f5: swap the active tab between the raw editor and a preview of its buffer.
    ///
    /// Focus leaves the hidden editor for the shell in preview mode, so typing
    /// cannot silently change a buffer nobody can see.
    fn toggle_preview(&mut self, _: &TogglePreview, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.is_dashboard_open() {
            return;
        }
        let Some(index) = self.active else {
            return;
        };
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        tab.preview = !tab.preview;
        if tab.preview {
            if let NoteBody::Loaded { editor, .. } = &tab.body {
                let text = editor.read(cx).value().to_string();
                tab.sync_preview(&text, cx);
            }
            window.focus(&self.focus, cx);
        } else {
            self.focus_editor(window, cx);
        }
        cx.notify();
    }

    /// ctrl-s: re-read the file, then write only if nobody changed it under us.
    // shortcut: the guard read and the save run on the UI thread; move them to the
    // background executor when notes grow large.
    fn save_note(&mut self, _: &SaveNote, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            return;
        }
        if self.active.is_none() {
            return;
        }
        self.try_save_active(window, cx);
        cx.notify();
        self.refresh_tasks_if_visible(window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    /// Save one tab, re-reading the file first; returns whether the buffer is now safe.
    fn try_save_tab(&mut self, index: usize, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return false;
        };
        let Some(note) = self.tabs.get_mut(index) else {
            return false;
        };
        // A detected conflict stays until the user reloads or overwrites.
        if note.conflict {
            return false;
        }
        let (loaded_hash, editor, text) = match &note.body {
            NoteBody::Loaded { content, editor } => (
                content.hash,
                editor.clone(),
                editor.read(cx).value().to_string(),
            ),
            _ => return false,
        };
        match vault.read_note(&note.path) {
            Ok(disk) if disk.hash == loaded_hash => {}
            _ => {
                note.conflict = true;
                note.message = None;
                cx.notify();
                return false;
            }
        }
        match vault.write_note(&note.path, &text) {
            Ok(hash) => {
                note.body = NoteBody::Loaded {
                    content: NoteContent { text, hash },
                    editor,
                };
                note.message = None;
                true
            }
            Err(error) => {
                note.message = Some(error.to_string());
                false
            }
        }
    }

    fn try_save_active(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.active else {
            return false;
        };
        self.try_save_tab(index, window, cx)
    }

    /// Take the on-disk version, dropping the buffer.
    fn reload_note(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(index) = self.active else {
            return;
        };
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        match vault.read_note(&path) {
            Ok(content) => {
                if let Some(note) = self.tabs.get_mut(index) {
                    note.set_loaded(Ok(content), window, cx);
                }
            }
            Err(error) => {
                if let Some(note) = self.tabs.get_mut(index) {
                    note.message = Some(error.to_string());
                }
            }
        }
        cx.notify();
    }

    /// Explicitly write the buffer over a newer on-disk version.
    fn overwrite_note(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(index) = self.active else {
            return;
        };
        let Some(note) = self.tabs.get_mut(index) else {
            return;
        };
        let (editor, text) = match &note.body {
            NoteBody::Loaded { editor, .. } => {
                (editor.clone(), editor.read(cx).value().to_string())
            }
            _ => return,
        };
        match vault.write_note(&note.path, &text) {
            Ok(hash) => {
                note.body = NoteBody::Loaded {
                    content: NoteContent { text, hash },
                    editor,
                };
                note.conflict = false;
                note.message = None;
                let text = match &note.body {
                    NoteBody::Loaded { content, .. } => content.text.clone(),
                    _ => String::new(),
                };
                note.sync_preview(&text, cx);
            }
            Err(error) => note.message = Some(error.to_string()),
        }
        cx.notify();
        self.refresh_tasks_if_visible(window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    fn open_palette(&mut self, mode: PaletteMode, window: &mut Window, cx: &mut Context<Self>) {
        match mode {
            PaletteMode::Capture => self.capture_message = None,
            PaletteMode::NewNote => self.new_note_message = None,
            PaletteMode::ImportIcs | PaletteMode::ExportIcs => self.ics_message = None,
            _ => {}
        }
        let ranked = match (mode, &self.vault) {
            (PaletteMode::Notes, Some(vault)) => vault.notes.clone(),
            _ => Vec::new(),
        };
        // Opening another palette mode from a command in the palette keeps the
        // original focus target.
        let return_to_editor = self.palette.as_ref().map_or_else(
            || self.editor_focused(window, cx),
            |palette| palette.return_to_editor,
        );
        let state = cx.new(|cx| CommandState::new(window, cx));
        state.update(cx, |state, cx| state.focus(window, cx));
        self.palette = Some(Palette {
            state,
            mode,
            ranked,
            hits: Vec::new(),
            status: None,
            return_to_editor,
        });
        cx.notify();
    }

    /// ctrl-shift-f and the palette command: search the persistent vault index.
    fn open_search(&mut self, _: &OpenSearch, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.vault.is_none() {
            return;
        }
        self.open_palette(PaletteMode::Search, window, cx);
        self.rescan_index(window, cx);
    }

    /// Rebuild or refresh the persistent index without blocking the UI thread.
    fn rescan_index(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.index_rescanning {
            return;
        }
        let Some((vault, index_path)) = self
            .vault
            .as_ref()
            .and_then(|view| Some((view.vault.clone(), self.index_path.clone()?)))
        else {
            if let Some(palette) = &mut self.palette {
                palette.status = Some("Search is unavailable: no index path.".to_owned());
            }
            cx.notify();
            return;
        };

        self.index_rescanning = true;
        self.index_ready = false;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    app_runtime::rescan(&vault, &index_path).map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update_in(cx, |shell, window, cx| {
                shell.index_rescanning = false;
                // Keep whatever index exists usable even if the refresh failed.
                shell.index_ready = true;
                if let Err(error) = result {
                    tracing::warn!(%error, "search index rescan failed");
                }
                if shell.pane == SidebarPane::Links {
                    shell.load_backlinks(window, cx);
                }
                // A query typed while the index was building runs now.
                let query = shell
                    .palette
                    .as_ref()
                    .filter(|palette| palette.mode == PaletteMode::Search)
                    .map(|palette| palette.state.read(cx).query(cx).to_string());
                if let Some(query) = query.filter(|query| !query.trim().is_empty()) {
                    shell.run_search(&query, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Search the index in the background; the newest query wins.
    fn run_search(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search_load_id = self.search_load_id.wrapping_add(1);
        let load_id = self.search_load_id;
        let query = query.trim().to_owned();
        let Some(palette) = &mut self.palette else {
            return;
        };
        if palette.mode != PaletteMode::Search {
            return;
        }
        if query.is_empty() {
            palette.hits.clear();
            palette.status = None;
            cx.notify();
            return;
        }
        if !self.index_ready {
            palette.status = Some("Indexing…".to_owned());
            cx.notify();
            return;
        }
        let Some(index_path) = self.index_path.clone() else {
            palette.status = Some("Search is unavailable: no index path.".to_owned());
            cx.notify();
            return;
        };

        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            let result = cx
                .background_spawn(async move {
                    Index::open(&index_path)
                        .and_then(|index| index.search(&query, 50))
                        .map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| shell.apply_search(load_id, result, cx));
        })
        .detach();
        cx.notify();
    }

    /// Apply one background search result, unless a newer query superseded it.
    fn apply_search(
        &mut self,
        load_id: u64,
        result: Result<Vec<SearchHit>, String>,
        cx: &mut Context<Self>,
    ) {
        if self.search_load_id != load_id {
            return;
        }
        let Some(palette) = &mut self.palette else {
            return;
        };
        if palette.mode != PaletteMode::Search {
            return;
        }
        match result {
            Ok(hits) => {
                // The empty state already says "No results found."; the count is
                // only worth a line when there are rows to count.
                palette.status = (!hits.is_empty()).then(|| count_label(hits.len(), "match"));
                palette.hits = hits;
            }
            Err(error) => {
                palette.hits.clear();
                palette.status = Some(error);
            }
        }
        cx.notify();
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let return_to_editor = self
            .palette
            .take()
            .is_some_and(|palette| palette.return_to_editor);
        if return_to_editor {
            self.focus_active_note(window, cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn dismiss_palette(&mut self, _: &DismissPalette, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(window, cx);
    }

    fn rank_notes(&mut self, query: &str, cx: &mut Context<Self>) {
        let Some(vault) = &self.vault else {
            return;
        };
        let ranked = rank_paths(&vault.notes, query);
        if let Some(palette) = &mut self.palette {
            palette.ranked = ranked;
        }
        cx.notify();
    }

    fn confirm_palette(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(palette) = &self.palette else {
            return;
        };
        let mode = palette.mode;
        let state = palette.state.clone();
        let path = palette.ranked.get(index.row).cloned();
        let hit = palette.hits.get(index.row).cloned();
        match mode {
            PaletteMode::Notes => {
                self.close_palette(window, cx);
                if let Some(path) = path {
                    self.pane = SidebarPane::Notes;
                    self.open_note(path, OpenMode::Replace, window, cx);
                }
            }
            PaletteMode::Commands => match index.row {
                0 => {
                    self.close_palette(window, cx);
                    self.reload(window, cx);
                }
                1 => self.open_palette(PaletteMode::NewNote, window, cx),
                2 => {
                    self.close_palette(window, cx);
                    self.open_context_in_new_tab(window, cx);
                }
                3 => {
                    self.close_palette(window, cx);
                    self.open_search(&OpenSearch, window, cx);
                }
                4 => self.open_palette(PaletteMode::Capture, window, cx),
                5 => self.open_palette(PaletteMode::Notes, window, cx),
                6 => {
                    self.close_palette(window, cx);
                    self.toggle_calendar(&ToggleCalendar, window, cx);
                }
                7 => self.open_ics_prompt(PaletteMode::ImportIcs, window, cx),
                8 => self.open_ics_prompt(PaletteMode::ExportIcs, window, cx),
                _ => {
                    self.close_palette(window, cx);
                    self.quit(window, cx);
                }
            },
            PaletteMode::Search => {
                let query = state.read(cx).query(cx).to_string();
                self.close_palette(window, cx);
                let Some(hit) = hit else {
                    return;
                };
                self.pane = SidebarPane::Notes;
                self.pending_caret = Some((hit.path.clone(), query));
                if self.open_note(hit.path, OpenMode::Replace, window, cx) {
                    self.apply_pending_caret(window, cx);
                } else if self.pending_replace.is_none() {
                    // A dirty replace keeps the caret for when Save or Discard opens it.
                    self.pending_caret = None;
                }
            }
            PaletteMode::NewNote => {
                let title = state.read(cx).query(cx).to_string();
                self.new_note(&title, window, cx);
            }
            PaletteMode::Capture => {
                let title = state.read(cx).query(cx).to_string();
                self.capture_task(&title, window, cx);
            }
            PaletteMode::ImportIcs => {
                let path = state.read(cx).query(cx).to_string();
                self.import_ics(&path, window, cx);
            }
            PaletteMode::ExportIcs => {
                let path = state.read(cx).query(cx).to_string();
                self.export_ics(&path, window, cx);
            }
        }
    }

    fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.is_dirty(cx)) {
            self.show_tab_message(index, "Unsaved changes: save before reloading.", window, cx);
            return;
        }
        let Some(root) = self
            .vault
            .as_ref()
            .map(|vault| vault.vault.root().to_path_buf())
        else {
            return;
        };
        match open_vault(&root) {
            Ok((vault, name, notes)) => {
                self.vault = Some(VaultView {
                    vault,
                    name,
                    notes,
                    selected: None,
                });
                self.error = None;
                // Open tabs keep their buffers; the active note may be gone on disk.
                self.sync_selection();
                if self.calendar.is_some() {
                    self.load_calendar(window, cx);
                }
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
        self.refresh_tasks_if_visible(window, cx);
        self.rescan_index(window, cx);
    }

    fn reload_notes(&mut self, _: &ReloadNotes, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_none() {
            self.reload(window, cx);
        }
    }

    /// Move the Notes highlight only; Enter opens the selected note.
    fn move_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(vault) = &mut self.vault else {
            return;
        };
        let Some(last) = vault.notes.len().checked_sub(1) else {
            return;
        };
        let current = vault.selected.unwrap_or(0);
        let next = match key {
            "up" => current.saturating_sub(1),
            "down" => (current + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        vault.selected = Some(next);
        cx.notify();
    }

    /// File, View and Settings menus: pointer access to the actions the
    /// palette and keymap already own.
    fn top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar = cx.theme().sidebar;
        let border = cx.theme().sidebar_border;
        let muted = cx.theme().muted_foreground;
        div()
            .id("top-bar")
            .test_support()
            .flex()
            .items_center()
            .gap_1()
            .h(rems(2.125))
            .px_3()
            .bg(sidebar)
            .border_b_1()
            .border_color(border)
            .child(
                Button::new("menu-file")
                    .label("File")
                    .ghost()
                    .small()
                    .compact()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::File, cx))),
            )
            .child(
                Button::new("menu-view")
                    .label("View")
                    .ghost()
                    .small()
                    .compact()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::View, cx))),
            )
            .child(
                Button::new("menu-settings")
                    .label("Settings")
                    .ghost()
                    .small()
                    .compact()
                    .on_click(
                        cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::Settings, cx)),
                    ),
            )
            .child(div().flex_1())
            .when_some(self.vault.as_ref(), |bar, vault| {
                bar.child(
                    div()
                        .id("vault-name")
                        .test_support()
                        .aria_label(vault.name.clone())
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(vault.name.clone()),
                )
            })
    }

    fn toggle_menu(&mut self, menu: TopMenu, cx: &mut Context<Self>) {
        self.open_menu = (self.open_menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    /// The open menu's panel, painted after the content so it stays on top.
    // shortcut: pointer-first menus with no arrow traversal, upgrade when the
    // menus grow submenus or a keyboard-only menu path is needed.
    fn top_menu_panel(&self, menu: TopMenu, cx: &mut Context<Self>) -> AnyElement {
        let popover = cx.theme().popover;
        let foreground = cx.theme().popover_foreground;
        let border = cx.theme().border;
        let mut rows: Vec<AnyElement> = Vec::new();

        match menu {
            TopMenu::File => {
                let has_vault = self.vault.is_some();
                let has_note = self.active_tab().is_some();
                rows.push(top_menu_item(
                    "menu-file-new-note",
                    "New note",
                    "ctrl-shift-n",
                    has_vault,
                    false,
                    cx,
                    |this, window, cx| this.new_note_prompt(&NewNote, window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-file-save",
                    "Save",
                    "ctrl-s",
                    has_note,
                    false,
                    cx,
                    |this, window, cx| this.save_note(&SaveNote, window, cx),
                ));
                rows.push(top_menu_separator(cx));
                rows.push(top_menu_item(
                    "menu-file-open",
                    "Go to note",
                    "ctrl-p",
                    has_vault,
                    false,
                    cx,
                    |this, window, cx| this.open_palette(PaletteMode::Notes, window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-file-search",
                    "Search notes",
                    "ctrl-shift-f",
                    has_vault,
                    false,
                    cx,
                    |this, window, cx| this.open_search(&OpenSearch, window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-file-reload",
                    "Reload notes",
                    "",
                    has_vault,
                    false,
                    cx,
                    |this, window, cx| this.reload(window, cx),
                ));
                rows.push(top_menu_separator(cx));
                rows.push(top_menu_item(
                    "menu-file-quit",
                    "Quit",
                    "ctrl-q",
                    true,
                    false,
                    cx,
                    |this, window, cx| this.quit(window, cx),
                ));
            }
            TopMenu::View => {
                let has_vault = self.vault.is_some();
                let has_note = self.active_tab().is_some();
                let notes = self.pane == SidebarPane::Notes && self.calendar.is_none();
                let tasks = self.pane == SidebarPane::Tasks && self.calendar.is_none();
                let agenda = self.pane == SidebarPane::Agenda && self.calendar.is_none();
                let projects = self.pane == SidebarPane::Projects && self.calendar.is_none();
                let preview = self.active_tab().is_some_and(|tab| tab.preview);
                let calendar = self.calendar.is_some();
                let can_zoom_in = self.zoom < 2.0;
                let can_zoom_out = self.zoom > 0.5;
                let can_reset_zoom = self.zoom != 1.0;
                rows.push(top_menu_item(
                    "menu-view-notes",
                    "Notes",
                    "",
                    true,
                    notes,
                    cx,
                    |this, window, cx| this.show_notes(window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-tasks",
                    "Tasks",
                    "ctrl-t",
                    true,
                    tasks,
                    cx,
                    |this, window, cx| this.show_tasks(window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-agenda",
                    "Agenda",
                    "ctrl-g",
                    true,
                    agenda,
                    cx,
                    |this, window, cx| this.show_agenda(window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-projects",
                    "Projects",
                    "ctrl-shift-b",
                    true,
                    projects,
                    cx,
                    |this, window, cx| this.show_projects(window, cx),
                ));
                rows.push(top_menu_separator(cx));
                rows.push(top_menu_item(
                    "menu-view-preview",
                    "Toggle preview",
                    "f5",
                    has_note,
                    preview,
                    cx,
                    |this, window, cx| this.toggle_preview(&TogglePreview, window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-calendar",
                    "Calendar",
                    "ctrl-shift-c",
                    has_vault,
                    calendar,
                    cx,
                    |this, window, cx| this.toggle_calendar(&ToggleCalendar, window, cx),
                ));
                rows.push(top_menu_separator(cx));
                rows.push(top_menu_item(
                    "menu-view-zoom-in",
                    "Zoom in",
                    "ctrl-+",
                    can_zoom_in,
                    false,
                    cx,
                    |this, window, cx| this.zoom_in(&ZoomIn, window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-zoom-out",
                    "Zoom out",
                    "ctrl--",
                    can_zoom_out,
                    false,
                    cx,
                    |this, window, cx| this.zoom_out(&ZoomOut, window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-zoom-reset",
                    "Reset zoom",
                    "ctrl-0",
                    can_reset_zoom,
                    self.zoom == 1.0,
                    cx,
                    |this, window, cx| this.zoom_reset(&ZoomReset, window, cx),
                ));
            }
            TopMenu::Settings => {
                let folder = self.config_dir.as_deref().map(file_url);
                let settings = self
                    .config_dir
                    .as_ref()
                    .filter(|dir| dir.join("settings.json").is_file())
                    .map(|dir| file_url(&dir.join("settings.json")));
                let keymap = self
                    .config_dir
                    .as_ref()
                    .filter(|dir| dir.join("keymap.json").is_file())
                    .map(|dir| file_url(&dir.join("keymap.json")));

                let enabled = folder.is_some();
                rows.push(top_menu_item(
                    "menu-settings-folder",
                    "Open config folder",
                    "",
                    enabled,
                    false,
                    cx,
                    move |_, _, cx| {
                        if let Some(url) = &folder {
                            cx.open_url(url);
                        }
                    },
                ));
                let enabled = settings.is_some();
                rows.push(top_menu_item(
                    "menu-settings-settings",
                    "Open settings.json",
                    "",
                    enabled,
                    false,
                    cx,
                    move |_, _, cx| {
                        if let Some(url) = &settings {
                            cx.open_url(url);
                        }
                    },
                ));
                let enabled = keymap.is_some();
                rows.push(top_menu_item(
                    "menu-settings-keymap",
                    "Open keymap.json",
                    "",
                    enabled,
                    false,
                    cx,
                    move |_, _, cx| {
                        if let Some(url) = &keymap {
                            cx.open_url(url);
                        }
                    },
                ));
            }
        }

        // shortcut: fixed offsets under the current labels, upgrade to
        // measured trigger bounds when labels or locale make them drift.
        let left = match menu {
            TopMenu::File => 12.,
            TopMenu::View => 62.,
            TopMenu::Settings => 112.,
        };
        div()
            .id("top-menu")
            .test_support()
            .occlude()
            .absolute()
            .top(rems(2.125))
            .left(rems(left / 16.))
            .w(rems(15.))
            .py_1()
            .bg(popover)
            .text_color(foreground)
            .border_1()
            .border_color(border)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.open_menu = None;
                cx.notify();
            }))
            .children(rows)
            .into_any_element()
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let background = theme.sidebar;
        let border = theme.sidebar_border;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;

        let body = if let Some(error) = &self.error {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .child(
                    div()
                        .id("sidebar-error")
                        .aria_label(error.clone())
                        .test_support()
                        .text_sm()
                        .text_color(danger)
                        .child(error.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Pass a vault folder as the first argument."),
                )
                .into_any_element()
        } else if let Some(vault) = &self.vault {
            match self.pane {
                SidebarPane::Notes if vault.notes.is_empty() => empty_state_hint(
                    "No notes yet",
                    "Drop a Markdown file into the vault.",
                    muted,
                )
                .into_any_element(),
                SidebarPane::Notes => {
                    let mut rows = Vec::with_capacity(vault.notes.len());
                    for (index, path) in vault.notes.iter().enumerate() {
                        rows.push(note_row(index, path, vault.selected == Some(index), cx));
                    }
                    div()
                        .id("note-list")
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .overflow_y_scroll()
                        .children(rows)
                        .into_any_element()
                }
                SidebarPane::Tasks => self.task_body(cx),
                SidebarPane::Agenda => self.agenda_body(cx),
                SidebarPane::Projects => self.project_body(cx),
                SidebarPane::Links => self.link_body(cx),
            }
        } else {
            empty_state("No vault open", muted).into_any_element()
        };

        div()
            .id("sidebar")
            .test_support()
            .relative()
            .w(rems(self.sidebar_width))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(background)
            .on_drag_move(cx.listener(Self::resize_sidebar))
            .when(self.vault.is_some(), |sidebar| {
                sidebar.child(
                    div()
                        .id("sidebar-tabs")
                        .flex()
                        .items_center()
                        .gap_1()
                        .h(rems(2.125))
                        .px_1()
                        .border_b_1()
                        .border_color(border)
                        .child(pane_tool(
                            "tab-notes",
                            SidebarPane::Notes,
                            self.pane == SidebarPane::Notes,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-tasks",
                            SidebarPane::Tasks,
                            self.pane == SidebarPane::Tasks,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-agenda",
                            SidebarPane::Agenda,
                            self.pane == SidebarPane::Agenda,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-projects",
                            SidebarPane::Projects,
                            self.pane == SidebarPane::Projects,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-links",
                            SidebarPane::Links,
                            self.pane == SidebarPane::Links,
                            cx,
                        )),
                )
            })
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .when_some(self.follow_ups_message.clone(), |sidebar, message| {
                sidebar.child(
                    div()
                        .id("follow-ups-message")
                        .test_support()
                        .aria_label(message.clone())
                        .text_xs()
                        .text_color(danger)
                        .px_3()
                        .pb_2()
                        .child(message),
                )
            })
            .when(self.vault.is_some() && self.calendar.is_none(), |sidebar| {
                sidebar.child(
                    div()
                        .id("pane-hint")
                        .test_support()
                        .aria_label(self.pane.hint())
                        .border_t_1()
                        .border_color(border)
                        .px_3()
                        .py_1()
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(self.pane.hint()),
                )
            })
            // Hugging the trailing edge keeps the whole grab band inside the
            // panel; its hairline takes the place of the right border.
            // shortcut: pointer-only resize, add arrow keys on a focused
            // splitter when keyboard resizing is required.
            .child(
                resize_handle("sidebar-resize", Axis::Horizontal)
                    .inside(HandleEdge::Trailing)
                    .role(Role::Splitter)
                    .aria_label("Resize sidebar")
                    .on_double_click(cx.listener(|this, _, _, cx| {
                        this.set_sidebar_width(SIDEBAR_WIDTH, cx);
                    }))
                    .on_drag(SidebarResize, |drag, _, _, cx| cx.new(|_| drag.clone())),
            )
    }

    fn task_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.tasks {
            TaskList::Loading => empty_state("Loading tasks…", muted).into_any_element(),
            TaskList::Error(error) => div()
                .id("task-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            TaskList::Loaded(tasks) if tasks.is_empty() => {
                empty_state_hint("No tasks", "Write - [ ] in a note or press ctrl-n.", muted)
                    .into_any_element()
            }
            TaskList::Loaded(tasks) => {
                let mut rows = Vec::with_capacity(tasks.len());
                for (index, task) in tasks.iter().enumerate() {
                    rows.push(task_row(
                        index,
                        task,
                        self.task_selected == index,
                        &self.follow_ups,
                        cx,
                    ));
                }
                let list = div()
                    .id("task-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows);
                let message = self.task_message.as_ref().map(|message| {
                    div()
                        .id("task-message")
                        .test_support()
                        .aria_label(message.clone())
                        .px_3()
                        .py_1()
                        .text_xs()
                        .text_color(danger)
                        .child(message.clone())
                });
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .when_some(message, |body, message| body.child(message))
                    .child(list)
                    .into_any_element()
            }
        }
    }

    fn project_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.projects {
            ProjectState::Loading => empty_state("Loading projects…", muted).into_any_element(),
            ProjectState::Error(error) => div()
                .id("project-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            ProjectState::Loaded(list) if list.projects.is_empty() && list.errors.is_empty() => {
                empty_state_hint("No projects", "Add project frontmatter to a note.", muted)
                    .into_any_element()
            }
            ProjectState::Loaded(list) => {
                let mut rows = Vec::with_capacity(list.projects.len() + list.errors.len());
                for (index, record) in list.projects.iter().enumerate() {
                    rows.push(
                        project_row(index, record, self.project_selected == index, cx)
                            .into_any_element(),
                    );
                }
                for (index, error) in list.errors.iter().enumerate() {
                    let label = format!("{}: {}", error.path, error.error);
                    rows.push(
                        div()
                            .id(format!("project-error-{index}"))
                            .test_support()
                            .aria_label(label.clone())
                            .px_3()
                            .py_1()
                            .text_xs()
                            .text_color(danger)
                            .child(label)
                            .into_any_element(),
                    );
                }
                div()
                    .id("project-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            }
        }
    }

    fn link_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.backlinks {
            BacklinkLoad::Loading => empty_state("Loading links…", muted).into_any_element(),
            BacklinkLoad::Error(error) => div()
                .id("links-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            BacklinkLoad::Loaded(paths) if paths.is_empty() => {
                empty_state_hint("No backlinks", "No other note links here yet.", muted)
                    .into_any_element()
            }
            BacklinkLoad::Loaded(paths) => {
                let mut rows = Vec::with_capacity(paths.len());
                for (index, path) in paths.iter().enumerate() {
                    rows.push(backlink_row(
                        index,
                        path,
                        self.backlink_selected == index,
                        cx,
                    ));
                }
                div()
                    .id("backlink-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            }
        }
    }

    fn agenda_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.tasks {
            TaskList::Loading => empty_state("Loading agenda…", muted).into_any_element(),
            TaskList::Error(error) => div()
                .id("agenda-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            TaskList::Loaded(tasks) => {
                let groups = agenda_groups(tasks, jiff::ZonedDateTime::now().date());
                if groups.is_empty() {
                    return empty_state_hint(
                        "No tasks",
                        "Write - [ ] in a note or press ctrl-n.",
                        muted,
                    )
                    .into_any_element();
                }
                let mut children: Vec<AnyElement> = Vec::new();
                for group in groups {
                    children.push(
                        div()
                            .id(format!("agenda-group-{}", group.id))
                            .test_support()
                            .aria_label(group.label.clone())
                            .text_xs()
                            .text_color(muted)
                            .px_3()
                            .pt_2()
                            .pb_1()
                            .child(group.label)
                            .into_any_element(),
                    );
                    for index in group.tasks {
                        children.push(
                            task_row(
                                index,
                                &tasks[index],
                                self.task_selected == index,
                                &self.follow_ups,
                                cx,
                            )
                            .into_any_element(),
                        );
                    }
                }
                div()
                    .id("agenda-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(children)
                    .into_any_element()
            }
        }
    }

    fn calendar_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let background = theme.background;
        let foreground = theme.foreground;
        let accent = crate::theme::accent(theme);
        let active = theme.list_active;
        let hover = theme.list_hover;

        let Some(view) = &self.calendar else {
            return div().into_any_element();
        };
        let today = jiff::ZonedDateTime::now().date();
        let title = match view.span {
            CalendarSpan::Month => calendar_view::month_label(view.anchor),
            CalendarSpan::Week => calendar_view::week_label(&calendar_view::week_days(view.anchor)),
        };
        // The header buttons are pointer targets; repeat their keys here so the
        // whole calendar key path stays visible.
        let hint = "←→ day · ↑↓ week · m/w view · t today · n new · enter edit · i/e ics · r reload · esc close";
        let warning = match &view.data {
            CalendarLoad::Loaded(data) if !data.warnings.is_empty() => {
                let first = &data.warnings[0];
                Some(if data.warnings.len() == 1 {
                    first.clone()
                } else {
                    format!("{first} (+{} more)", data.warnings.len() - 1)
                })
            }
            _ => None,
        };

        let header = div()
            .flex()
            .flex_col()
            .bg(theme.sidebar)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(rems(2.125))
                    .gap_2()
                    .px_3()
                    .child(
                        div()
                            .id("calendar-prev")
                            .test_support()
                            .aria_label("Previous")
                            .flex()
                            .items_center()
                            .h(rems(1.5))
                            .px_2()
                            .hover(move |button| button.bg(hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.step_calendar(false, cx);
                            }))
                            .child(Icon::new(IconName::ChevronLeft).size(rems(0.875))),
                    )
                    .child(
                        div()
                            .id("calendar-title")
                            .test_support()
                            .aria_label(title.clone())
                            .text_sm()
                            .text_color(foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .id("calendar-next")
                            .test_support()
                            .aria_label("Next")
                            .flex()
                            .items_center()
                            .h(rems(1.5))
                            .px_2()
                            .hover(move |button| button.bg(hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.step_calendar(true, cx);
                            }))
                            .child(Icon::new(IconName::ChevronRight).size(rems(0.875))),
                    )
                    .child(
                        div()
                            .id("calendar-today")
                            .test_support()
                            .aria_label("Today")
                            .flex()
                            .items_center()
                            .h(rems(1.5))
                            .px_2()
                            .text_sm()
                            .hover(move |button| button.bg(hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.calendar_today(cx);
                            }))
                            .child("Today"),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("calendar-month")
                            .test_support()
                            .aria_label("Month")
                            .flex()
                            .items_center()
                            .h(rems(1.5))
                            .px_2()
                            .text_sm()
                            .when(view.span == CalendarSpan::Month, move |button| {
                                button.bg(active).text_color(foreground)
                            })
                            .hover(move |button| button.bg(hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.set_calendar_span(CalendarSpan::Month, cx);
                            }))
                            .child("Month"),
                    )
                    .child(
                        div()
                            .id("calendar-week")
                            .test_support()
                            .aria_label("Week")
                            .flex()
                            .items_center()
                            .h(rems(1.5))
                            .px_2()
                            .text_sm()
                            .when(view.span == CalendarSpan::Week, move |button| {
                                button.bg(active).text_color(foreground)
                            })
                            .hover(move |button| button.bg(hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.set_calendar_span(CalendarSpan::Week, cx);
                            }))
                            .child("Week"),
                    )
                    .child(
                        div()
                            .id("calendar-close")
                            .test_support()
                            .aria_label("Close calendar")
                            .flex()
                            .items_center()
                            .h(rems(1.5))
                            .px_2()
                            .text_sm()
                            .hover(move |button| button.bg(hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.close_calendar(window, cx);
                            }))
                            .child("Close"),
                    ),
            )
            .child(
                div()
                    .id("calendar-hint")
                    .test_support()
                    .aria_label(hint)
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .px_3()
                    .pb_1()
                    .child(hint),
            )
            .when_some(warning, |header, warning| {
                header.child(
                    div()
                        .id("calendar-warning")
                        .test_support()
                        .aria_label(warning.clone())
                        .text_xs()
                        .text_color(danger)
                        .px_3()
                        .pb_1()
                        .child(warning),
                )
            })
            .when_some(view.message.clone(), |header, message| {
                header.child(
                    div()
                        .id("calendar-message")
                        .test_support()
                        .aria_label(message.clone())
                        .text_xs()
                        .text_color(danger)
                        .px_3()
                        .pb_1()
                        .child(message),
                )
            })
            .when_some(view.notice.clone(), |header, notice| {
                header.child(
                    div()
                        .id("calendar-notice")
                        .test_support()
                        .aria_label(notice.clone())
                        .text_xs()
                        .text_color(accent)
                        .px_3()
                        .pb_1()
                        .child(notice),
                )
            });

        let body = match &view.data {
            CalendarLoad::Loading => {
                centered_message("calendar-loading", "Loading calendar…".to_owned(), muted)
                    .into_any_element()
            }
            CalendarLoad::Error(error) => {
                centered_message("calendar-error", error.clone(), danger).into_any_element()
            }
            CalendarLoad::Loaded(data) if data.missing => centered_message(
                "calendar-empty",
                format!("No calendar folder — create {CALENDAR_DIR}/ in the vault"),
                muted,
            )
            .into_any_element(),
            CalendarLoad::Loaded(data) => match view.span {
                CalendarSpan::Month => self.calendar_month(data, view, today, cx),
                CalendarSpan::Week => self.calendar_week(data, view, today, cx),
            },
        };

        div()
            .id("calendar")
            .test_support()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .relative()
            .flex()
            .flex_col()
            .bg(background)
            .child(header)
            .child(body)
            .when(self.calendar_editor.is_some(), |pane| {
                pane.child(self.calendar_editor_view(cx))
            })
            .into_any_element()
    }

    fn calendar_month(
        &self,
        data: &CalendarData,
        view: &CalendarView,
        today: jiff::civil::Date,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let mut weekday_header = Vec::with_capacity(7);
        for label in calendar_view::WEEKDAYS {
            weekday_header.push(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(muted)
                    .text_center()
                    .child(label),
            );
        }
        let days = calendar_view::month_days(view.anchor);
        let mut weeks = Vec::with_capacity(6);
        for week in days.chunks(7) {
            let mut cells = Vec::with_capacity(7);
            for date in week {
                cells.push(self.calendar_day(*date, data, view, today, cx));
            }
            weeks.push(div().flex_1().min_h_0().flex().children(cells));
        }
        div()
            .id("calendar-month-grid")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(div().flex().py_1().children(weekday_header))
            .children(weeks)
            .into_any_element()
    }

    fn calendar_week(
        &self,
        data: &CalendarData,
        view: &CalendarView,
        today: jiff::civil::Date,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let border = theme.border;
        let active = theme.list_active;
        let hover = theme.list_hover;
        let accent = crate::theme::accent(theme);
        let days = calendar_view::week_days(view.anchor);
        let mut columns = Vec::with_capacity(7);
        for (index, day) in days.iter().enumerate() {
            let date = *day;
            let selected = date == view.anchor;
            let is_today = date == today;
            let mut children: Vec<AnyElement> = Vec::new();
            for (item_index, item) in data.events_on(date).enumerate() {
                children.push(calendar_pill(
                    format!("calendar-event-{date}-{index}-{item_index}"),
                    item,
                    cx,
                ));
            }
            columns.push(
                div()
                    .id(format!("calendar-day-{date}"))
                    .test_support()
                    .aria_label(date.to_string())
                    .aria_selected(selected)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .border_r_1()
                    .border_color(border)
                    .p_2()
                    .when(selected, |column| column.bg(active))
                    .hover(move |column| column.bg(hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.select_calendar_day(date, cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(calendar_view::WEEKDAYS[index]),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .when(is_today, move |label| label.text_color(accent))
                                    .child(date.day().to_string()),
                            ),
                    )
                    .child(
                        div()
                            .id(format!("calendar-week-events-{date}"))
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .overflow_y_scroll()
                            .children(children),
                    ),
            );
        }
        div()
            .id("calendar-week-grid")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .children(columns)
            .into_any_element()
    }

    fn calendar_day(
        &self,
        date: jiff::civil::Date,
        data: &CalendarData,
        view: &CalendarView,
        today: jiff::civil::Date,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let border = theme.border;
        let active = theme.list_active;
        let hover = theme.list_hover;
        let accent = crate::theme::accent(theme);
        let foreground = theme.foreground;
        let selected = date == view.anchor;
        let is_today = date == today;
        let in_month = date.month() == view.anchor.month() && date.year() == view.anchor.year();
        let items = data.events_on(date).collect::<Vec<_>>();

        let mut children: Vec<AnyElement> = Vec::new();
        children.push(
            div()
                .flex()
                .flex_shrink_0()
                .justify_end()
                .child(
                    div()
                        .text_xs()
                        .when(!in_month, |number| number.text_color(muted))
                        .when(is_today, move |number| number.text_color(accent))
                        .child(date.day().to_string()),
                )
                .into_any_element(),
        );
        // A month cell has room for two event lines plus the day number; when
        // more events exist, one line stays and the rest get a week link.
        let shown = if items.len() > 2 { 1 } else { items.len() };
        for (index, item) in items.iter().take(shown).enumerate() {
            children.push(calendar_pill(
                format!("calendar-event-{date}-{index}"),
                item,
                cx,
            ));
        }
        if items.len() > shown {
            let extra = items.len() - shown;
            children.push(
                div()
                    .id(format!("calendar-more-{date}"))
                    .test_support()
                    .role(Role::Button)
                    .aria_label(format!("+{extra} more"))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .text_xs()
                    .text_color(accent)
                    .hover(move |more| more.text_color(foreground))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.select_calendar_day(date, cx);
                        this.set_calendar_span(CalendarSpan::Week, cx);
                    }))
                    .child(format!("+{extra} more"))
                    .into_any_element(),
            );
        }

        div()
            .id(format!("calendar-day-{date}"))
            .test_support()
            .aria_label(date.to_string())
            .aria_selected(selected)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .border_1()
            .border_color(border)
            .px_1()
            .py(px(1.))
            .line_height(relative(1.1))
            .overflow_hidden()
            .text_color(foreground)
            .when(selected, |day| day.bg(active))
            .hover(move |day| day.bg(hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.select_calendar_day(date, cx);
            }))
            .children(children)
            .into_any_element()
    }

    fn project_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let foreground = theme.foreground;

        let Some(record) = self.open_project_record() else {
            return centered_message("project-missing", "No project open".to_owned(), muted)
                .into_any_element();
        };
        let project = &record.project;
        let mut views = div().flex().items_center().gap_1();
        for (view, label) in [
            (ProjectView::List, "List"),
            (ProjectView::Board, "Board"),
            (ProjectView::Timeline, "Timeline"),
        ] {
            let active = self.project_view == view;
            views = views.child(
                div()
                    .id(format!("project-view-{}", label.to_lowercase()))
                    .test_support()
                    .aria_label(label)
                    .aria_selected(active)
                    .h(rems(1.5))
                    .px_2()
                    .text_sm()
                    .when(active, |button| button.bg(theme.list_active))
                    .hover(move |button| button.bg(theme.list_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.project_view = view;
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        let hint = match self.project_view {
            ProjectView::Timeline => {
                "e edit note · r refresh repos · v view · enter open task · ←→ months · esc close"
            }
            _ => "e edit note · r refresh repos · v view · enter open task · esc close",
        };
        let mut children: Vec<AnyElement> = vec![
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("project-title")
                                .test_support()
                                .aria_label(project.title.clone())
                                .text_sm()
                                .text_color(foreground)
                                .child(project.title.clone()),
                        )
                        .child(div().flex_1())
                        .child(views),
                )
                .child(
                    div()
                        .id("project-status")
                        .test_support()
                        .aria_label(project.status.clone())
                        .text_sm()
                        .text_color(muted)
                        .child(format!("{} · {}", project.status, record.path)),
                )
                .child(
                    div()
                        .id("project-hint")
                        .test_support()
                        .aria_label(hint)
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(hint),
                )
                .into_any_element(),
        ];
        if !project.owners.is_empty() {
            let owners = project.owners.join(", ");
            children.push(
                div()
                    .id("project-owners")
                    .test_support()
                    .aria_label(owners.clone())
                    .text_sm()
                    .text_color(foreground)
                    .child(format!("Owners: {owners}"))
                    .into_any_element(),
            );
        }

        match self.project_view {
            ProjectView::List => {
                children.extend(self.milestone_section(project, muted, foreground));
                children.extend(self.repo_section(record, project, muted, danger, foreground));
                children.extend(self.task_section(cx));
            }
            ProjectView::Board => {
                children.extend(self.milestone_section(project, muted, foreground));
                children.extend(self.repo_section(record, project, muted, danger, foreground));
                children.push(self.board_section(cx));
            }
            ProjectView::Timeline => {
                children.extend(self.repo_section(record, project, muted, danger, foreground));
                children.push(self.timeline_section(project, muted, foreground, theme.list_active));
                children.extend(self.task_section(cx));
            }
        }

        div()
            .id("project-dashboard")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_3()
            .overflow_y_scroll()
            .children(children)
            .into_any_element()
    }

    fn milestone_section(
        &self,
        project: &Project,
        muted: Hsla,
        foreground: Hsla,
    ) -> Vec<AnyElement> {
        let mut rows = vec![
            div()
                .text_xs()
                .text_color(muted)
                .child("Milestones")
                .into_any_element(),
        ];
        if project.milestones.is_empty() {
            rows.push(
                div()
                    .id("project-no-milestones")
                    .text_xs()
                    .text_color(muted)
                    .child("No milestones")
                    .into_any_element(),
            );
            return rows;
        }
        for (index, milestone) in project.milestones.iter().enumerate() {
            let marker = if milestone.done { "[x]" } else { "[ ]" };
            let due = milestone
                .due
                .map(|due| format!(" · due {due}"))
                .unwrap_or_default();
            let label = format!("{marker} {}{due}", milestone.name);
            rows.push(
                div()
                    .id(format!("project-milestone-{index}"))
                    .test_support()
                    .aria_label(label.clone())
                    .text_sm()
                    .text_color(if milestone.done { muted } else { foreground })
                    .child(label)
                    .into_any_element(),
            );
        }
        rows
    }

    fn repo_section(
        &self,
        record: &ProjectRecord,
        project: &Project,
        muted: Hsla,
        danger: Hsla,
        foreground: Hsla,
    ) -> Vec<AnyElement> {
        let mut rows = vec![
            div()
                .text_xs()
                .text_color(muted)
                .child("Repositories")
                .into_any_element(),
        ];
        if project.repos.is_empty() {
            rows.push(
                div()
                    .id("project-no-repos")
                    .text_xs()
                    .text_color(muted)
                    .child("No repositories")
                    .into_any_element(),
            );
            return rows;
        }
        let loaded = match &self.repo_load {
            RepoLoad::Loaded(views)
                if self.repo_project.as_deref() == Some(record.path.as_str()) =>
            {
                Some(views.as_slice())
            }
            _ => None,
        };
        for (index, declared) in project.repos.iter().enumerate() {
            let view =
                loaded.and_then(|views| views.iter().find(|view| &view.declared == declared));
            let mut row = div()
                .id(format!("project-repo-{index}"))
                .test_support()
                .aria_label(declared.clone())
                .flex()
                .flex_col()
                .min_w_0()
                .text_sm()
                .text_color(foreground)
                .child(div().truncate().child(declared.clone()));
            match view {
                Some(view) => {
                    let (label, color) = match &view.result {
                        Ok(snapshot) => (repo_summary(snapshot), muted),
                        Err(error) => (format!("{}: {error}", view.path), danger),
                    };
                    row = row.child(
                        div()
                            .id(format!("project-repo-{index}-status"))
                            .test_support()
                            .aria_label(label.clone())
                            .truncate()
                            .text_xs()
                            .text_color(color)
                            .child(label),
                    );
                    if let Ok(snapshot) = &view.result {
                        for (commit_index, commit) in snapshot.commits.iter().enumerate() {
                            let label = format!(
                                "{} {} — {}, {}",
                                commit.id, commit.summary, commit.author, commit.time
                            );
                            row = row.child(
                                div()
                                    .id(format!("project-repo-{index}-commit-{commit_index}"))
                                    .test_support()
                                    .aria_label(label.clone())
                                    .truncate()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(label),
                            );
                        }
                    }
                }
                None => {
                    let label = if matches!(self.repo_load, RepoLoad::Loading) {
                        "Reading git status…"
                    } else {
                        "Not loaded; press r"
                    };
                    row = row.child(
                        div()
                            .id(format!("project-repo-{index}-status"))
                            .test_support()
                            .aria_label(label)
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(label),
                    );
                }
            }
            rows.push(row.into_any_element());
        }
        rows
    }

    fn task_section(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let mut rows = vec![
            div()
                .text_xs()
                .text_color(muted)
                .child("Tasks")
                .into_any_element(),
        ];
        match &self.tasks {
            TaskList::Loading => rows.push(
                div()
                    .id("project-tasks-loading")
                    .text_xs()
                    .text_color(muted)
                    .child("Loading tasks…")
                    .into_any_element(),
            ),
            TaskList::Error(error) => rows.push(
                div()
                    .id("project-task-error")
                    .test_support()
                    .aria_label(error.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(error.clone())
                    .into_any_element(),
            ),
            TaskList::Loaded(tasks) => {
                let visible = self.project_task_indices();
                if visible.is_empty() {
                    rows.push(
                        div()
                            .id("project-no-tasks")
                            .text_xs()
                            .text_color(muted)
                            .child("No tasks for this project")
                            .into_any_element(),
                    );
                }
                for index in visible {
                    rows.push(
                        task_row(
                            index,
                            &tasks[index],
                            self.project_task_selected == index,
                            &self.follow_ups,
                            cx,
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        rows
    }

    fn board_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let TaskList::Loaded(tasks) = &self.tasks else {
            return match &self.tasks {
                TaskList::Loading => div()
                    .id("project-board-loading")
                    .text_xs()
                    .text_color(muted)
                    .child("Loading tasks…")
                    .into_any_element(),
                TaskList::Error(error) => div()
                    .id("project-board-error")
                    .test_support()
                    .aria_label(error.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(error.clone())
                    .into_any_element(),
                TaskList::Loaded(_) => unreachable!(),
            };
        };

        let visible = self.project_task_indices();
        if visible.is_empty() {
            return div()
                .id("project-board")
                .test_support()
                .child(
                    div()
                        .id("project-board-empty")
                        .test_support()
                        .aria_label("No tasks for this project")
                        .text_xs()
                        .text_color(muted)
                        .child("No tasks for this project"),
                )
                .into_any_element();
        }
        let columns = [
            ("todo", "Todo"),
            ("done", "Done"),
            ("cancelled", "Cancelled"),
        ];
        let mut column_rows = Vec::with_capacity(columns.len());
        for (status, label) in columns {
            let indices: Vec<usize> = visible
                .iter()
                .copied()
                .filter(|&index| tasks[index].status == status)
                .collect();
            let count = count_label(indices.len(), "task");
            let mut cards = Vec::with_capacity(indices.len() + 1);
            if indices.is_empty() {
                cards.push(
                    div()
                        .id(format!("project-board-{status}-empty"))
                        .text_xs()
                        .text_color(muted)
                        .child("No tasks")
                        .into_any_element(),
                );
            }
            for index in indices {
                cards.push(
                    project_card(
                        index,
                        &tasks[index],
                        self.project_task_selected == index,
                        &self.follow_ups,
                        cx,
                    )
                    .into_any_element(),
                );
            }
            column_rows.push(
                div()
                    .id(format!("project-board-{status}"))
                    .test_support()
                    .aria_label(format!("{label} · {count}"))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{label} · {count}")),
                    )
                    .children(cards)
                    .into_any_element(),
            );
        }
        div()
            .id("project-board")
            .test_support()
            .flex()
            .items_start()
            .gap_3()
            .children(column_rows)
            .into_any_element()
    }

    fn timeline_section(
        &self,
        project: &Project,
        muted: Hsla,
        foreground: Hsla,
        selected_background: Hsla,
    ) -> AnyElement {
        let dated = dated_milestone_indices(project);
        if project.milestones.is_empty() {
            return div()
                .id("project-timeline")
                .test_support()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .id("timeline-empty")
                        .test_support()
                        .aria_label("No milestones")
                        .text_xs()
                        .text_color(muted)
                        .child("No milestones"),
                )
                .into_any_element();
        }

        let months = timeline_months(self.timeline_anchor);
        let mut columns = Vec::with_capacity(months.len());
        for month in months {
            let id = format!("{}-{:02}", month.year(), month.month());
            let label = month.strftime("%b %Y").to_string();
            let mut milestones = Vec::new();
            for &index in &dated {
                let milestone = &project.milestones[index];
                let Some(due) = milestone.due else {
                    continue;
                };
                if due.first_of_month() != month {
                    continue;
                }
                let marker = if milestone.done { "[x]" } else { "[ ]" };
                let text = format!("{marker} {}", milestone.name);
                let selected = self.project_milestone_selected == index;
                milestones.push(
                    div()
                        .id(format!("timeline-milestone-{index}"))
                        .test_support()
                        .aria_selected(selected)
                        .aria_label(format!("{text} · due {due}"))
                        .px_2()
                        .py_1()
                        .text_sm()
                        .text_color(if milestone.done { muted } else { foreground })
                        .when(selected, |item| item.bg(selected_background))
                        .child(text)
                        .into_any_element(),
                );
            }
            columns.push(
                div()
                    .id(format!("timeline-month-{id}"))
                    .test_support()
                    .aria_label(label.clone())
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child(label))
                    .children(milestones)
                    .into_any_element(),
            );
        }

        let undated: Vec<AnyElement> = project
            .milestones
            .iter()
            .enumerate()
            .filter(|(_, milestone)| milestone.due.is_none())
            .map(|(index, milestone)| {
                let marker = if milestone.done { "[x]" } else { "[ ]" };
                let label = format!("{marker} {}", milestone.name);
                div()
                    .id(format!("timeline-undated-{index}"))
                    .test_support()
                    .aria_label(label.clone())
                    .aria_selected(self.project_milestone_selected == index)
                    .text_sm()
                    .text_color(if milestone.done { muted } else { foreground })
                    .child(label)
                    .into_any_element()
            })
            .collect();

        div()
            .id("project-timeline")
            .test_support()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().items_start().gap_3().children(columns))
            .when(!undated.is_empty(), |timeline| {
                timeline.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(muted).child("No date"))
                        .children(undated),
                )
            })
            .into_any_element()
    }

    fn content(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = if self.tabs.is_empty() {
            None
        } else {
            Some(self.tab_strip(window, cx))
        };
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let background = theme.background;
        let foreground = theme.foreground;
        let accent = crate::theme::accent(theme);
        let hover = theme.list_hover;
        let dirty = self.is_dirty(cx);

        let body = if self.calendar.is_some() {
            self.calendar_content(cx)
        } else if self.pane == SidebarPane::Projects && self.project_open.is_some() {
            self.project_content(cx)
        } else {
            match (&self.vault, self.active_tab()) {
                (None, _) => centered_hint_message(
                    "content",
                    "Open a vault to begin".to_owned(),
                    "Pass a vault folder as the first argument.".to_owned(),
                    muted,
                )
                .into_any_element(),
                (Some(_), None) => centered_hint_message(
                    "content-empty",
                    "No note open".to_owned(),
                    "ctrl-p switcher · ctrl-shift-f search".to_owned(),
                    muted,
                )
                .into_any_element(),
                (Some(_), Some(note)) => {
                    let path = note.path.clone();
                    let message = note.message.clone();
                    let conflict = note.conflict;
                    let mode = if note.preview { PREVIEW_MODE } else { RAW_MODE };
                    let body = match &note.body {
                        NoteBody::Loading => {
                            centered_message("note-loading", "Loading note…".to_owned(), muted)
                                .into_any_element()
                        }
                        NoteBody::Error(error) => {
                            centered_message("note-error", error.clone(), danger).into_any_element()
                        }
                        NoteBody::Loaded { .. } if note.preview => div()
                            .id("note-preview")
                            .test_support()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(rems(47.5))
                                    .min_h_0()
                                    .px_8()
                                    .py_6()
                                    .child(TextView::new(&note.preview_state).scrollable(true)),
                            )
                            .into_any_element(),
                        NoteBody::Loaded { editor, .. } => div()
                            .id("note-editor")
                            .test_support()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .px_3()
                            .py_2()
                            .child(
                                Textarea::new(editor)
                                    .appearance(false)
                                    .bordered(false)
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(rems(0.875))
                                    .h_full(),
                            )
                            .into_any_element(),
                    };
                    let (dir, file) = match path.rsplit_once('/') {
                        Some((dir, file)) => (Some(dir.to_owned()), file.to_owned()),
                        None => (None, path.clone()),
                    };
                    let header = div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .h(rems(2.125))
                                .bg(theme.sidebar)
                                .border_b_1()
                                .border_color(border)
                                .child(
                                    div()
                                        .h_full()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .pl_3()
                                        .pr_4()
                                        .child(
                                            div()
                                                .id("note-path")
                                                .test_support()
                                                .aria_label(path)
                                                .flex()
                                                .items_center()
                                                .max_w(rems(26.25))
                                                .truncate()
                                                .text_sm()
                                                .when_some(dir, |label, dir| {
                                                    label.child(
                                                        div()
                                                            .text_color(muted)
                                                            .child(format!("{dir}/")),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .text_color(foreground)
                                                        .child(file.clone()),
                                                ),
                                        )
                                        .when(dirty, |tab| {
                                            tab.child(
                                                div()
                                                    .id("note-dirty")
                                                    .test_support()
                                                    .aria_label("unsaved")
                                                    .size(rems(0.375))
                                                    .bg(accent),
                                            )
                                        }),
                                )
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .id("note-mode")
                                        .role(Role::Button)
                                        .test_support()
                                        .aria_label(mode)
                                        .flex()
                                        .items_center()
                                        .h_full()
                                        .px_3()
                                        .border_l_1()
                                        .border_color(border)
                                        .text_xs()
                                        .text_color(muted)
                                        .cursor_pointer()
                                        .hover(move |button| {
                                            button.bg(hover).text_color(foreground)
                                        })
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.toggle_preview(&TogglePreview, window, cx);
                                            },
                                        ))
                                        .child(mode),
                                ),
                        )
                        .when_some(message, |this, message| {
                            this.child(
                                div()
                                    .id("note-message")
                                    .test_support()
                                    .aria_label(message.clone())
                                    .px_3()
                                    .py_1()
                                    .border_b_1()
                                    .border_color(border)
                                    .text_xs()
                                    .text_color(danger)
                                    .child(message),
                            )
                        })
                        .when(
                            self.pending_replace
                                .as_ref()
                                .is_some_and(|pending| Some(pending.tab) == self.active),
                            |this| this.child(self.pending_replace_prompt(cx)),
                        )
                        .when(conflict, |this| {
                            this.child(
                                div()
                                    .id("note-conflict")
                                    .test_support()
                                    .aria_label("File changed on disk")
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .px_3()
                                    .py_1()
                                    .border_b_1()
                                    .border_color(border)
                                    .text_xs()
                                    .text_color(danger)
                                    .child("File changed on disk")
                                    .child(
                                        div()
                                            .id("note-reload")
                                            .test_support()
                                            .aria_label("Reload")
                                            .px_2()
                                            .text_color(accent)
                                            .hover(move |button| button.bg(hover))
                                            .on_click(cx.listener(Self::reload_note))
                                            .child("Reload"),
                                    )
                                    .child(
                                        div()
                                            .id("note-overwrite")
                                            .test_support()
                                            .aria_label("Overwrite")
                                            .px_2()
                                            .text_color(accent)
                                            .hover(move |button| button.bg(hover))
                                            .on_click(cx.listener(Self::overwrite_note))
                                            .child("Overwrite"),
                                    ),
                            )
                        });
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .child(header)
                        .child(body)
                        .into_any_element()
                }
            }
        };

        div()
            .id("content-pane")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(background)
            .when_some(tabs, |this, tabs| this.child(tabs))
            .child(body)
    }

    fn tab_strip(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let accent = crate::theme::accent(theme);
        let paths: Vec<&str> = self.tabs.iter().map(|tab| tab.path.as_str()).collect();
        let labels = tab_labels(&paths);
        let selected = (!self.is_dashboard_open()).then_some(self.active).flatten();
        let tabs = self.tabs.iter().enumerate().map(|(index, tab)| {
            let dirty = tab.is_dirty(cx);
            let label = labels[index].clone();
            let mut item = Tab::new()
                .label(label)
                .aria_label(format!(
                    "{}{}",
                    tab.path,
                    if dirty { " (unsaved)" } else { "" }
                ))
                .selected(Some(index) == selected)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.activate_tab(index, window, cx);
                }));
            if dirty {
                item = item.prefix(
                    div()
                        .id(format!("tab-dirty:{}", tab.path))
                        .test_support()
                        .aria_label("unsaved")
                        .size(rems(0.375))
                        .mr_1()
                        .bg(accent),
                );
            }
            item.suffix(
                Button::new(format!("tab-close:{}", tab.path))
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(IconName::Close))
                    .accessibility_label(format!(
                        "Close {}{}",
                        tab.path,
                        if dirty { " (unsaved)" } else { "" }
                    ))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.close_tab(index, window, cx);
                    })),
            )
        });
        let mut bar = TabBar::new("note-tabs")
            .menu(true)
            .max_width(rems(15.).to_pixels(window.rem_size()))
            .track_scroll(&self.tab_scroll)
            .h(rems(2.125))
            .bg(theme.sidebar)
            .children(tabs);
        if let Some(selected) = selected {
            bar = bar.selected_index(selected);
        }
        bar.into_any_element()
    }

    fn pending_replace_prompt(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(pending) = &self.pending_replace else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let question = format!(
            "Save changes to {} before opening {}?",
            self.tabs
                .get(pending.tab)
                .map_or("the active note", |tab| tab.path.as_str()),
            pending.target
        );
        div()
            .id("replace-prompt")
            .test_support()
            .aria_label(question.clone())
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(theme.foreground)
            .child(div().flex_1().min_w_0().child(question))
            .child(
                Button::new("replace-save")
                    .label("Save")
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.save_dirty_prompt(window, cx);
                    })),
            )
            .child(
                Button::new("replace-discard")
                    .label("Discard")
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.discard_dirty_prompt(window, cx);
                    })),
            )
            .child(
                Button::new("replace-cancel")
                    .label("Cancel")
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.cancel_dirty_prompt(window, cx);
                    })),
            )
            .into_any_element()
    }

    fn palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(palette) = &self.palette else {
            return div().into_any_element();
        };
        let overlay = cx.theme().overlay;
        let confirm = cx.entity().downgrade();
        let on_query = confirm.clone();
        let cancel = confirm.clone();
        let empty_status = palette.status.clone();

        let command = match palette.mode {
            PaletteMode::Notes => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Go to a note")
                .items(palette.ranked.iter().map(|path| {
                    let path = path.clone();
                    let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
                    let dir = path
                        .strip_suffix(&name)
                        .filter(|dir| !dir.is_empty())
                        .map(str::to_owned);
                    CommandItem::new().label(path).child(move |_, cx| {
                        let mut row = div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .whitespace_nowrap();
                        if let Some(dir) = &dir {
                            row = row.child(
                                div()
                                    .flex_none()
                                    .max_w(relative(0.6))
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(dir.clone()),
                            );
                        }
                        row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(cx.theme().foreground)
                                .child(name.clone()),
                        )
                        .into_any_element()
                    })
                }))
                .on_query(move |query, _, cx| {
                    let query = query.to_owned();
                    let _ = on_query.update(cx, |shell, cx| shell.rank_notes(&query, cx));
                })
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
            PaletteMode::Search => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Search notes")
                .items(palette.hits.iter().enumerate().map(|(row, hit)| {
                    let title = hit.title.clone();
                    let path = hit.path.clone();
                    // FTS snippets keep source newlines; one line keeps the row compact.
                    let snippet = hit.snippet.split_whitespace().collect::<Vec<_>>().join(" ");
                    let id = format!("search-hit-{row}");
                    CommandItem::new().label(title.clone()).child(move |_, cx| {
                        div()
                            .id(id.clone())
                            .test_support()
                            .aria_label(format!("{title} · {path} · {snippet}"))
                            .flex()
                            .flex_col()
                            .child(div().text_sm().child(title.clone()))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(path.clone()),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(snippet.clone()),
                            )
                            .into_any_element()
                    })
                }))
                .on_query(move |query, window, cx| {
                    let query = query.to_owned();
                    let _ = on_query.update(cx, |shell, cx| shell.run_search(&query, window, cx));
                })
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                })
                .empty(move |state, _, cx| {
                    let message = if let Some(status) = &empty_status {
                        status.clone()
                    } else if state.query(cx).is_empty() {
                        "Type to search notes".to_owned()
                    } else {
                        "No results found.".to_owned()
                    };
                    div()
                        .id("search-empty")
                        .test_support()
                        .aria_label(message.clone())
                        .py_6()
                        .w_full()
                        .text_center()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(message)
                }),
            PaletteMode::Commands => Command::new(&palette.state)
                .placeholder("Run a command")
                .items(
                    COMMANDS
                        .iter()
                        .map(|label| CommandItem::new().label(*label)),
                )
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
            PaletteMode::NewNote => Command::new(&palette.state)
                .filterable(false)
                .placeholder("New note name")
                .items([CommandItem::new().label("Create note")])
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
            PaletteMode::Capture => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Capture a task in Inbox.md")
                .items([CommandItem::new().label("Add to Inbox.md")])
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
            PaletteMode::ImportIcs => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Path to an .ics file to import")
                .items([CommandItem::new().label("Import file")])
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
            PaletteMode::ExportIcs => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Path for the exported .ics file")
                .items([CommandItem::new().label("Export calendar")])
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
        };
        let footer = match palette.mode {
            PaletteMode::NewNote => self
                .new_note_message
                .clone()
                .map(|message| ("new-note-message", message, true)),
            PaletteMode::Capture => self
                .capture_message
                .clone()
                .map(|message| ("capture-message", message, true)),
            PaletteMode::ImportIcs | PaletteMode::ExportIcs => self
                .ics_message
                .clone()
                .map(|message| ("ics-message", message, true)),
            PaletteMode::Search if !palette.hits.is_empty() => palette
                .status
                .clone()
                .map(|status| ("search-status", status, false)),
            _ => None,
        };
        let command = if let Some((id, message, danger)) = footer {
            command.footer(move |_, _, cx| {
                div()
                    .id(id)
                    .test_support()
                    .aria_label(message.clone())
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .px_3()
                    .py_2()
                    .text_xs()
                    .text_color(if danger {
                        cx.theme().danger_foreground
                    } else {
                        cx.theme().muted_foreground
                    })
                    .child(message.clone())
            })
        } else {
            command
        };

        div()
            .id("palette")
            .test_support()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(rems(4.5))
            .bg(overlay)
            .on_action(cx.listener(Self::dismiss_palette))
            .child(
                div()
                    .w(rems(37.5))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .child(command),
            )
            .into_any_element()
    }

    fn status_bar(&self, cx: &App) -> impl IntoElement {
        // Each count already names its pane; repeating the pane label here would
        // say "Notes · 9 notes". The sidebar toolbar marks the active pane.
        let mut cells = if let Some(view) = &self.calendar {
            vec![match &view.data {
                CalendarLoad::Loaded(data) => count_label(data.items.len(), "event"),
                _ => "Calendar".to_owned(),
            }]
        } else {
            match &self.vault {
                Some(vault) => match self.pane {
                    SidebarPane::Notes => {
                        let mut cells = vec![note_count(vault.notes.len())];
                        if let Some(NoteView {
                            body: NoteBody::Loaded { editor, .. },
                            ..
                        }) = self.active_tab()
                        {
                            let text = editor.read(cx).value();
                            cells.push(count_label(text.split_whitespace().count(), "word"));
                            cells.push(count_label(text.chars().count(), "char"));
                        }
                        cells
                    }
                    SidebarPane::Tasks => vec![match &self.tasks {
                        TaskList::Loaded(tasks) => count_label(tasks.len(), "task"),
                        _ => self.pane.label().to_owned(),
                    }],
                    SidebarPane::Agenda => vec![match &self.tasks {
                        TaskList::Loaded(tasks) => {
                            let open = tasks
                                .iter()
                                .filter(|task| task.status == TaskStatus::Todo.as_str())
                                .count();
                            count_label(open, "open task")
                        }
                        _ => self.pane.label().to_owned(),
                    }],
                    SidebarPane::Projects => vec![match &self.projects {
                        ProjectState::Loaded(list) => count_label(list.projects.len(), "project"),
                        _ => self.pane.label().to_owned(),
                    }],
                    SidebarPane::Links => vec![match &self.backlinks {
                        BacklinkLoad::Loaded(paths) => count_label(paths.len(), "link"),
                        _ => self.pane.label().to_owned(),
                    }],
                },
                None => vec!["No vault open".to_owned()],
            }
        };
        let dirty_tabs = self.tabs.iter().filter(|tab| tab.is_dirty(cx)).count();
        if dirty_tabs == 1 {
            cells.push("unsaved".to_owned());
        } else if dirty_tabs > 1 {
            cells.push(count_label(dirty_tabs, "unsaved tab"));
        }
        let percent = (self.zoom * 100.0).round() as i32;
        let zoom = (percent != 100).then(|| format!("{percent}%"));
        let border = cx.theme().status_bar_border;
        // Each fact is a cell cut by a full-height hairline, so the bar snaps to
        // the same 26px grid as the rows above it.
        let mut bar = StatusBar::new().h(rems(1.625)).py_0().px_0().left(
            div()
                .id("status-vault")
                .aria_label(cells.join(" · "))
                .test_support()
                .flex()
                .h_full()
                .items_center()
                .children(cells.into_iter().enumerate().map(|(index, cell)| {
                    div()
                        .h_full()
                        .flex()
                        .items_center()
                        .px_3()
                        .when(index > 0, |cell| cell.border_l_1().border_color(border))
                        .child(cell)
                })),
        );
        if let Some(zoom) = zoom {
            bar = bar.right(
                div()
                    .id("status-zoom")
                    .aria_label(zoom.clone())
                    .test_support()
                    .h_full()
                    .flex()
                    .items_center()
                    .px_3()
                    .border_l_1()
                    .border_color(border)
                    .child(zoom),
            );
        }
        div()
            .id("status")
            .role(Role::Status)
            .test_support()
            .child(bar)
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(background)
            .text_color(foreground)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.palette.is_some() || !this.focus.is_focused(window) {
                    return;
                }
                if this.open_menu.is_some() {
                    if event.keystroke.key == "escape" {
                        this.open_menu = None;
                        cx.notify();
                    }
                    return;
                }
                // The event form is modal: only Escape closes it; everything else is
                // for its inputs (or ignored when the shell holds focus).
                if this.calendar_editor.is_some() {
                    if event.keystroke.key == "escape" {
                        this.close_calendar_editor(window, cx);
                    }
                    return;
                }
                if this.calendar.is_some() {
                    this.calendar_key(&event.keystroke.key, window, cx);
                    return;
                }
                if this.pane == SidebarPane::Projects {
                    if this.project_open.is_some() {
                        match event.keystroke.key.as_str() {
                            "escape" => this.close_project(window, cx),
                            "e" => this.open_project_note(window, cx),
                            "enter" => this.open_project_task(window, cx),
                            "r" => this.load_repos(window, cx),
                            "v" => this.cycle_project_view(cx),
                            "left" | "[" => this.shift_timeline(-1, cx),
                            "right" | "]" => this.shift_timeline(1, cx),
                            key @ ("up" | "down" | "home" | "end")
                                if this.project_view == ProjectView::Timeline =>
                            {
                                this.move_milestone_selection(key, cx)
                            }
                            key => this.move_project_task_selection(key, cx),
                        }
                    } else {
                        match event.keystroke.key.as_str() {
                            "escape" => this.show_notes(window, cx),
                            "enter" => {
                                let index = this.project_selected;
                                this.open_project(index, window, cx);
                            }
                            key => this.move_project_selection(key, cx),
                        }
                    }
                    return;
                }
                if this.pane == SidebarPane::Links {
                    match event.keystroke.key.as_str() {
                        "escape" => this.show_notes(window, cx),
                        "enter" => this.open_backlink(this.backlink_selected, window, cx),
                        key => this.move_backlink_selection(key, cx),
                    }
                    return;
                }
                if matches!(this.pane, SidebarPane::Tasks | SidebarPane::Agenda) {
                    if event.keystroke.key == "escape" {
                        this.show_notes(window, cx);
                    } else if event.keystroke.key == "space" {
                        this.toggle_task(this.task_selected, window, cx);
                    } else if event.keystroke.key == "enter" {
                        this.open_task(this.task_selected, window, cx);
                    } else {
                        this.move_task_selection(&event.keystroke.key, cx);
                    }
                    return;
                }
                // Enter opens the selected note; while typing, the editor's own
                // bindings handle Enter as a newline.
                if event.keystroke.key == "enter" {
                    match this.vault.as_ref().and_then(|vault| vault.selected) {
                        Some(index) => {
                            this.select(index, window, cx);
                        }
                        None => this.focus_editor(window, cx),
                    }
                    return;
                }
                this.move_selection(&event.keystroke.key, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenNotes, window, cx| {
                this.open_palette(PaletteMode::Notes, window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenCommands, window, cx| {
                this.open_palette(PaletteMode::Commands, window, cx)
            }))
            .on_action(cx.listener(Self::open_search))
            .on_action(cx.listener(Self::reload_notes))
            .on_action(cx.listener(Self::show_notes_action))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::zoom_reset))
            .on_action(cx.listener(Self::new_note_prompt))
            .on_action(cx.listener(Self::save_note))
            .on_action(cx.listener(Self::open_link))
            .on_action(cx.listener(Self::open_in_new_tab))
            .on_action(cx.listener(Self::toggle_preview))
            .on_action(cx.listener(Self::toggle_tasks))
            .on_action(cx.listener(Self::toggle_agenda))
            .on_action(cx.listener(Self::toggle_projects))
            .on_action(cx.listener(Self::refresh_follow_ups))
            .on_action(cx.listener(Self::toggle_calendar))
            .on_action(cx.listener(Self::quick_capture))
            .on_action(cx.listener(|this, _: &Quit, window, cx| this.quit(window, cx)))
            .child(self.top_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(self.content(window, cx)),
            )
            .child(self.status_bar(cx))
            .when_some(self.open_menu, |root, menu| {
                root.child(self.top_menu_panel(menu, cx))
            })
            .child(self.palette(cx))
    }
}

/// The reading view shows the note body, not the YAML envelope that carries its
/// metadata. Only a leading, closed `---` block is removed; the buffer and the
/// bytes saved stay exactly as the editor holds them.
fn preview_body(text: &str) -> &str {
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return text;
    };
    let mut end = 0;
    for line in rest.split_inclusive('\n') {
        let content = line.trim_end_matches(['\r', '\n']);
        end += line.len();
        if content == "---" || content == "..." {
            return &rest[end..];
        }
    }
    text
}

/// Tabs show the file name, then the last directory/name, then the full path.
fn tab_labels(paths: &[&str]) -> Vec<String> {
    let mut basenames = BTreeMap::new();
    for path in paths {
        *basenames
            .entry(path.rsplit('/').next().unwrap_or(path))
            .or_insert(0usize) += 1;
    }
    let mut labels: Vec<String> = paths
        .iter()
        .map(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            if basenames.get(name).copied().unwrap_or(0) > 1 {
                tab_label(path)
            } else {
                name.to_owned()
            }
        })
        .collect();
    let mut counts = BTreeMap::new();
    for label in &labels {
        *counts.entry(label.clone()).or_insert(0usize) += 1;
    }
    for (label, path) in labels.iter_mut().zip(paths) {
        if counts.get(label).copied().unwrap_or(0) > 1 {
            *label = (*path).to_owned();
        }
    }
    labels
}

/// The last directory and name, used when two tabs share a file name.
fn tab_label(path: &str) -> String {
    let Some((parent, name)) = path.rsplit_once('/') else {
        return path.to_owned();
    };
    match parent.rsplit_once('/') {
        Some((_, dir)) => format!("{dir}/{name}"),
        None => path.to_owned(),
    }
}

fn new_calendar_editor(
    window: &mut Window,
    cx: &mut Context<Shell>,
    source: Option<StoredCalendar>,
    uid: String,
    summary: String,
    date: jiff::civil::Date,
    time: String,
) -> CalendarEditor {
    let title = cx.new(|cx| InputState::new(window, cx).default_value(summary));
    let date = cx.new(|cx| InputState::new(window, cx).default_value(date.to_string()));
    let time = cx.new(|cx| InputState::new(window, cx).default_value(time));
    let mut events = Vec::with_capacity(3);
    for input in [&title, &date, &time] {
        events.push(
            cx.subscribe_in(
                input,
                window,
                |shell, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => cx.notify(),
                    InputEvent::PressEnter { .. } => shell.save_calendar_event(window, cx),
                    _ => {}
                },
            ),
        );
    }
    title.update(cx, |state, cx| state.focus(window, cx));
    CalendarEditor {
        source,
        uid,
        title,
        date,
        time,
        message: None,
        _events: events,
    }
}

fn calendar_pill(
    id: String,
    item: &crate::calendar_view::CalendarItem,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = cx.theme();
    let accent = crate::theme::accent(theme);
    let color = if item.time.is_some() {
        accent
    } else {
        theme.foreground
    };
    let name = item.name.clone();
    let uid = item.uid.clone();
    div()
        .id(id)
        .test_support()
        .aria_label(calendar_view::item_text(item))
        .flex_shrink_0()
        .text_xs()
        .text_color(color)
        .w_full()
        .truncate()
        .hover(move |pill| pill.text_color(accent))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.edit_calendar_event(name.clone(), uid.clone(), window, cx);
        }))
        .child(calendar_view::item_text(item))
        .into_any_element()
}

fn open_vault(path: &Path) -> Result<(Vault, String, Vec<String>), String> {
    let vault = Vault::open(path).map_err(|error| error.to_string())?;
    let name = vault
        .root()
        .file_name()
        .and_then(|name| name.to_str())
        .map_or_else(|| vault.root().display().to_string(), str::to_owned);
    let notes = vault.list_notes().map_err(|error| error.to_string())?;
    Ok((vault, name, notes))
}

/// Fuzzy ranks vault-relative paths, best first; an empty query keeps vault order.
fn top_menu_item(
    id: &'static str,
    label: &'static str,
    shortcut: &'static str,
    enabled: bool,
    checked: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let foreground = cx.theme().popover_foreground;
    let muted = cx.theme().muted_foreground;
    let hover = cx.theme().list_hover;
    div()
        .id(id)
        .role(Role::MenuItem)
        .test_support()
        .aria_label(label)
        .flex()
        .items_center()
        .justify_between()
        .gap_4()
        .h(rems(1.75))
        .px_3()
        .when(enabled, |row| {
            row.cursor_pointer()
                .hover(move |row| row.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_click(this, window, cx);
                    this.open_menu = None;
                    cx.notify();
                }))
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(rems(0.75))
                        .flex()
                        .justify_center()
                        .text_color(foreground)
                        .when(checked, |slot| {
                            slot.child(Icon::new(IconName::Check).size(rems(0.75)))
                        }),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(if enabled { foreground } else { muted })
                        .child(label),
                ),
        )
        .child(div().text_xs().text_color(muted).child(shortcut))
        .into_any_element()
}

fn top_menu_separator(cx: &mut Context<Shell>) -> AnyElement {
    div()
        .h(rems(0.0625))
        .mx_2()
        .my_1()
        .bg(cx.theme().border)
        .into_any_element()
}

fn clamp_zoom(zoom: f32) -> f32 {
    if !zoom.is_finite() {
        return 1.0;
    }
    (zoom.clamp(0.5, 2.0) * 10.0).round() / 10.0
}

fn load_zoom(path: &Path) -> f32 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map(clamp_zoom)
        .unwrap_or(1.0)
}

fn clamp_sidebar_width(width: f32) -> f32 {
    if !width.is_finite() {
        return SIDEBAR_WIDTH;
    }
    width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

fn load_sidebar_width(path: &Path) -> f32 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map(clamp_sidebar_width)
        .unwrap_or(SIDEBAR_WIDTH)
}

/// Percent-encode a local path for `App::open_url`, which expects a URI.
fn file_url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut url = if path.starts_with('/') {
        "file://".to_owned()
    } else {
        "file:///".to_owned()
    };
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => {
                url.push(byte as char);
            }
            _ => url.push_str(&format!("%{byte:02X}")),
        }
    }
    url
}

fn rank_paths(notes: &[String], query: &str) -> Vec<String> {
    let query = query.trim();
    if query.is_empty() {
        return notes.to_vec();
    }

    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, &String)> = notes
        .iter()
        .filter_map(|path| {
            let haystack = Utf32Str::new(path, &mut buf);
            pattern
                .score(haystack, &mut matcher)
                .map(|score| (score, path))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().map(|(_, path)| path.clone()).collect()
}

fn count_label(count: usize, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{count} {noun}s")
    }
}

/// Byte offset of the first case-insensitive `query` occurrence in `text`.
///
/// Lowercasing can change byte lengths, so keep the source offset of each folded
/// byte; otherwise a caret would drift after any expanded character.
fn match_offset(text: &str, query: &str) -> Option<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    let mut folded = String::new();
    let mut source_offsets = Vec::new();
    for (offset, character) in text.char_indices() {
        let lower: String = character.to_lowercase().collect();
        source_offsets.extend(std::iter::repeat_n(offset, lower.len()));
        folded.push_str(&lower);
    }
    let at = folded.find(&query)?;
    source_offsets.get(at).copied()
}

fn note_count(count: usize) -> String {
    count_label(count, "note")
}

fn centered_message(id: &'static str, label: String, color: Hsla) -> impl IntoElement {
    div()
        .id(id)
        .aria_label(label.clone())
        .test_support()
        .flex_1()
        .flex()
        .items_center()
        .justify_center()
        .p_4()
        .text_sm()
        .text_color(color)
        .child(label)
}

fn centered_hint_message(
    id: &'static str,
    label: String,
    hint: String,
    color: Hsla,
) -> impl IntoElement {
    div()
        .id(id)
        .aria_label(label.clone())
        .test_support()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_1()
        .p_4()
        .child(div().text_sm().text_color(color).child(label))
        .child(div().text_xs().text_color(color).child(hint))
}

fn empty_state(label: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .id("sidebar-empty")
        .aria_label(label)
        .test_support()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .text_sm()
        .text_color(color)
        .child(label)
}

fn empty_state_hint(label: &'static str, hint: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .id("sidebar-empty")
        .aria_label(label)
        .test_support()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .child(div().text_sm().text_color(color).child(label))
        .child(div().text_xs().text_color(color).child(hint))
}

/// A sidebar pane option in the toolbar row: icon only, with a tooltip that
/// gives the pane's name, what it holds, and its keybinding.
fn pane_tool(
    id: &'static str,
    pane: SidebarPane,
    active: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let foreground = theme.sidebar_foreground;
    let color = if active { foreground } else { muted };
    let label = pane.label();
    let info = pane.info();
    let tooltip = match pane.shortcut() {
        Some(shortcut) => format!("{label} · {info} · {shortcut}"),
        None => format!("{label} · {info}"),
    };
    div()
        .id(id)
        .test_support()
        .aria_label(label)
        .aria_selected(active)
        .flex_1()
        .min_w_0()
        .h(rems(1.625))
        .child(
            Button::new(format!("{id}-button"))
                .ghost()
                .selected(active)
                .accessibility_label(label)
                .tooltip(tooltip)
                .tooltip_show_delay(Duration::from_millis(350))
                .w_full()
                .h(rems(1.625))
                .px_0()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.select_pane(pane, window, cx);
                }))
                .child(Icon::new(pane.icon()).size(rems(0.875)).text_color(color)),
        )
}

/// Replace the given checkbox state bytes with `x`.
///
/// Returns `None` if any position is out of bounds, not a checkbox space, or would
/// split a character; callers then leave the note untouched.
fn apply_task_completions(text: &str, positions: &[usize]) -> Option<String> {
    let mut result = String::with_capacity(text.len());
    let mut last = 0;
    for &position in positions {
        if position < last || position >= text.len() {
            return None;
        }
        if text.get(position..position + 1)? != " " {
            return None;
        }
        result.push_str(text.get(last..position)?);
        result.push('x');
        last = position + 1;
    }
    result.push_str(text.get(last..)?);
    Some(result)
}

fn task_row(
    index: usize,
    task: &TaskRecord,
    selected: bool,
    follow_ups: &FollowUpLoad,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = if task.status == "todo" {
        theme.sidebar_foreground
    } else {
        theme.muted_foreground
    };
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let details_color = theme.muted_foreground;
    let details = task_details(task, follow_ups);
    let title = format!("{} {}", task_marker(&task.status), task.title);
    div()
        .id(format!("task-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(task_label(task, follow_ups))
        .test_support()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(1.625))
        .px_3()
        .overflow_hidden()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_task(index, window, cx);
        }))
        .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
        .when(!details.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    .max_w(rems(6.875))
                    .truncate()
                    .text_xs()
                    .text_color(details_color)
                    .child(details),
            )
        })
}

fn task_marker(status: &str) -> &'static str {
    match status {
        "done" => "[x]",
        "cancelled" => "[-]",
        _ => "[ ]",
    }
}

fn task_details(task: &TaskRecord, follow_ups: &FollowUpLoad) -> String {
    let mut details = Vec::new();
    if let Some(due) = &task.due {
        details.push(format!("due {due}"));
    }
    if let Some(scheduled) = &task.scheduled {
        details.push(format!("scheduled {scheduled}"));
    }
    if let Some(priority) = &task.priority {
        details.push(priority.clone());
    }
    if let Some(project) = &task.project {
        details.push(format!("project {project}"));
    }
    if let Some(repo) = &task.repo {
        details.push(format!("repo {repo}"));
    }
    if let Some(follow_up) = &task.follow_up {
        details.push(format!("follow-up {follow_up}"));
    }
    if let Some(state) = follow_ups.state(task.follow_up.as_deref()) {
        details.push(state);
    }
    details.join(" · ")
}

fn task_label(task: &TaskRecord, follow_ups: &FollowUpLoad) -> String {
    let details = task_details(task, follow_ups);
    let mut label = format!("{} {}", task_marker(&task.status), task.title);
    if !details.is_empty() {
        label.push_str(" · ");
        label.push_str(&details);
    }
    label
}

/// Open tasks first, then cancelled and done, each by due date and source order.
fn sort_tasks(tasks: &mut [TaskRecord]) {
    tasks.sort_by(|a, b| {
        status_rank(&a.status)
            .cmp(&status_rank(&b.status))
            .then_with(|| match (&a.due, &b.due) {
                (Some(a), Some(b)) => a.cmp(b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.start.cmp(&b.start))
    });
}

fn status_rank(status: &str) -> u8 {
    match status {
        "todo" => 0,
        "cancelled" => 1,
        _ => 2,
    }
}

/// Open tasks grouped for the agenda. The input must be in `sort_tasks` order.
///
/// Due dates come from the index as ISO strings, so lexicographic comparison is
/// chronological (D-0014). Closed tasks are never part of the agenda.
struct AgendaGroup {
    id: String,
    label: String,
    tasks: Vec<usize>,
}

fn agenda_groups(tasks: &[TaskRecord], today: jiff::civil::Date) -> Vec<AgendaGroup> {
    let tomorrow = today.tomorrow().unwrap_or(today).to_string();
    let today = today.to_string();
    let mut groups: Vec<AgendaGroup> = Vec::new();
    for (index, task) in tasks.iter().enumerate() {
        if task.status != TaskStatus::Todo.as_str() {
            continue;
        }
        let (id, label) = match task.due.as_deref() {
            None => ("no-due".to_owned(), "No due date".to_owned()),
            Some(due) if due < today.as_str() => ("overdue".to_owned(), "Overdue".to_owned()),
            Some(due) if due == today => ("today".to_owned(), "Today".to_owned()),
            Some(due) if due == tomorrow => ("tomorrow".to_owned(), "Tomorrow".to_owned()),
            Some(due) => (due.to_owned(), due.to_owned()),
        };
        match groups.last_mut() {
            Some(group) if group.id == id => group.tasks.push(index),
            _ => groups.push(AgendaGroup {
                id,
                label,
                tasks: vec![index],
            }),
        }
    }
    groups
}

/// Projects sort active first, then paused, done and unknown, each by title.
fn sort_projects(projects: &mut [ProjectRecord]) {
    projects.sort_by(|a, b| {
        project_status_rank(&a.project.status)
            .cmp(&project_status_rank(&b.project.status))
            .then_with(|| {
                a.project
                    .title
                    .to_lowercase()
                    .cmp(&b.project.title.to_lowercase())
            })
            .then_with(|| a.path.cmp(&b.path))
    });
}

fn project_status_rank(status: &str) -> u8 {
    match status {
        "active" => 0,
        "paused" => 1,
        "done" => 2,
        _ => 3,
    }
}

/// A task belongs to a project when its `project:` metadata matches the title or
/// the project note's file stem.
fn task_belongs(task: &TaskRecord, record: &ProjectRecord) -> bool {
    let Some(name) = task.project.as_deref().map(str::trim) else {
        return false;
    };
    name.eq_ignore_ascii_case(record.project.title.trim())
        || Path::new(&record.path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| name.eq_ignore_ascii_case(stem))
}

fn project_card(
    index: usize,
    task: &TaskRecord,
    selected: bool,
    follow_ups: &FollowUpLoad,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = if task.status == "todo" {
        theme.sidebar_foreground
    } else {
        theme.muted_foreground
    };
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let mut details = Vec::new();
    if let Some(due) = &task.due {
        details.push(format!("due {due}"));
    }
    if let Some(priority) = &task.priority {
        details.push(priority.clone());
    }
    if let Some(state) = follow_ups.state(task.follow_up.as_deref()) {
        details.push(state);
    }
    let details = details.join(" · ");
    div()
        .id(format!("project-card-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(task_label(task, follow_ups))
        .test_support()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .text_color(foreground)
        .when(selected, |card| card.bg(selected_background))
        .when(!selected, |card| {
            card.hover(|card| card.bg(hover_background))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_task(index, window, cx);
        }))
        .child(
            div()
                .text_sm()
                .child(format!("{} {}", task_marker(&task.status), task.title)),
        )
        .when(!details.is_empty(), |card| {
            card.child(div().text_xs().text_color(muted).child(details))
        })
}

/// The three months a timeline window shows, starting at the anchor month.
fn timeline_months(anchor: jiff::civil::Date) -> Vec<jiff::civil::Date> {
    let mut months = Vec::with_capacity(3);
    let mut month = anchor.first_of_month();
    for _ in 0..3 {
        months.push(month);
        month = month
            .checked_add(jiff::Span::new().months(1))
            .unwrap_or(month);
    }
    months
}

/// Milestones with a due date, by date then source order.
fn dated_milestone_indices(project: &Project) -> Vec<usize> {
    let mut indices: Vec<usize> = project
        .milestones
        .iter()
        .enumerate()
        .filter(|(_, milestone)| milestone.due.is_some())
        .map(|(index, _)| index)
        .collect();
    indices.sort_by_key(|&index| (project.milestones[index].due, index));
    indices
}

/// First month to show: the earliest milestone's month, else the current month.
fn milestone_anchor(project: &Project) -> jiff::civil::Date {
    project
        .milestones
        .iter()
        .filter_map(|milestone| milestone.due)
        .min()
        .map(jiff::civil::Date::first_of_month)
        .unwrap_or_else(|| jiff::ZonedDateTime::now().date().first_of_month())
}

/// Branch, change counts and ahead/behind in one dashboard line.
fn repo_summary(snapshot: &RepoSnapshot) -> String {
    let mut parts = Vec::new();
    match (&snapshot.branch, &snapshot.head) {
        (Some(branch), _) => parts.push(branch.clone()),
        (None, Some(head)) => parts.push(format!("detached {head}")),
        (None, None) => parts.push("no commits".to_owned()),
    }
    let counts = [
        (snapshot.staged, "staged"),
        (snapshot.unstaged, "unstaged"),
        (snapshot.untracked, "untracked"),
        (snapshot.conflicted, "conflicted"),
    ];
    let mut changes = Vec::new();
    for (count, label) in counts {
        if count > 0 {
            changes.push(format!("{count} {label}"));
        }
    }
    if changes.is_empty() {
        parts.push("clean".to_owned());
    } else {
        parts.extend(changes);
    }
    if snapshot.ahead > 0 {
        parts.push(format!("↑{}", snapshot.ahead));
    }
    if snapshot.behind > 0 {
        parts.push(format!("↓{}", snapshot.behind));
    }
    parts.join(" · ")
}

fn project_row(
    index: usize,
    record: &ProjectRecord,
    selected: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let project = &record.project;
    // The dashboard already lists the owners; status is the one fact worth the
    // row's trailing space without squeezing the title.
    let detail = project.status.clone();
    let label = format!("{} · {detail}", project.title);
    div()
        .id(format!("project-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(label)
        .test_support()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(1.625))
        .px_3()
        .overflow_hidden()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_project(index, window, cx);
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .child(project.title.clone()),
        )
        .child(div().flex_none().text_xs().text_color(muted).child(detail))
}

fn backlink_row(
    index: usize,
    path: &str,
    selected: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    div()
        .id(format!("backlink-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(path.to_owned())
        .test_support()
        .flex_shrink_0()
        .flex()
        .items_center()
        .h(rems(1.625))
        .px_3()
        .text_sm()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_backlink(index, window, cx);
        }))
        .child(div().flex_1().min_w_0().truncate().child(path.to_owned()))
}

fn note_row(
    index: usize,
    path: &str,
    selected: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let (dir, name) = match path.rsplit_once('/') {
        Some((dir, name)) => (Some(dir), name),
        None => (None, path),
    };
    div()
        .id(format!("note-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(path.to_owned())
        .test_support()
        .flex_shrink_0()
        .flex()
        .items_center()
        .h(rems(1.625))
        .px_3()
        .overflow_hidden()
        .text_sm()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if event.modifiers().secondary(cx) {
                if let Some(path) = this
                    .vault
                    .as_ref()
                    .and_then(|vault| vault.notes.get(index).cloned())
                {
                    this.open_note(path, OpenMode::NewTab, window, cx);
                }
            } else {
                this.select(index, window, cx);
            }
            cx.notify();
        }))
        .when_some(dir, |row, dir| {
            row.child(
                div()
                    .flex_none()
                    .max_w(relative(0.6))
                    .truncate()
                    .text_color(muted)
                    .child(format!("{dir}/")),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use app_git::ForgeError;

    use gpui_kit::component::{Theme, ThemeMode};
    use gpui_kit::test::{TestQueryExt, TestWindowExt};
    use gpui_kit::{
        AnyWindowHandle, Bounds, Entity, Modifiers, Point, TestAppContext, WindowBounds,
        WindowOptions, size,
    };
    use tempfile::TempDir;

    fn open_shell(
        vault: Option<PathBuf>,
        cx: &mut TestAppContext,
    ) -> (AnyWindowHandle, Entity<Shell>) {
        open_shell_with_keymap(vault, &Keymap::default(), cx)
    }

    fn open_shell_with_keymap(
        vault: Option<PathBuf>,
        keymap: &Keymap,
        cx: &mut TestAppContext,
    ) -> (AnyWindowHandle, Entity<Shell>) {
        open_shell_with_index_keymap(vault, keymap, None, cx)
    }

    fn open_shell_with_index(
        vault: Option<PathBuf>,
        index: PathBuf,
        cx: &mut TestAppContext,
    ) -> (AnyWindowHandle, Entity<Shell>) {
        open_shell_with_index_keymap(vault, &Keymap::default(), Some(index), cx)
    }

    fn open_shell_with_index_keymap(
        vault: Option<PathBuf>,
        keymap: &Keymap,
        index: Option<PathBuf>,
        cx: &mut TestAppContext,
    ) -> (AnyWindowHandle, Entity<Shell>) {
        cx.update(gpui_kit::init);
        cx.update(|cx| crate::shell::init(cx, keymap));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(800.), px(600.)),
            })),
            ..Default::default()
        };
        cx.update(|cx| {
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Shell::new(vault, index, None, None, window, cx))
            })
            .expect("open test window")
        })
    }

    fn write(path: &Path, contents: &str) {
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture dir");
        fs::write(path, contents).expect("fixture file");
    }

    fn git(directory: &Path, args: &[&str]) {
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(directory)
            .args(args)
            .output()
            .expect("run git");
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// A one-commit repository at `path` on branch `main`.
    fn init_repo(path: &Path) {
        fs::create_dir_all(path).expect("repo dir");
        git(path, &["init", "-b", "main"]);
        git(path, &["config", "user.email", "test@example.com"]);
        git(path, &["config", "user.name", "Test"]);
        fs::write(path.join("README.md"), "# Repo\n").expect("readme");
        git(path, &["add", "README.md"]);
        git(path, &["commit", "-m", "initial"]);
    }

    fn fixture_vault() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("zeta.md"), "zeta");
        write(&temp.path().join("alpha.md"), "alpha");
        write(&temp.path().join("folder/beta.md"), "beta");
        temp
    }

    fn task_record(
        path: &str,
        status: &str,
        title: &str,
        due: Option<&str>,
        start: usize,
    ) -> TaskRecord {
        TaskRecord {
            path: path.to_owned(),
            status: status.to_owned(),
            title: title.to_owned(),
            scheduled: None,
            due: due.map(str::to_owned),
            priority: None,
            project: None,
            repo: None,
            follow_up: None,
            start,
            end: start + 10,
            title_start: start + 6,
            title_end: start + 10,
        }
    }

    #[test]
    fn agenda_groups_open_tasks_by_due_date() {
        let today = jiff::civil::date(2026, 11, 25);
        let tasks = vec![
            task_record("alpha.md", "todo", "overdue task", Some("2026-11-20"), 0),
            task_record("alpha.md", "done", "done task", Some("2026-11-20"), 10),
            task_record("alpha.md", "todo", "today task", Some("2026-11-25"), 20),
            task_record("beta.md", "todo", "tomorrow task", Some("2026-11-26"), 0),
            task_record("beta.md", "todo", "later task", Some("2026-11-30"), 10),
            task_record(
                "beta.md",
                "cancelled",
                "cancelled task",
                Some("2026-11-27"),
                20,
            ),
            task_record("gamma.md", "todo", "no due task", None, 0),
        ];

        let groups = agenda_groups(&tasks, today);
        let summary: Vec<_> = groups
            .iter()
            .map(|group| (group.id.as_str(), group.label.as_str(), group.tasks.clone()))
            .collect();
        assert_eq!(
            summary,
            [
                ("overdue", "Overdue", vec![0]),
                ("today", "Today", vec![2]),
                ("tomorrow", "Tomorrow", vec![3]),
                ("2026-11-30", "2026-11-30", vec![4]),
                ("no-due", "No due date", vec![6]),
            ]
        );
    }

    #[gpui_kit::test]
    fn theme_is_dark_with_the_single_accent(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::init(cx, app_runtime::Theme::Dark);

            let theme = Theme::global(cx);
            assert_eq!(theme.mode, ThemeMode::Dark);
            assert_eq!(theme.colors.ring, crate::theme::accent(theme));
            assert_eq!(theme.colors.caret, crate::theme::accent(theme));
            assert_eq!(theme.radius, px(0.));
            assert_eq!(theme.radius_lg, px(0.));
        });
    }

    #[gpui_kit::test]
    fn light_theme_keeps_the_single_accent(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::init(cx, app_runtime::Theme::Light);

            let theme = Theme::global(cx);
            assert_eq!(theme.mode, ThemeMode::Light);
            assert_eq!(theme.colors.ring, crate::theme::accent(theme));
            assert_eq!(theme.colors.caret, crate::theme::accent(theme));
            assert_eq!(theme.radius, px(0.));
            assert_eq!(theme.radius_lg, px(0.));
        });
    }

    #[gpui_kit::test]
    fn shell_renders_its_regions_and_empty_state(cx: &mut TestAppContext) {
        let (handle, _) = open_shell(None, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("sidebar-empty").label(), Some("No vault open"));
            assert_eq!(
                window.find("content").label(),
                Some("Open a vault to begin")
            );
            assert_eq!(window.find("status-vault").label(), Some("No vault open"));
            assert!(window.find("sidebar").bounds().size.width > px(0.));
        })
        .expect("render shell");
    }

    #[gpui_kit::test]
    fn lists_a_temp_vault_sorted(cx: &mut TestAppContext) {
        let temp = fixture_vault();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            let labels: Vec<String> = (0..3)
                .map(|index| {
                    window
                        .find(format!("note-{index}"))
                        .label()
                        .expect("note row label")
                        .to_owned()
                })
                .collect();
            assert_eq!(labels, ["alpha.md", "folder/beta.md", "zeta.md"]);
            assert_eq!(window.find("note-0").selected(), Some(true));

            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.starts_with("3 notes"), "status was {status:?}");
            let name = temp.path().file_name().expect("vault name");
            assert_eq!(
                window.find("vault-name").label(),
                name.to_str(),
                "the vault name lives at the right end of the top bar"
            );
        })
        .expect("render vault list");
    }

    #[gpui_kit::test]
    fn selection_moves_with_keys_and_clicks(cx: &mut TestAppContext) {
        let temp = fixture_vault();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            window.press("down", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));
            assert_eq!(window.find("note-0").selected(), Some(false));

            window.press("end", cx);
            assert_eq!(window.find("note-2").selected(), Some(true));

            window.press("down", cx);
            assert_eq!(window.find("note-2").selected(), Some(true));

            window.press("home", cx);
            assert_eq!(window.find("note-0").selected(), Some(true));

            window.press("up", cx);
            assert_eq!(window.find("note-0").selected(), Some(true));

            window.click("note-1", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));
        })
        .expect("move selection");
    }

    #[gpui_kit::test]
    fn empty_vault_has_no_selection(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("empty vault");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("sidebar-empty").label(), Some("No notes yet"));
            assert!(window.try_find("note-0").is_none());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("0 notes"), "status was {status:?}");
        })
        .expect("render empty vault");
    }

    #[gpui_kit::test]
    fn missing_vault_shows_an_error_and_stays_usable(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp dir");
        let missing = temp.path().join("missing");
        let (handle, _) = open_shell(Some(missing), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            let error = window.find("sidebar-error");
            let error = error.label().expect("error label");
            assert!(
                error.contains("vault does not exist"),
                "error was {error:?}"
            );
            assert_eq!(window.find("status-vault").label(), Some("No vault open"));
            assert_eq!(
                window.find("content").label(),
                Some("Open a vault to begin")
            );
            window.press("down", cx);
        })
        .expect("render missing vault");
    }

    fn note_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("alpha.md"), "# Alpha\n\n- one\n- two");
        write(&temp.path().join("folder/beta.md"), "Beta body\n");
        temp
    }

    fn active_note(shell: &Shell) -> &NoteView {
        shell.active_tab().expect("note view")
    }

    fn active_editor(shell: &Shell) -> Entity<TextareaState> {
        match &active_note(shell).body {
            NoteBody::Loaded { editor, .. } => editor.clone(),
            other => panic!("note is not loaded: {other:?}"),
        }
    }

    fn tab_paths(shell: &Shell) -> Vec<String> {
        shell.tabs.iter().map(|tab| tab.path.clone()).collect()
    }

    fn active_path(shell: &Shell) -> Option<String> {
        shell.active_tab().map(|tab| tab.path.clone())
    }

    fn loaded_note(shell: &Shell) -> (String, NoteContent) {
        let note = active_note(shell);
        match &note.body {
            NoteBody::Loaded { content, .. } => (note.path.clone(), content.clone()),
            other => panic!("note is not loaded: {other:?}"),
        }
    }

    fn editor_value(shell: &Shell, cx: &App) -> String {
        active_editor(shell).read(cx).value().to_string()
    }

    #[gpui_kit::test]
    fn selecting_a_note_loads_text_hash_and_counts(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        let (path, content) = cx.update(|cx| loaded_note(shell.read(cx)));
        assert_eq!(path, "alpha.md");
        assert_eq!(content.text, "# Alpha\n\n- one\n- two");
        assert_eq!(
            content,
            Vault::open(temp.path())
                .expect("open fixture")
                .read_note("alpha.md")
                .expect("read fixture")
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(window.try_find("note-editor").is_some());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("6 words"), "status was {status:?}");
            assert!(status.contains("20 chars"), "status was {status:?}");
        })
        .expect("render note");
    }

    #[gpui_kit::test]
    fn switching_notes_replaces_text_and_hash(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        let first = cx.update(|cx| loaded_note(shell.read(cx)));

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .expect("open selected note");
        cx.run_until_parked();

        let (path, content) = cx.update(|cx| loaded_note(shell.read(cx)));
        assert_eq!(path, "folder/beta.md");
        assert_eq!(content.text, "Beta body\n");
        assert_ne!(content.hash, first.1.hash);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("note-path").label(), Some("folder/beta.md"));
            assert!(window.try_find("note-editor").is_some());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("2 words"), "status was {status:?}");
            assert!(status.contains("10 chars"), "status was {status:?}");
        })
        .expect("render switched note");
    }

    #[gpui_kit::test]
    fn plain_opens_replace_and_activate_without_duplicating(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
        })
        .expect("open beta");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| tab_paths(shell.read(cx))),
            ["folder/beta.md"]
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-0", cx);
        })
        .expect("open alpha");
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| tab_paths(shell.read(cx))), ["alpha.md"]);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
        })
        .expect("reopen beta");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| tab_paths(shell.read(cx))),
            ["folder/beta.md"]
        );
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("folder/beta.md".to_owned())
        );
    }

    #[gpui_kit::test]
    fn ctrl_click_opens_a_tab_and_keeps_a_dirty_background_buffer(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click_with_modifiers(
                "note-1",
                Modifiers {
                    control: true,
                    ..Default::default()
                },
                cx,
            );
        })
        .expect("ctrl-click beta");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| tab_paths(shell.read(cx))),
            ["alpha.md", "folder/beta.md"]
        );

        append_to_editor(handle, "!", cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-0", cx);
        })
        .expect("activate alpha");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("alpha.md".to_owned())
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
            window.render_frame(cx);
            assert!(window.try_find("tab-dirty:folder/beta.md").is_some());
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            assert!(editor_value(shell.read(cx), cx).ends_with('!'));
        })
        .expect("return to the dirty tab");
    }

    #[gpui_kit::test]
    fn ctrl_shift_enter_opens_the_selected_note_in_a_new_tab(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("down", cx);
            window.press("ctrl-shift-enter", cx);
        })
        .expect("new tab from sidebar");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| tab_paths(shell.read(cx))),
            ["alpha.md", "folder/beta.md"]
        );
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("folder/beta.md".to_owned())
        );
    }

    #[gpui_kit::test]
    fn ctrl_shift_enter_opens_a_quick_switcher_row_in_a_new_tab(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
        })
        .expect("open search");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.input("another", cx))
            .expect("type query");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-enter", cx))
            .expect("new tab from search");
        cx.run_until_parked();

        assert_eq!(
            cx.update(|cx| tab_paths(shell.read(cx))),
            ["alpha.md", "folder/beta.md"]
        );
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("folder/beta.md".to_owned())
        );
    }

    #[gpui_kit::test]
    fn dirty_replace_cancel_and_discard_keep_their_contract(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let alpha = temp.path().join("alpha.md");
        let on_disk = fs::read_to_string(&alpha).expect("alpha");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
            window.render_frame(cx);
            window.click("replace-cancel", cx);
            window.render_frame(cx);
        })
        .expect("cancel replace");
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("alpha.md".to_owned())
        );
        assert!(cx.update(|cx| shell.read(cx).pending_replace.is_none()));
        assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
            window.render_frame(cx);
            window.click("replace-discard", cx);
        })
        .expect("discard replace");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("folder/beta.md".to_owned())
        );
        assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);
        assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 1);
    }

    #[gpui_kit::test]
    fn opening_a_tab_dismisses_a_pending_replace_prompt(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);
        cx.update(|cx| {
            shell.update(cx, |shell, _| {
                shell.active_tab_mut().expect("active tab").message = Some("stale".to_owned());
            });
        });

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
            window.render_frame(cx);
            assert!(window.try_find("replace-prompt").is_some());
            assert!(
                window.try_find("note-message").is_none(),
                "the prompt replaces the previous message"
            );

            window.click_with_modifiers(
                "note-1",
                Modifiers {
                    control: true,
                    ..Default::default()
                },
                cx,
            );
        })
        .expect("prompt then new tab");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("replace-prompt").is_none());
        })
        .expect("prompt dismissed");
        cx.update(|cx| {
            let shell = shell.read(cx);
            assert!(shell.pending_replace.is_none());
            assert_eq!(tab_paths(shell), ["alpha.md", "folder/beta.md"]);
            assert_eq!(active_path(shell).as_deref(), Some("folder/beta.md"));
        });
    }

    #[gpui_kit::test]
    fn dirty_replace_save_conflict_keeps_the_buffer(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let alpha = temp.path().join("alpha.md");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);
        write(&alpha, "changed elsewhere\n");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
            window.render_frame(cx);
            window.click("replace-save", cx);
            window.render_frame(cx);
            assert!(window.try_find("replace-prompt").is_none());
            assert!(window.try_find("note-conflict").is_some());
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(editor_value(shell.read(cx), cx).ends_with('!'));
        })
        .expect("conflicted replace save");
        assert_eq!(
            fs::read_to_string(&alpha).expect("disk note"),
            "changed elsewhere\n"
        );
    }

    #[gpui_kit::test]
    fn tab_switch_preserves_dirty_text_caret_and_mode(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);
        set_caret(&shell, 8, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("f5", cx);
            window.press("ctrl-shift-enter", cx);
        })
        .expect("preview then new tab");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-0", cx);
        })
        .expect("return to alpha");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            let editor = active_editor(shell.read(cx));
            assert_eq!(editor.read(cx).selected_range(), 8..8);
            assert!(editor.read(cx).value().ends_with('!'));

            window.press("f5", cx);
            window.press("ctrl-z", cx);
            assert!(!editor.read(cx).value().ends_with('!'));
            window.press("ctrl-y", cx);
            assert!(editor.read(cx).value().ends_with('!'));
        })
        .expect("alpha tab state");
    }

    #[test]
    fn tab_labels_use_the_shortest_unique_name() {
        assert_eq!(
            tab_labels(&["unique.md", "folder/other.md"]),
            ["unique.md", "other.md"]
        );
        assert_eq!(
            tab_labels(&["a/note.md", "b/note.md"]),
            ["a/note.md", "b/note.md"]
        );
        // The last directory alone can still collide; fall back to the full path.
        assert_eq!(
            tab_labels(&["a/deep/note.md", "b/deep/note.md"]),
            ["a/deep/note.md", "b/deep/note.md"]
        );
    }

    #[gpui_kit::test]
    fn closing_tabs_selects_the_right_neighbour_and_refuses_a_dirty_close(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        for id in ["note-1", "note-2"] {
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                window.click_with_modifiers(
                    id,
                    Modifiers {
                        control: true,
                        ..Default::default()
                    },
                    cx,
                );
            })
            .expect("open extra tabs");
        }
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 3);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-close:ahme.md", cx);
            assert!(
                active_editor(shell.read(cx))
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window),
                "closing a background tab must not steal editor focus"
            );
        })
        .expect("close inactive tab");
        assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 2);
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("zeta.md".to_owned())
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-close:zeta.md", cx);
        })
        .expect("close active tab");
        assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 1);
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("Home.md".to_owned())
        );

        append_to_editor(handle, "!", cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-close:Home.md", cx);
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("Home.md"));
            assert!(window.try_find("note-message").is_some());
        })
        .expect("dirty close refused");
    }

    #[gpui_kit::test]
    fn any_dirty_tab_refuses_quit_and_background_writes(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let original = fs::read_to_string(temp.path().join("alpha.md")).expect("alpha fixture");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click_with_modifiers(
                "note-1",
                Modifiers {
                    control: true,
                    ..Default::default()
                },
                cx,
            );
        })
        .expect("second tab");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("folder/beta.md".to_owned())
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-q", cx);
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(window.try_find("note-message").is_some());
        })
        .expect("quit refused");
        assert_eq!(cx.update(|cx| shell.read(cx).active), Some(0));

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
        })
        .expect("back to beta");
        cx.run_until_parked();
        assert_eq!(
            cx.update(|cx| active_path(shell.read(cx))),
            Some("folder/beta.md".to_owned())
        );

        open_task_pane(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("space", cx);
        })
        .expect("background toggle refused");
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("alpha"),
            original
        );
    }

    #[gpui_kit::test]
    fn closing_a_tab_under_the_calendar_keeps_focus_out_of_the_hidden_editor(
        cx: &mut TestAppContext,
    ) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click_with_modifiers(
                "note-1",
                Modifiers {
                    control: true,
                    ..Default::default()
                },
                cx,
            );
        })
        .expect("open beta in a tab");
        cx.run_until_parked();
        open_calendar(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-close:folder/beta.md", cx);
            window.render_frame(cx);
            assert!(shell.read(cx).calendar.is_some(), "the dashboard stays");
            assert!(
                !active_editor(shell.read(cx))
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window),
                "the hidden note must not take focus"
            );
            assert!(shell.read(cx).focus.is_focused(window));
        })
        .expect("close under the calendar");
    }

    #[gpui_kit::test]
    fn quit_refusal_leaves_the_calendar_to_show_the_dirty_tab(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);
        open_calendar(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-q", cx);
            window.render_frame(cx);
            assert!(shell.read(cx).calendar.is_none());
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(window.try_find("note-message").is_some());
        })
        .expect("quit refusal from the calendar");
        assert_eq!(cx.update(|cx| shell.read(cx).active), Some(0));
    }

    #[gpui_kit::test]
    fn quit_refusal_closes_the_palette_to_show_the_message(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-p", cx);
            window.render_frame(cx);
            assert!(window.try_find("palette").is_some());
            window.press("ctrl-q", cx);
        })
        .expect("quit from the palette");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(shell.read(cx).palette.is_none());
            assert!(window.try_find("note-message").is_some());
            assert!(
                active_editor(shell.read(cx))
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window)
            );
        })
        .expect("refusal visible");
    }

    #[gpui_kit::test]
    fn search_focuses_an_already_open_tab(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click_with_modifiers(
                "note-1",
                Modifiers {
                    control: true,
                    ..Default::default()
                },
                cx,
            );
        })
        .expect("open beta tab");
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 2);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
        })
        .expect("open search");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.input("needle", cx))
            .expect("type query");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.press("enter", cx))
            .expect("open hit");
        cx.run_until_parked();

        let (path, text, selected) = cx.update(|cx| {
            let shell = shell.read(cx);
            let editor = active_editor(shell);
            (
                active_path(shell),
                editor.read(cx).value().to_string(),
                editor.read(cx).selected_range(),
            )
        });
        assert_eq!(path, Some("alpha.md".to_owned()));
        assert_eq!(cx.update(|cx| shell.read(cx).tabs.len()), 2);
        let expected = text.find("needle").expect("needle offset");
        assert_eq!(selected, expected..expected);
    }

    #[gpui_kit::test]
    fn tab_clicks_leave_calendar_and_project_dashboards(cx: &mut TestAppContext) {
        let (temp, _, _) = calendar_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("f5", cx);
            assert!(!shell.read(cx).active_tab().expect("note").preview);
            window.click(0usize, cx);
            window.render_frame(cx);
        })
        .expect("tab from calendar");
        assert!(cx.update(|cx| shell.read(cx).calendar.is_none()));

        open_calendar(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            window.click(0usize, cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            let message = window
                .find("calendar-editor-message")
                .label()
                .expect("editor refusal")
                .to_owned();
            assert!(message.contains("Save or cancel"), "{message:?}");
        })
        .expect("tab refused during event draft");
    }

    #[gpui_kit::test]
    fn tab_click_leaves_the_project_dashboard(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_project_pane(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("open dashboard");
        assert!(cx.update(|cx| shell.read(cx).project_open.is_some()));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click(0usize, cx);
            window.render_frame(cx);
        })
        .expect("tab from dashboard");
        assert!(cx.update(|cx| shell.read(cx).project_open.is_none()));
        assert_eq!(cx.update(|cx| shell.read(cx).pane), SidebarPane::Notes);
    }

    #[gpui_kit::test]
    fn deleted_note_shows_an_error_and_stays_usable(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        fs::remove_file(temp.path().join("alpha.md")).expect("delete note");

        // Closing the tab and opening the stale row reports the missing file.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-close:alpha.md", cx);
            window.render_frame(cx);
            window.click("note-0", cx);
        })
        .expect("reopen deleted note");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            let error = window.find("note-error");
            let error = error.label().expect("error label");
            assert!(error.contains("read note"), "error was {error:?}");
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(window.try_find("sidebar").is_some());

            // The app still responds; opening the next note recovers.
            window.click("note-1", cx);
        })
        .expect("render deleted note error");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert!(window.try_find("note-error").is_none());
            assert_eq!(window.find("note-path").label(), Some("folder/beta.md"));
            assert!(window.try_find("note-editor").is_some());
            let (_, content) = loaded_note(shell.read(cx));
            assert_eq!(content.text, "Beta body\n");
        })
        .expect("recover from deleted note");
    }

    fn palette_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("Home.md"), "home");
        write(&temp.path().join("ahme.md"), "also matches");
        write(&temp.path().join("zeta.md"), "zeta");
        temp
    }

    fn search_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(
            &temp.path().join("alpha.md"),
            "# Alpha\n\nthe needle sits here\n",
        );
        write(
            &temp.path().join("folder/beta.md"),
            "# Beta\n\nanother note\n",
        );
        temp
    }

    /// Let the debounced query and its background index read finish.
    fn settle_search(cx: &mut TestAppContext) {
        cx.run_until_parked();
        cx.executor().advance_clock(SEARCH_DEBOUNCE);
        cx.run_until_parked();
    }

    fn command_rows(window: &Window) -> Vec<String> {
        window
            .find_all_by_role(Role::ListBoxOption)
            .into_iter()
            .filter_map(|row| row.label().map(str::to_owned))
            .collect()
    }

    fn menu_rows(window: &Window) -> Vec<String> {
        window
            .find_all_by_role(Role::MenuItem)
            .into_iter()
            .filter_map(|row| row.label().map(str::to_owned))
            .collect()
    }

    #[test]
    fn preview_body_hides_only_a_closed_leading_block() {
        assert_eq!(
            preview_body("---\ntitle: Hidden\n---\n\n# Body\n"),
            "\n# Body\n"
        );
        assert_eq!(
            preview_body("---\r\ntitle: Hidden\r\n---\r\n# Body\r\n"),
            "# Body\r\n"
        );
        assert_eq!(
            preview_body("---\ntitle: Hidden\n\n# Body\n"),
            "---\ntitle: Hidden\n\n# Body\n"
        );
        assert_eq!(preview_body("# Body\n\n---\n"), "# Body\n\n---\n");
        assert_eq!(preview_body("plain"), "plain");
    }

    #[test]
    fn zoom_is_clamped_and_read_from_disk() {
        assert_eq!(clamp_zoom(0.1), 0.5);
        assert_eq!(clamp_zoom(3.0), 2.0);
        assert_eq!(clamp_zoom(f32::NAN), 1.0);
        assert_eq!(clamp_zoom(1.06), 1.1);

        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("zoom");
        fs::write(&path, "1.20\n").expect("zoom file");
        assert_eq!(load_zoom(&path), 1.2);
        fs::write(&path, "nope").expect("bad zoom file");
        assert_eq!(load_zoom(&path), 1.0);
        assert_eq!(load_zoom(&temp.path().join("missing")), 1.0);
    }

    #[test]
    fn sidebar_width_is_clamped_and_read_from_disk() {
        assert_eq!(clamp_sidebar_width(1.0), SIDEBAR_MIN_WIDTH);
        assert_eq!(clamp_sidebar_width(100.0), SIDEBAR_MAX_WIDTH);
        assert_eq!(clamp_sidebar_width(f32::NAN), SIDEBAR_WIDTH);

        let temp = tempfile::tempdir().expect("temp dir");
        let path = temp.path().join("sidebar-width");
        fs::write(&path, "20.50\n").expect("width file");
        assert_eq!(load_sidebar_width(&path), 20.5);
        fs::write(&path, "nope").expect("bad width file");
        assert_eq!(load_sidebar_width(&path), SIDEBAR_WIDTH);
        assert_eq!(
            load_sidebar_width(&temp.path().join("missing")),
            SIDEBAR_WIDTH
        );
    }

    #[gpui_kit::test]
    fn dragging_the_sidebar_edge_resizes_and_clamps(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        // The default 248px sidebar puts the grab band at 243..248.
        let _ = cx.update_window(handle, |_, window, cx| {
            window.drag(
                Point {
                    x: px(246.),
                    y: px(120.),
                },
                Point {
                    x: px(360.),
                    y: px(120.),
                },
                cx,
            );
        });
        assert_eq!(shell.read_with(cx, |shell, _| shell.sidebar_width), 22.5);

        let _ = cx.update_window(handle, |_, window, cx| {
            window.drag(
                Point {
                    x: px(358.),
                    y: px(120.),
                },
                Point {
                    x: px(40.),
                    y: px(120.),
                },
                cx,
            );
            // The tab row shrinks with the panel instead of clipping.
            let sidebar = window.find("sidebar").bounds();
            let links = window.find("tab-links").bounds();
            assert_eq!(sidebar.size.width, px(160.));
            assert!(links.right() <= sidebar.right());
        });
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.sidebar_width),
            SIDEBAR_MIN_WIDTH
        );

        let _ = cx.update_window(handle, |_, window, cx| {
            window.drag(
                Point {
                    x: px(158.),
                    y: px(120.),
                },
                Point {
                    x: px(700.),
                    y: px(120.),
                },
                cx,
            );
        });
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.sidebar_width),
            SIDEBAR_MAX_WIDTH
        );
    }

    #[test]
    fn file_urls_encode_spaces_and_windows_drive_letters() {
        assert_eq!(
            file_url(Path::new("/home/a b/settings.json")),
            "file:///home/a%20b/settings.json"
        );
        assert_eq!(
            file_url(Path::new(r"C:\Users\A B\x.json")),
            "file:///C:/Users/A%20B/x.json"
        );
    }

    #[gpui_kit::test]
    fn palette_ranks_hme_and_enter_selects_the_note(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));

            window.press("ctrl-p", cx);
            assert!(window.try_find("palette").is_some());
            window.input("hme", cx);
        })
        .expect("type query");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(command_rows(window), ["Home.md", "ahme.md"]);
        })
        .expect("rank notes");

        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.press("enter", cx))
            .expect("confirm note");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("palette").is_none());
            assert_eq!(window.find("note-0").selected(), Some(true));
            assert_eq!(window.find("note-1").selected(), Some(false));
        })
        .expect("selected note");
    }

    #[gpui_kit::test]
    fn keymap_override_replaces_the_default_and_dispatches(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let keymap = Keymap {
            bindings: [(
                "palette::OpenNotes".to_owned(),
                vec![
                    "ctrl-o".to_owned(),
                    "ctrl-shift-o".to_owned(),
                    "f6".to_owned(),
                ],
            )]
            .into_iter()
            .collect(),
        };
        let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-p", cx);
            assert!(window.try_find("palette").is_none());

            window.press("ctrl-o", cx);
            assert!(window.try_find("palette").is_some());
            window.press("escape", cx);
            assert!(window.try_find("palette").is_none());

            window.press("ctrl-shift-o", cx);
            assert!(window.try_find("palette").is_some());
            window.press("escape", cx);

            window.press("f6", cx);
            assert!(window.try_find("palette").is_some());
        })
        .expect("custom note switcher keys");
    }

    #[gpui_kit::test]
    fn save_keymap_override_dispatches_instead_of_ctrl_s(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let keymap = Keymap {
            bindings: [("note::SaveNote".to_owned(), vec!["ctrl-shift-s".to_owned()])]
                .into_iter()
                .collect(),
        };
        let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
            .expect("old save key");
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("unsaved note"),
            "# Alpha\n\n- one\n- two"
        );

        cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-s", cx))
            .expect("custom save key");
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("saved note"),
            "# Alpha\n\n- one\n- two!"
        );
    }

    #[gpui_kit::test]
    fn unknown_actions_and_keys_leave_defaults_working(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let keymap = Keymap {
            bindings: [
                ("future::Action".to_owned(), vec!["ctrl-o".to_owned()]),
                (
                    "palette::OpenNotes".to_owned(),
                    vec!["ctrl-banana".to_owned()],
                ),
            ]
            .into_iter()
            .collect(),
        };
        let (handle, _) = open_shell_with_keymap(Some(temp.path().to_path_buf()), &keymap, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-o", cx);
            assert!(window.try_find("palette").is_none());
            window.press("ctrl-p", cx);
            assert!(window.try_find("palette").is_some());
        })
        .expect("invalid entries fall back to defaults");
    }

    #[gpui_kit::test]
    fn empty_binding_array_disables_an_action(cx: &mut TestAppContext) {
        let keymap = Keymap {
            bindings: [("palette::OpenNotes".to_owned(), Vec::new())]
                .into_iter()
                .collect(),
        };
        let (handle, _) = open_shell_with_keymap(None, &keymap, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-p", cx);
            assert!(window.try_find("palette").is_none());
        })
        .expect("empty override disables the action");
    }

    #[gpui_kit::test]
    fn escape_closes_the_palette_before_clearing_the_query(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-p", cx);
            window.input("hme", cx);
            assert!(window.try_find("palette").is_some());

            window.press("escape", cx);
            assert!(window.try_find("palette").is_none());

            // Focus returns to the shell, so sidebar keys work again.
            window.press("down", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));
        })
        .expect("escape closes palette");
    }

    #[gpui_kit::test]
    fn palette_cancel_returns_focus_to_the_editor_that_opened_it(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            window.render_frame(cx);
            assert!(
                active_editor(shell.read(cx))
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window),
                "the editor starts focused"
            );
            window.press("ctrl-p", cx);
            assert!(window.try_find("palette").is_some());
            window.press("escape", cx);
            assert!(window.try_find("palette").is_none());
            assert!(
                active_editor(shell.read(cx))
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(window),
                "closing the switcher must return focus to the editor"
            );
            window.input("x", cx);
        })
        .expect("focus returns to the editor");
        cx.run_until_parked();

        assert!(
            cx.update(|cx| editor_value(shell.read(cx), cx))
                .contains('x'),
            "typing after cancel must reach the buffer"
        );
    }

    #[gpui_kit::test]
    fn command_palette_reloads_notes(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            assert_eq!(
                command_rows(window),
                [
                    "Reload notes",
                    "New note",
                    "Open in new tab",
                    "Search notes",
                    "Capture task",
                    "Show notes",
                    "Toggle calendar",
                    "Import ICS",
                    "Export ICS",
                    "Quit"
                ]
            );
        })
        .expect("command palette");

        write(&temp.path().join("added.md"), "added");

        cx.update_window(handle, |_, window, cx| window.press("enter", cx))
            .expect("run reload");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("palette").is_none());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("4 notes"), "status was {status:?}");
        })
        .expect("reloaded notes");
    }

    #[gpui_kit::test]
    fn command_palette_switches_mode_and_quits(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            shell.update(cx, |shell, cx| {
                if let Some(palette) = &shell.palette {
                    palette
                        .state
                        .update(cx, |state, cx| state.set_query("capture", window, cx));
                }
            });
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("open capture");
        cx.run_until_parked();

        let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
        assert_eq!(mode, Some(PaletteMode::Capture));

        cx.update_window(handle, |_, window, cx| {
            window.press("escape", cx);
            window.press("ctrl-shift-p", cx);
            shell.update(cx, |shell, cx| {
                if let Some(palette) = &shell.palette {
                    palette
                        .state
                        .update(cx, |state, cx| state.set_query("show notes", window, cx));
                }
            });
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("switch to note mode");
        cx.run_until_parked();

        let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
        assert_eq!(mode, Some(PaletteMode::Notes));

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-shift-p", cx);
            shell.update(cx, |shell, cx| {
                if let Some(palette) = &shell.palette {
                    palette
                        .state
                        .update(cx, |state, cx| state.set_query("quit", window, cx));
                }
            });
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("run quit");
        cx.run_until_parked();

        cx.update(|cx| assert!(shell.read(cx).palette.is_none()));
    }

    #[gpui_kit::test]
    fn new_note_creates_opens_and_refuses_dot_names(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-n", cx);
            window.input("project plan", cx);
            window.press("enter", cx);
        })
        .expect("create note");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("project plan.md")).expect("created note"),
            ""
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("palette").is_none());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("4 notes"), "status was {status:?}");
            assert!(window.find("note-path").label().is_some());
            assert_eq!(shell.read(cx).tabs.len(), 2);
        })
        .expect("new note open");

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-shift-n", cx);
            window.input(".hidden", cx);
            window.press("enter", cx);
        })
        .expect("refuse hidden name");
        assert!(!temp.path().join(".hidden.md").exists());
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let row = window.find("new-note-message");
            let message = row.label().expect("message");
            assert!(message.contains("dot-prefixed"), "message was {message:?}");
        })
        .expect("refusal shown");
    }

    #[gpui_kit::test]
    fn zoom_keys_scale_the_rem_and_clamp(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

        fn press(handle: AnyWindowHandle, key: &str, cx: &mut TestAppContext) {
            cx.update_window(handle, |_, window, cx| window.press(key, cx))
                .expect("zoom key");
            cx.run_until_parked();
        }
        fn rem(handle: AnyWindowHandle, cx: &mut TestAppContext) -> f32 {
            cx.update_window(handle, |_, window, _| f32::from(window.rem_size()))
                .expect("rem size")
        }

        assert_eq!(rem(handle, cx), 16.0);

        press(handle, "ctrl-=", cx);
        assert!((rem(handle, cx) - 17.6).abs() < 0.01);
        let label = cx
            .update_window(handle, |_, window, _| {
                window.find("status-zoom").label().map(str::to_owned)
            })
            .expect("zoom label");
        assert!(
            label.as_ref().is_some_and(|label| label.contains("110%")),
            "{label:?}"
        );

        press(handle, "ctrl--", cx);
        assert_eq!(rem(handle, cx), 16.0);

        for _ in 0..20 {
            press(handle, "ctrl--", cx);
        }
        assert!((rem(handle, cx) - 8.0).abs() < 0.01);
        assert_eq!(cx.update(|cx| shell.read(cx).zoom), 0.5);

        for _ in 0..30 {
            press(handle, "ctrl-=", cx);
        }
        assert!((rem(handle, cx) - 32.0).abs() < 0.01);
        assert_eq!(cx.update(|cx| shell.read(cx).zoom), 2.0);

        press(handle, "ctrl-0", cx);
        assert!((rem(handle, cx) - 16.0).abs() < 0.01);
    }

    #[gpui_kit::test]
    fn top_bar_file_menu_creates_a_note(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("top-bar").is_some());
            window.click("menu-file", cx);
            window.render_frame(cx);
            assert_eq!(
                menu_rows(window),
                [
                    "New note",
                    "Save",
                    "Go to note",
                    "Search notes",
                    "Reload notes",
                    "Quit"
                ]
            );
            window.click("menu-file-new-note", cx);
        })
        .expect("open new note from File menu");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("palette").is_some());
            window.input("from toolbar", cx);
            window.press("enter", cx);
        })
        .expect("create note");
        cx.run_until_parked();

        assert!(temp.path().join("from toolbar.md").is_file());
    }

    #[gpui_kit::test]
    fn top_bar_view_menu_exposes_panes(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("menu-view", cx);
            window.render_frame(cx);
            assert_eq!(
                menu_rows(window),
                [
                    "Notes",
                    "Tasks",
                    "Agenda",
                    "Projects",
                    "Toggle preview",
                    "Calendar",
                    "Zoom in",
                    "Zoom out",
                    "Reset zoom"
                ]
            );
            window.click("menu-view-zoom-in", cx);
            window.render_frame(cx);
            let label = window
                .find("status-zoom")
                .label()
                .expect("zoom label")
                .to_owned();
            assert!(label.contains("110%"), "{label:?}");
            assert!(menu_rows(window).is_empty());
        })
        .expect("view menu");
    }

    #[gpui_kit::test]
    fn top_bar_settings_menu_lists_config_files(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("menu-settings", cx);
            window.render_frame(cx);
            assert_eq!(
                menu_rows(window),
                [
                    "Open config folder",
                    "Open settings.json",
                    "Open keymap.json"
                ]
            );
        })
        .expect("settings menu");
    }

    #[gpui_kit::test]
    fn search_finds_body_hits_and_rebuilds_a_missing_index(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        assert!(!index.exists());
        let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index.clone(), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
            assert!(window.try_find("palette").is_some());
        })
        .expect("open search");
        settle_search(cx);
        assert!(index.exists(), "opening search rebuilt the missing index");

        cx.update_window(handle, |_, window, cx| window.input("needle", cx))
            .expect("type query");
        settle_search(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(command_rows(window), ["Alpha"]);
            let status = window.find("search-status");
            assert_eq!(status.label(), Some("1 match"));
            let row = window.find("search-hit-0");
            let row = row.label().expect("search row");
            assert!(row.contains("alpha.md"), "row: {row:?}");
            assert!(row.contains("[needle]"), "row: {row:?}");

            // Escape closes the overlay and returns focus to the shell.
            window.press("escape", cx);
            assert!(window.try_find("palette").is_none());
            window.press("down", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));

            // A title-only match is found too.
            window.press("ctrl-shift-f", cx);
        })
        .expect("search results");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.input("Beta", cx))
            .expect("title query");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(command_rows(window), ["Beta"]);
            assert_eq!(window.find("search-status").label(), Some("1 match"));
        })
        .expect("title match");
    }

    #[gpui_kit::test]
    fn search_enter_opens_the_note_at_the_first_match(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        let alpha = temp.path().join("alpha.md");
        let before = fs::read_to_string(&alpha).expect("alpha");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
        })
        .expect("open search");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.input("needle", cx))
            .expect("type query");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.press("enter", cx))
            .expect("open hit");
        cx.run_until_parked();

        let (path, text, selected) = cx.update(|cx| {
            let shell = shell.read(cx);
            let (path, content) = loaded_note(shell);
            let editor = active_editor(shell);
            (path, content.text, editor.read(cx).selected_range())
        });
        assert_eq!(path, "alpha.md");
        let expected = text.find("needle").expect("needle offset");
        assert_eq!(selected, expected..expected);
        assert_eq!(fs::read_to_string(&alpha).expect("alpha"), before);

        // A hit in another note arrives after its background read.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
        })
        .expect("open search again");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.input("another", cx))
            .expect("type second query");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.press("enter", cx))
            .expect("open second hit");
        cx.run_until_parked();

        let (path, text, selected) = cx.update(|cx| {
            let shell = shell.read(cx);
            let (path, content) = loaded_note(shell);
            let editor = active_editor(shell);
            (path, content.text, editor.read(cx).selected_range())
        });
        assert_eq!(path, "folder/beta.md");
        let expected = text.find("another").expect("another offset");
        assert_eq!(selected, expected..expected);
    }

    #[gpui_kit::test]
    fn search_empty_query_clears_and_no_matches_is_reported(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
        })
        .expect("open search");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("search-empty").label(),
                Some("Type to search notes")
            );
            window.input("needle", cx);
        })
        .expect("type query");
        settle_search(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(command_rows(window), ["Alpha"]);
            for _ in 0.."needle".len() {
                window.press("backspace", cx);
            }
        })
        .expect("clear query");
        settle_search(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(command_rows(window).is_empty());
            assert!(window.try_find("search-status").is_none());
            assert_eq!(
                window.find("search-empty").label(),
                Some("Type to search notes")
            );
            window.input("zzzz", cx);
        })
        .expect("no-match query");
        settle_search(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(command_rows(window).is_empty());
            assert!(window.try_find("search-status").is_none());
            assert_eq!(
                window.find("search-empty").label(),
                Some("No results found.")
            );
        })
        .expect("no matches");
    }

    #[gpui_kit::test]
    fn reload_notes_refreshes_the_search_index(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

        // Build the index once, then leave search.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
        })
        .expect("open search");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.press("escape", cx))
            .expect("close search");

        // A note added after the index was built is invisible until reload.
        write(&temp.path().join("fresh.md"), "# Fresh\n\nkumquat\n");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("reload notes");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| window.press("ctrl-shift-f", cx))
            .expect("reopen search");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.input("kumquat", cx))
            .expect("type query");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(command_rows(window), ["Fresh"]);
        })
        .expect("refreshed index");
    }

    #[gpui_kit::test]
    fn stale_search_result_cannot_replace_a_newer_query(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
            shell.update(cx, |shell, cx| {
                let hit = |path: &str, title: &str| SearchHit {
                    path: path.to_owned(),
                    title: title.to_owned(),
                    snippet: title.to_owned(),
                };
                shell.search_load_id = 2;
                shell.apply_search(1, Ok(vec![hit("alpha.md", "stale")]), cx);
                let palette = shell.palette.as_ref().expect("search palette");
                assert!(palette.hits.is_empty(), "stale result must be dropped");

                shell.apply_search(2, Ok(vec![hit("folder/beta.md", "fresh")]), cx);
                let palette = shell.palette.as_ref().expect("search palette");
                assert_eq!(palette.hits.len(), 1);
                assert_eq!(palette.hits[0].title, "fresh");
            });
        })
        .expect("stale search guard");
    }

    #[gpui_kit::test]
    fn search_enter_prompts_before_replacing_a_dirty_buffer(cx: &mut TestAppContext) {
        let temp = search_fixture();
        let index = temp.path().join("index.sqlite3");
        let alpha = temp.path().join("alpha.md");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();
        append_to_editor(handle, "dirty", cx);
        let on_disk = fs::read_to_string(&alpha).expect("alpha");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-f", cx);
        })
        .expect("open search");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| window.input("another", cx))
            .expect("type query");
        settle_search(cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(command_rows(window), ["Beta"]);
            window.press("enter", cx);
        })
        .expect("open hit");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("replace-prompt").is_some());
        })
        .expect("replace prompt");
        cx.update(|cx| {
            let shell = shell.read(cx);
            assert_eq!(loaded_note(shell).0, "alpha.md");
            assert!(shell.pending_replace.is_some());
            assert!(shell.palette.is_none());
        });
        assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("replace-discard", cx);
        })
        .expect("discard and open the hit");
        cx.run_until_parked();

        let (path, text, selected) = cx.update(|cx| {
            let shell = shell.read(cx);
            let (path, content) = loaded_note(shell);
            let editor = active_editor(shell);
            (path, content.text, editor.read(cx).selected_range())
        });
        assert_eq!(path, "folder/beta.md");
        let expected = text.find("another").expect("another offset");
        assert_eq!(selected, expected..expected);
    }

    fn link_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(
            &temp.path().join("alpha.md"),
            "# Alpha\n\nSee [[folder/beta|the beta]] and [[folder/beta#Beta]] too.\n",
        );
        write(
            &temp.path().join("folder/beta.md"),
            "# Beta\n\nBack to [[alpha]].\n",
        );
        temp
    }

    /// Put the editor caret at a byte offset, without changing the buffer.
    fn set_caret(shell: &Entity<Shell>, offset: usize, cx: &mut TestAppContext) {
        let editor = cx.update(|cx| active_editor(shell.read(cx)));
        cx.update(|cx| {
            editor.update(cx, |state, cx| state.set_selected_range(offset..offset, cx));
        });
    }

    fn press_ctrl_enter(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-enter", cx);
        })
        .expect("open link");
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn ctrl_enter_opens_a_wikilink_with_alias_and_heading(cx: &mut TestAppContext) {
        let temp = link_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();
        let text = cx.update(|cx| editor_value(shell.read(cx), cx));
        let alias = text.find("folder/beta|").expect("alias link") + 2;
        let heading = text.find("#Beta").expect("heading link") + 1;

        set_caret(&shell, alias, cx);
        press_ctrl_enter(handle, cx);
        assert_eq!(
            cx.update(|cx| loaded_note(shell.read(cx)).0),
            "folder/beta.md"
        );

        // Back to alpha: the heading suffix resolves to the same note.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-0", cx);
        })
        .expect("reopen alpha");
        cx.run_until_parked();
        set_caret(&shell, heading, cx);
        press_ctrl_enter(handle, cx);
        assert_eq!(
            cx.update(|cx| loaded_note(shell.read(cx)).0),
            "folder/beta.md"
        );
    }

    #[gpui_kit::test]
    fn ctrl_enter_creates_a_missing_wikilink_once(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(
            &temp.path().join("alpha.md"),
            "# Alpha\n\nDraft [[Fresh Note]].\n",
        );
        let created = temp.path().join("Fresh Note.md");
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();
        let offset = cx.update(|cx| {
            editor_value(shell.read(cx), cx)
                .find("Fresh Note")
                .expect("link")
                + 2
        });

        set_caret(&shell, offset, cx);
        press_ctrl_enter(handle, cx);
        assert_eq!(
            cx.update(|cx| loaded_note(shell.read(cx)).0),
            "Fresh Note.md"
        );
        assert_eq!(fs::read(&created).expect("created note"), b"");

        // The target now resolves, so a second open reads it instead of writing.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
        })
        .expect("reopen alpha");
        cx.run_until_parked();
        set_caret(&shell, offset, cx);
        press_ctrl_enter(handle, cx);
        assert_eq!(
            cx.update(|cx| loaded_note(shell.read(cx)).0),
            "Fresh Note.md"
        );
        assert_eq!(fs::read(&created).expect("created note"), b"");
        let copies = fs::read_dir(temp.path())
            .expect("vault")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name() == "Fresh Note.md")
            .count();
        assert_eq!(copies, 1);
    }

    #[gpui_kit::test]
    fn ctrl_enter_outside_a_link_shows_a_notice(cx: &mut TestAppContext) {
        let temp = link_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();

        set_caret(&shell, 0, cx);
        press_ctrl_enter(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("note-message").label(),
                Some("No link under the cursor.")
            );
        })
        .expect("render notice");
        assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");
    }

    #[gpui_kit::test]
    fn ctrl_enter_prompts_before_replacing_a_dirty_buffer(cx: &mut TestAppContext) {
        let temp = link_fixture();
        let alpha = temp.path().join("alpha.md");
        let on_disk = fs::read_to_string(&alpha).expect("alpha");
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();
        let offset = cx.update(|cx| {
            editor_value(shell.read(cx), cx)
                .find("folder/beta|")
                .expect("link")
                + 2
        });
        append_to_editor(handle, " dirty", cx);

        set_caret(&shell, offset, cx);
        press_ctrl_enter(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("replace-prompt").is_some());
        })
        .expect("replace prompt");
        cx.update(|cx| {
            let shell = shell.read(cx);
            assert_eq!(loaded_note(shell).0, "alpha.md");
            assert!(shell.pending_replace.is_some());
        });
        assert_eq!(fs::read_to_string(&alpha).expect("alpha"), on_disk);
    }

    #[gpui_kit::test]
    fn links_pane_lists_backlinks_and_opens_one(cx: &mut TestAppContext) {
        let temp = link_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, shell) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
        })
        .expect("open beta");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-links", cx);
        })
        .expect("open links pane");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("tab-links").selected(), Some(true));
            assert_eq!(window.find("backlink-0").label(), Some("alpha.md"));
            window.press("enter", cx);
        })
        .expect("open backlink by keyboard");
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");

        // Click-through works too.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .expect("reopen beta");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-links", cx);
        })
        .expect("reopen links pane");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("backlink-0", cx);
        })
        .expect("open backlink by click");
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "alpha.md");
    }

    #[gpui_kit::test]
    fn links_pane_shows_no_backlinks(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let index = temp.path().join("index.sqlite3");
        let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-links", cx);
        })
        .expect("open links pane");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("sidebar-empty").label(), Some("No backlinks"));
        })
        .expect("empty backlinks");
    }

    #[gpui_kit::test]
    fn links_pane_reports_a_missing_index_and_keeps_editing_usable(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-links", cx);
            window.render_frame(cx);
            let error = window.find("links-error");
            let error = error.label().expect("links error");
            assert!(error.contains("unavailable"), "error was {error:?}");
            window.click("tab-notes", cx);
        })
        .expect("index error");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-editor").is_some());
            window.press("ctrl-end", cx);
            window.input(" still editable", cx);
        })
        .expect("editing after index error");
        assert!(cx.update(|cx| editor_value(shell.read(cx), cx).ends_with(" still editable")));
    }

    #[gpui_kit::test]
    fn links_pane_refreshes_after_save(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("alpha.md"), "# Alpha\n");
        let index = temp.path().join("index.sqlite3");
        let (handle, _) = open_shell_with_index(Some(temp.path().to_path_buf()), index, cx);
        cx.run_until_parked();

        append_to_editor(handle, "\n[[alpha]]", cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("tab-links", cx);
        })
        .expect("open links pane");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("sidebar-empty").label(), Some("No backlinks"));
            window.press("ctrl-s", cx);
        })
        .expect("save while links are visible");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("backlink-0").label(), Some("alpha.md"));
        })
        .expect("refreshed backlinks");
    }

    /// Press Enter to focus the editor, then append `text` to the buffer.
    fn append_to_editor(handle: AnyWindowHandle, text: &str, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            window.press("ctrl-end", cx);
            window.input(text, cx);
        })
        .expect("edit note");
    }

    fn painted_text(window: &Window) -> Vec<String> {
        gpui_kit::base::test_support::texts(window)
            .into_iter()
            .filter(|snapshot| snapshot.visible())
            .map(|snapshot| snapshot.text().to_owned())
            .collect()
    }

    #[gpui_kit::test]
    fn editing_then_ctrl_s_writes_the_exact_buffer(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-dirty").is_none());
        })
        .expect("clean start");

        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("unsaved"), "status was {status:?}");
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            window.press("ctrl-s", cx);
        })
        .expect("save note");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
            "# Alpha\n\n- one\n- two!"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-dirty").is_none());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(!status.contains("unsaved"), "status was {status:?}");
        })
        .expect("clean after save");
        let (_, content) = cx.update(|cx| loaded_note(shell.read(cx)));
        assert_eq!(
            content,
            Vault::open(temp.path())
                .expect("open fixture")
                .read_note("alpha.md")
                .expect("read saved note")
        );
    }

    #[gpui_kit::test]
    fn external_change_refuses_save_and_reload_takes_the_disk_version(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        write(&temp.path().join("alpha.md"), "changed elsewhere\n");

        append_to_editor(handle, "!", cx);
        cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
            .expect("refused save");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("disk note"),
            "changed elsewhere\n"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-conflict").is_some());
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            assert_eq!(
                editor_value(shell.read(cx), cx),
                "# Alpha\n\n- one\n- two!",
                "the user buffer must survive the refusal"
            );
        })
        .expect("conflict shown");

        cx.update_window(handle, |_, window, cx| window.click("note-reload", cx))
            .expect("reload");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-conflict").is_none());
            assert!(window.try_find("note-dirty").is_none());
            assert_eq!(editor_value(shell.read(cx), cx), "changed elsewhere\n");
        })
        .expect("disk version loaded");
    }

    #[gpui_kit::test]
    fn explicit_overwrite_replaces_the_newer_disk_version(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        write(&temp.path().join("alpha.md"), "changed elsewhere\n");

        append_to_editor(handle, "!", cx);
        cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
            .expect("refused save");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.click("note-overwrite", cx))
            .expect("overwrite");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("read written note"),
            "# Alpha\n\n- one\n- two!"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-conflict").is_none());
            assert!(window.try_find("note-dirty").is_none());
            assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
        })
        .expect("conflict resolved");
    }

    #[gpui_kit::test]
    fn switching_with_unsaved_text_prompts_and_saves(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        append_to_editor(handle, "!", cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
        })
        .expect("open target");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(window.try_find("replace-prompt").is_some());
            assert_eq!(
                window.find("replace-prompt").label(),
                Some("Save changes to alpha.md before opening folder/beta.md?")
            );
            assert_eq!(shell.read(cx).tabs.len(), 1);
            window.click("replace-save", cx);
        })
        .expect("prompt then save");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("saved alpha"),
            "# Alpha\n\n- one\n- two!"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("folder/beta.md"));
            assert!(window.try_find("replace-prompt").is_none());
            assert_eq!(window.find("note-1").selected(), Some(true));
            assert_eq!(shell.read(cx).tabs.len(), 1);
        })
        .expect("replaced after save");
    }

    #[gpui_kit::test]
    fn failed_save_keeps_the_buffer_and_dirty_state(cx: &mut TestAppContext) {
        use std::os::unix::fs::PermissionsExt;

        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        append_to_editor(handle, "!", cx);
        let dir = temp.path().to_path_buf();
        let permissions = fs::metadata(&dir).expect("vault metadata").permissions();
        let mut readonly = permissions.clone();
        readonly.set_mode(0o555);
        fs::set_permissions(&dir, readonly).expect("make vault read-only");

        cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
            .expect("failed save");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window.find("note-message");
            let message = message.label().expect("save error");
            assert!(message.contains("write note"), "message was {message:?}");
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
        })
        .expect("save error shown");

        fs::set_permissions(&dir, permissions).expect("restore vault permissions");
        cx.update_window(handle, |_, window, cx| window.press("ctrl-s", cx))
            .expect("retry save");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
            "# Alpha\n\n- one\n- two!"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-dirty").is_none());
            assert!(window.try_find("note-message").is_none());
        })
        .expect("clean after retry");
    }

    #[gpui_kit::test]
    fn f5_switches_modes_without_losing_the_buffer_or_dirty_state(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-editor").is_some());
            assert_eq!(window.find("note-mode").label(), Some(RAW_MODE));

            window.press("f5", cx);
            window.render_frame(cx);
            assert!(window.try_find("note-preview").is_some());
            assert!(window.try_find("note-editor").is_none());
            assert_eq!(window.find("note-mode").label(), Some(PREVIEW_MODE));
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");

            window.press("f5", cx);
            window.render_frame(cx);
            assert!(window.try_find("note-editor").is_some());
            assert!(window.try_find("note-preview").is_none());
            assert_eq!(window.find("note-mode").label(), Some(RAW_MODE));
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            assert_eq!(editor_value(shell.read(cx), cx), "# Alpha\n\n- one\n- two!");
        })
        .expect("toggle modes");
    }

    #[gpui_kit::test]
    fn preview_follows_unsaved_buffer_edits(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| window.press("f5", cx))
            .expect("enter preview");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let texts = painted_text(window);
            assert!(
                texts.iter().any(|text| text.contains("two!")),
                "preview did not show the dirty buffer: {texts:?}"
            );

            window.press("f5", cx);
            window.input("?", cx);
            window.press("f5", cx);
        })
        .expect("edit then preview");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let texts = painted_text(window);
            assert!(
                texts.iter().any(|text| text.contains("two!?")),
                "preview did not follow the next edit: {texts:?}"
            );
        })
        .expect("preview follows the buffer");
    }

    #[gpui_kit::test]
    fn preview_hides_the_yaml_frontmatter_envelope(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(
            &temp.path().join("note.md"),
            "---\ntitle: Hidden\n---\n\n# Body\n\nVisible text\n",
        );
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.press("f5", cx);
            window.render_frame(cx);
            let texts = painted_text(window);
            assert!(
                texts.iter().any(|text| text.contains("Visible text")),
                "preview lost the body: {texts:?}"
            );
            assert!(
                !texts.iter().any(|text| text.contains("title: Hidden")),
                "preview rendered the frontmatter: {texts:?}"
            );
        })
        .expect("preview without frontmatter");
    }

    #[gpui_kit::test]
    fn saving_from_preview_writes_the_buffer_and_still_refuses_external_changes(
        cx: &mut TestAppContext,
    ) {
        let temp = note_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| {
            window.press("f5", cx);
            window.render_frame(cx);
            assert!(window.try_find("note-preview").is_some());
            window.press("ctrl-s", cx);
        })
        .expect("save from preview");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("read saved note"),
            "# Alpha\n\n- one\n- two!"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-preview").is_some());
            assert!(window.try_find("note-dirty").is_none());
        })
        .expect("clean preview after save");

        write(&temp.path().join("alpha.md"), "changed elsewhere\n");
        cx.update_window(handle, |_, window, cx| {
            window.press("f5", cx);
            window.input("?", cx);
            window.press("f5", cx);
            window.render_frame(cx);
            window.press("ctrl-s", cx);
        })
        .expect("refused save from preview");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("disk note"),
            "changed elsewhere\n"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-preview").is_some());
            assert!(window.try_find("note-conflict").is_some());
            assert_eq!(window.find("note-dirty").label(), Some("unsaved"));
            window.click("note-reload", cx);
        })
        .expect("reload from preview");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("note-conflict").is_none());
            assert!(window.try_find("note-dirty").is_none());
            assert_eq!(editor_value(shell.read(cx), cx), "changed elsewhere\n");
            let texts = painted_text(window);
            assert!(
                texts.iter().any(|text| text.contains("changed elsewhere")),
                "preview did not take the disk version: {texts:?}"
            );
        })
        .expect("reloaded preview");
    }

    fn task_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(
            &temp.path().join("alpha.md"),
            "# Alpha\n\n- [ ] alpha task 📅 2026-11-20 project: app\n\
             - [x] done task 📅 2026-11-19\n\
             - [ ] later task ⏫\n",
        );
        write(
            &temp.path().join("folder/beta.md"),
            "- [ ] beta task ⏳ 2026-11-21 repo: sic follow-up: #42\n",
        );
        temp
    }

    fn open_task_pane(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-t", cx);
        })
        .expect("open tasks");
        cx.run_until_parked();
    }

    /// A vault with one open task per agenda group, plus a done and a cancelled task.
    fn agenda_fixture() -> (TempDir, String, String, String) {
        let today = jiff::ZonedDateTime::now().date();
        let yesterday = today.yesterday().expect("yesterday");
        let tomorrow = today.tomorrow().expect("tomorrow");
        let later = tomorrow.tomorrow().expect("day after tomorrow");
        let temp = tempfile::tempdir().expect("temp vault");
        write(
            &temp.path().join("alpha.md"),
            &format!(
                "- [ ] overdue task 📅 {yesterday}\n\
                 - [x] done task 📅 {yesterday}\n\
                 - [ ] today task 📅 {today} project: app\n"
            ),
        );
        write(
            &temp.path().join("folder/beta.md"),
            &format!(
                "- [ ] tomorrow task 📅 {tomorrow}\n\
                 - [ ] later task 📅 {later}\n\
                 - [ ] no due task\n\
                 - [-] cancelled task 📅 {today}\n"
            ),
        );
        (
            temp,
            today.to_string(),
            tomorrow.to_string(),
            later.to_string(),
        )
    }

    fn open_agenda_pane(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-g", cx);
        })
        .expect("open agenda");
        cx.run_until_parked();
    }

    fn open_project_pane(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-b", cx);
        })
        .expect("open projects");
        cx.run_until_parked();
    }

    /// Two valid projects, one bad project file, a linked repo and
    /// tasks for `Sic` and `Other`.
    fn project_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        init_repo(&temp.path().join("repo"));
        write(
            &temp.path().join("Projects/Sic.md"),
            "\
---
type: project
title: Sic
status: active
owners: [alice, bob]
repos: [repo, missing]
milestones:
  - name: Model
    due: 2026-12-01
  - name: Ship
    due: 2027-01-15
    done: true
  - name: Later
---
# Sic
",
        );
        write(
            &temp.path().join("Projects/Old.md"),
            "---\ntype: project\ntitle: Old\nstatus: done\n---\n",
        );
        write(
            &temp.path().join("Projects/Broken.md"),
            "---\ntype: project\ntitle: Broken\nmilestones:\n  - name: Bad\n    due: nope\n---\n",
        );
        write(
            &temp.path().join("alpha.md"),
            "\
- [ ] model task 📅 2026-12-01 project: Sic
- [ ] other task project: Other
- [x] old task project: Sic
",
        );
        write(&temp.path().join("plain.md"), "# Plain\n");
        temp
    }

    fn calendar_fixture() -> (TempDir, jiff::civil::Date, jiff::civil::Date) {
        let today = jiff::ZonedDateTime::now().date();
        let tomorrow = today.tomorrow().expect("tomorrow");
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("note.md"), "# Note\n");
        write(
            &temp.path().join("calendar/one.ics"),
            &format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:all-day\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Release day\r\nEND:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:timed\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{today}T090000\r\nSUMMARY:Standup\r\nEND:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:focus\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{today}T150000\r\nSUMMARY:Focus block\r\nEND:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:cancelled\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{today}T100000\r\nSTATUS:CANCELLED\r\nSUMMARY:Hidden\r\n\
                 END:VEVENT\r\n\
                 BEGIN:VEVENT\r\nUID:recurring\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:{tomorrow}T120000\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Weekly\r\n\
                 END:VEVENT\r\nEND:VCALENDAR\r\n",
                today = today.strftime("%Y%m%d"),
                tomorrow = tomorrow.strftime("%Y%m%d"),
            ),
        );
        (temp, today, tomorrow)
    }

    fn open_calendar(handle: AnyWindowHandle, cx: &mut TestAppContext) {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-c", cx);
        })
        .expect("open calendar");
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn calendar_month_shows_events_and_navigates(cx: &mut TestAppContext) {
        let (temp, today, tomorrow) = calendar_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        let month = calendar_view::month_label(today);
        let week = calendar_view::week_label(&calendar_view::week_days(tomorrow));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert!(window.try_find("calendar").is_some());
            assert!(window.try_find("calendar-month-grid").is_some());
            assert_eq!(window.find("status-vault").label(), Some("4 events"));
            assert_eq!(window.find("calendar-title").label(), Some(month.as_str()));
            assert_eq!(
                window.find(format!("calendar-day-{today}")).label(),
                Some(today.to_string().as_str())
            );
            assert_eq!(
                window.find(format!("calendar-day-{today}")).selected(),
                Some(true)
            );
            assert_eq!(window.find_all_by_label("Release day").len(), 1);
            assert!(window.try_find_by_label("09:00 Standup").is_none());
            assert_eq!(window.find_all_by_label("12:00 ↻ Weekly").len(), 1);
            assert!(window.try_find_by_label("Hidden").is_none());

            // Selected day follows the arrow keys; pagedown moves a month and t returns.
            window.press("left", cx);
            assert_eq!(
                window
                    .find(format!(
                        "calendar-day-{}",
                        today.yesterday().expect("yesterday")
                    ))
                    .selected(),
                Some(true)
            );
            window.press("right", cx);
            window.press("pagedown", cx);
            let next_month = today
                .checked_add(jiff::Span::new().months(1))
                .expect("next month");
            assert_eq!(
                window.find("calendar-title").label(),
                Some(calendar_view::month_label(next_month).as_str())
            );
            window.press("t", cx);

            // The extra events on today are behind a link that opens the week.
            let more = format!("calendar-more-{today}");
            assert_eq!(window.find(more.clone()).label(), Some("+2 more"));
            window.click(more, cx);
            assert!(window.try_find("calendar-week-grid").is_some());
            assert_eq!(
                window.find(format!("calendar-day-{today}")).selected(),
                Some(true)
            );
            assert_eq!(window.find_all_by_label("09:00 Standup").len(), 1);
            assert_eq!(window.find_all_by_label("15:00 Focus block").len(), 1);
            window.press("m", cx);
            assert!(window.try_find("calendar-month-grid").is_some());

            // A day click selects that cell; the week view lists the same events.
            window.click(format!("calendar-day-{tomorrow}"), cx);
            assert_eq!(
                window.find(format!("calendar-day-{tomorrow}")).selected(),
                Some(true)
            );
            // The cell center can land on an event pill, which opens its editor.
            if window.try_find("calendar-editor").is_some() {
                window.click("calendar-editor-cancel", cx);
            }
            window.press("w", cx);
            assert!(window.try_find("calendar-week-grid").is_some());
            assert_eq!(window.find("calendar-title").label(), Some(week.as_str()));
            assert_eq!(window.find_all_by_label("12:00 ↻ Weekly").len(), 1);

            window.press("m", cx);
            assert!(window.try_find("calendar-month-grid").is_some());
            window.press("escape", cx);
            assert!(window.try_find("calendar").is_none());
            window.press("ctrl-shift-c", cx);
            assert!(window.try_find("calendar").is_some());
            window.press("ctrl-shift-c", cx);
            assert!(window.try_find("calendar").is_none());
        })
        .expect("calendar month view");

        // Opening the calendar and closing it keeps an unsaved buffer intact.
        append_to_editor(handle, " draft", cx);
        open_calendar(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("calendar").is_some());
            assert_eq!(
                window.find("status-vault").label(),
                Some("4 events · unsaved")
            );
            window.press("ctrl-shift-c", cx);
        })
        .expect("close calendar");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("calendar").is_none());
            assert!(window.try_find("note-dirty").is_some());
        })
        .expect("note content restored");
        cx.update(|cx| {
            assert!(editor_value(shell.read(cx), cx).ends_with(" draft"));
        });
    }

    #[gpui_kit::test]
    fn calendar_missing_folder_and_bad_resource_are_visible(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("note.md"), "# Note\n");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let empty = window
                .find("calendar-empty")
                .label()
                .expect("empty label")
                .to_owned();
            assert!(empty.contains("No calendar folder"), "{empty}");
        })
        .expect("missing calendar folder");

        write(&temp.path().join("calendar/bad.ics"), "not a calendar");
        // Anchor the event to today so the month view does not age out of the fixture.
        let today = jiff::ZonedDateTime::now().date().strftime("%Y%m%d");
        write(
            &temp.path().join("calendar/good.ics"),
            &format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:good\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Good event\r\n\
                 END:VEVENT\r\nEND:VCALENDAR\r\n"
            ),
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("r", cx);
        })
        .expect("reload calendar");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let warning = window
                .find("calendar-warning")
                .label()
                .expect("warning label")
                .to_owned();
            assert!(warning.contains("bad.ics"), "{warning}");
            assert_eq!(window.find_all_by_label("Good event").len(), 1);

            // Selecting a note leaves the calendar for that note.
            window.click("note-0", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar").is_none());
        })
        .expect("warning and good sibling");
    }

    #[gpui_kit::test]
    fn calendar_editor_creates_edits_and_deletes_events(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("note.md"), "# Note\n");
        let today = jiff::ZonedDateTime::now().date();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        // n opens a new event on the selected day; Enter saves it.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("n", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            assert_eq!(
                window.find("calendar-editor-hint").label(),
                Some("enter save · esc cancel")
            );
            assert!(window.try_find("calendar-editor-delete").is_none());
            window.input("New event", cx);
            window.press("enter", cx);
        })
        .expect("create event");
        cx.run_until_parked();

        let created = fs::read_dir(temp.path().join("calendar"))
            .expect("calendar dir")
            .map(|entry| entry.expect("entry").path())
            .find(|path| {
                fs::read_to_string(path).is_ok_and(|text| text.contains("SUMMARY:New event"))
            })
            .expect("created event file");
        let created_text = fs::read_to_string(&created).expect("created text");
        assert!(
            created_text.contains(&format!("DTSTART;VALUE=DATE:{}", today.strftime("%Y%m%d"))),
            "{created_text}"
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all_by_label("New event").len(), 1);

            // The new all-day event sorts first on today's cell; clicking edits it.
            window.click(format!("calendar-event-{today}-0"), cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            assert!(window.try_find("calendar-editor-delete").is_some());
            window.press("ctrl-a", cx);
            window.input("Renamed", cx);
            window.press("enter", cx);
        })
        .expect("edit event");
        cx.run_until_parked();

        let renamed_text = fs::read_to_string(&created).expect("edited text");
        assert!(renamed_text.contains("SUMMARY:Renamed"), "{renamed_text}");
        assert!(!renamed_text.contains("SUMMARY:New event"));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all_by_label("Renamed").len(), 1);

            // The renamed event is now the only row in today's cell.
            window.click(format!("calendar-event-{today}-0"), cx);
            window.render_frame(cx);
            window.click("calendar-editor-delete", cx);
        })
        .expect("delete event");
        cx.run_until_parked();
        assert!(!created.exists());

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_none());
            assert_eq!(window.find_all_by_label("Renamed").len(), 0);
        })
        .expect("deleted event gone");
        cx.update(|cx| {
            assert!(shell.read(cx).calendar_editor.is_none());
        });
    }

    #[gpui_kit::test]
    fn calendar_editor_validates_and_creates_the_missing_folder(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("note.md"), "# Note\n");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("calendar-empty").is_some());
            window.press("n", cx);
            window.render_frame(cx);
            window.input("First event", cx);

            // Put bad text in the date field; saving keeps the overlay open.
            let date = shell
                .read(cx)
                .calendar_editor
                .as_ref()
                .expect("editor")
                .date
                .clone();
            shell.update(cx, |_, cx| {
                date.update(cx, |state, cx| state.focus(window, cx));
            });
            window.render_frame(cx);
            window.press("ctrl-a", cx);
            window.input("2026-13-40", cx);
            let typed = shell
                .read(cx)
                .calendar_editor
                .as_ref()
                .expect("editor")
                .date
                .read(cx)
                .value()
                .to_string();
            assert_eq!(typed, "2026-13-40");
            window.click("calendar-editor-save", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            let message = window
                .find("calendar-editor-message")
                .label()
                .expect("validation message")
                .to_owned();
            assert!(message.contains("YYYY-MM-DD"), "{message}");
        })
        .expect("invalid date");
        assert!(!temp.path().join("calendar").exists());

        // Escape cancels; a fresh form then creates the folder on save.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("escape", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_none());
            window.press("n", cx);
            window.render_frame(cx);
            window.input("First event", cx);
            window.press("enter", cx);
        })
        .expect("valid event");
        cx.run_until_parked();

        assert!(temp.path().join("calendar").is_dir());
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all_by_label("First event").len(), 1);
        })
        .expect("event rendered");
    }

    #[gpui_kit::test]
    fn calendar_import_and_export_use_typed_paths_without_overwriting(cx: &mut TestAppContext) {
        let (temp, today, _) = calendar_fixture();
        let source_dir = tempfile::tempdir().expect("source dir");
        let source = source_dir.path().join("incoming.ics");
        write(
            &source,
            &format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:imported\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART;VALUE=DATE:{}\r\nSUMMARY:Imported event\r\nEND:VEVENT\r\n\
                 END:VCALENDAR\r\n",
                today.strftime("%Y%m%d")
            ),
        );
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        // The next prompt takes the ICS path.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            shell.update(cx, |shell, cx| {
                if let Some(palette) = &shell.palette {
                    palette
                        .state
                        .update(cx, |state, cx| state.set_query("Import", window, cx));
                }
            });
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("open import prompt");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.input(source.to_str().expect("source path"), cx);
            window.press("enter", cx);
        })
        .expect("import from palette");
        cx.run_until_parked();

        assert!(temp.path().join("calendar/imported.ics").is_file());
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find_all_by_label("Imported event").len(), 1);
            let notice = window
                .find("calendar-notice")
                .label()
                .expect("notice")
                .to_owned();
            assert!(notice.contains("Imported 1 item"), "notice was {notice:?}");
        })
        .expect("imported event shown");

        // `e` opens the export prompt; the destination is written once.
        let export = temp.path().join("export.ics");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("e", cx);
        })
        .expect("open export prompt");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.input(export.to_str().expect("export path"), cx);
            window.press("enter", cx);
        })
        .expect("export from calendar key");
        cx.run_until_parked();

        let written = fs::read_to_string(&export).expect("exported file");
        assert!(written.contains("SUMMARY:Imported event"), "{written}");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let notice = window
                .find("calendar-notice")
                .label()
                .expect("notice")
                .to_owned();
            assert!(notice.contains("Exported 6 items"), "notice was {notice:?}");
        })
        .expect("export notice");

        // A second export to the same path is refused and the file stays as it was.
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("e", cx);
        })
        .expect("open refused export prompt");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.input(export.to_str().expect("export path"), cx);
            window.press("enter", cx);
        })
        .expect("submit refused export");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window
                .find("ics-message")
                .label()
                .expect("export error")
                .to_owned();
            assert!(
                message.contains("already exists"),
                "message was {message:?}"
            );
            assert!(window.try_find("palette").is_some());
        })
        .expect("refused overwrite");
        assert_eq!(fs::read_to_string(&export).expect("exported file"), written);
    }

    #[gpui_kit::test]
    fn agenda_tab_groups_tasks_and_opens_notes(cx: &mut TestAppContext) {
        let (temp, today, tomorrow, later) = agenda_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_agenda_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("tab-agenda").selected(), Some(true));
            assert_eq!(window.find("tab-tasks").selected(), Some(false));
            assert_eq!(window.find("agenda-group-overdue").label(), Some("Overdue"));
            assert_eq!(window.find("agenda-group-today").label(), Some("Today"));
            assert_eq!(
                window.find("agenda-group-tomorrow").label(),
                Some("Tomorrow")
            );
            assert_eq!(
                window.find(format!("agenda-group-{later}")).label(),
                Some(later.as_str())
            );
            assert_eq!(
                window.find("agenda-group-no-due").label(),
                Some("No due date")
            );
            let overdue_row = window.find("task-0");
            let overdue = overdue_row.label().expect("overdue label");
            assert!(
                overdue.starts_with("[ ] overdue task · due "),
                "label was {overdue:?}"
            );
            let today_task = format!("[ ] today task · due {today} · project app");
            assert_eq!(window.find("task-1").label(), Some(today_task.as_str()));
            let tomorrow_task = format!("[ ] tomorrow task · due {tomorrow}");
            assert_eq!(window.find("task-2").label(), Some(tomorrow_task.as_str()));
            let later_task = format!("[ ] later task · due {later}");
            assert_eq!(window.find("task-3").label(), Some(later_task.as_str()));
            assert_eq!(window.find("task-4").label(), Some("[ ] no due task"));
            assert!(window.try_find("task-5").is_none(), "done task is hidden");
            assert!(
                window.try_find("task-6").is_none(),
                "cancelled task is hidden"
            );
            assert_eq!(window.find("task-0").selected(), Some(true));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("5 open tasks"), "status was {status:?}");

            window.press("down", cx);
            assert_eq!(window.find("task-1").selected(), Some(true));
            window.press("down", cx);
            assert_eq!(window.find("task-2").selected(), Some(true));
            window.press("end", cx);
            assert_eq!(window.find("task-4").selected(), Some(true));
            window.press("up", cx);
            assert_eq!(window.find("task-3").selected(), Some(true));
            window.press("home", cx);
            assert_eq!(window.find("task-0").selected(), Some(true));
            window.press("down", cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .expect("agenda navigation");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("folder/beta.md"));
            assert_eq!(window.find("tab-notes").selected(), Some(true));
        })
        .expect("opened agenda note");
    }

    #[gpui_kit::test]
    fn agenda_toggle_removes_the_done_task_and_keeps_selection_visible(cx: &mut TestAppContext) {
        let (temp, _, _, _) = agenda_fixture();
        let alpha = temp.path().join("alpha.md");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_agenda_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("down", cx);
            assert_eq!(window.find("task-1").selected(), Some(true));
            window.press("space", cx);
        })
        .expect("toggle today task");
        cx.run_until_parked();

        let text = fs::read_to_string(&alpha).expect("toggled alpha");
        assert!(text.contains("- [x] today task"));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(
                window.try_find("agenda-group-today").is_none(),
                "today group should be empty"
            );
            assert_eq!(window.find("task-1").selected(), Some(true));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("4 open tasks"), "status was {status:?}");
        })
        .expect("agenda refreshed");
    }

    #[gpui_kit::test]
    fn agenda_refreshes_after_capture(cx: &mut TestAppContext) {
        let (temp, _, _, _) = agenda_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_agenda_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-n", cx);
            window.input("captured task", cx);
            window.press("enter", cx);
        })
        .expect("capture from agenda");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let labels: Vec<String> = (0..7)
                .filter_map(|index| {
                    window
                        .try_find(format!("task-{index}"))
                        .and_then(|row| row.label().map(str::to_owned))
                })
                .collect();
            assert!(
                labels.iter().any(|label| label == "[ ] captured task"),
                "captured task missing from {labels:?}"
            );
            assert_eq!(
                window.find("agenda-group-no-due").label(),
                Some("No due date")
            );
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("6 open tasks"), "status was {status:?}");
        })
        .expect("captured task in agenda");
    }

    #[gpui_kit::test]
    fn agenda_refreshes_after_saving_the_open_note(cx: &mut TestAppContext) {
        let (temp, today, _, _) = agenda_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, &format!("- [ ] saved task 📅 {today}"), cx);
        open_agenda_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("5 open tasks"), "status was {status:?}");

            window.press("ctrl-s", cx);
        })
        .expect("save from agenda");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let today_task = format!("[ ] saved task · due {today}");
            let labels: Vec<String> = (0..8)
                .filter_map(|index| {
                    window
                        .try_find(format!("task-{index}"))
                        .and_then(|row| row.label().map(str::to_owned))
                })
                .collect();
            assert!(
                labels.iter().any(|label| label == &today_task),
                "saved task missing from {labels:?}"
            );
            assert_eq!(window.find("agenda-group-today").label(), Some("Today"));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("6 open tasks"), "status was {status:?}");
        })
        .expect("saved task in agenda");
    }

    #[gpui_kit::test]
    fn sidebar_hint_names_the_pane_keys_and_escape_returns_to_notes(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("pane-hint").label(),
                Some("space toggle · enter open")
            );
            window.press("escape", cx);
            window.render_frame(cx);
            assert_eq!(window.find("tab-notes").selected(), Some(true));
            assert_eq!(
                window.find("pane-hint").label(),
                Some("enter open · ctrl-p switcher")
            );
        })
        .expect("hint and escape");
    }

    #[gpui_kit::test]
    fn tasks_tab_lists_open_tasks_first_with_metadata(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("tab-tasks").selected(), Some(true));
            assert_eq!(window.find("tab-notes").selected(), Some(false));
            assert_eq!(
                window.find("task-0").label(),
                Some("[ ] alpha task · due 2026-11-20 · project app")
            );
            assert_eq!(window.find("task-1").label(), Some("[ ] later task · high"));
            assert_eq!(
                window.find("task-2").label(),
                Some("[ ] beta task · scheduled 2026-11-21 · repo sic · follow-up #42")
            );
            assert_eq!(
                window.find("task-3").label(),
                Some("[x] done task · due 2026-11-19")
            );
            assert_eq!(window.find("task-0").selected(), Some(true));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("4 tasks"), "status was {status:?}");
        })
        .expect("render tasks");
    }

    #[gpui_kit::test]
    fn task_keys_open_the_source_note(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("end", cx);
            assert_eq!(window.find("task-3").selected(), Some(true));
            window.press("home", cx);
            window.press("down", cx);
            window.press("down", cx);
            assert_eq!(window.find("task-2").selected(), Some(true));
            window.press("enter", cx);
        })
        .expect("navigate tasks");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("folder/beta.md"));
            assert_eq!(window.find("note-1").selected(), Some(true));
            assert_eq!(window.find("tab-notes").selected(), Some(true));
            assert!(window.try_find("task-list").is_none());
        })
        .expect("open task note");
    }

    #[gpui_kit::test]
    fn space_toggles_a_task_in_a_closed_note_and_back(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let beta = temp.path().join("folder/beta.md");
        let original = fs::read_to_string(&beta).expect("beta fixture");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("down", cx);
            window.press("down", cx);
            assert_eq!(window.find("task-2").selected(), Some(true));
            window.press("space", cx);
        })
        .expect("toggle beta");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(&beta).expect("toggled beta"),
            "- [x] beta task ⏳ 2026-11-21 repo: sic follow-up: #42\n"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            // The open alpha note is untouched and stays clean.
            assert!(window.try_find("note-dirty").is_none());
            assert_eq!(
                window.find("task-3").label(),
                Some("[x] beta task · scheduled 2026-11-21 · repo sic · follow-up #42")
            );
            window.press("end", cx);
            window.press("space", cx);
        })
        .expect("toggle beta back");
        cx.run_until_parked();

        assert_eq!(fs::read_to_string(&beta).expect("restored beta"), original);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("task-2").label(),
                Some("[ ] beta task · scheduled 2026-11-21 · repo sic · follow-up #42")
            );
        })
        .expect("beta open again");
    }

    #[gpui_kit::test]
    fn toggling_the_open_note_updates_the_editor_without_dirtying_it(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("space", cx);
        })
        .expect("toggle alpha");
        cx.run_until_parked();

        let expected = "# Alpha\n\n- [x] alpha task 📅 2026-11-20 project: app\n\
                        - [x] done task 📅 2026-11-19\n\
                        - [ ] later task ⏫\n";
        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("toggled alpha"),
            expected
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(editor_value(shell.read(cx), cx), expected);
            assert!(window.try_find("note-dirty").is_none());
        })
        .expect("clean editor");
        let (_, content) = cx.update(|cx| loaded_note(shell.read(cx)));
        assert_eq!(
            content,
            Vault::open(temp.path())
                .expect("open fixture")
                .read_note("alpha.md")
                .expect("read toggled note")
        );
    }

    #[gpui_kit::test]
    fn toggling_a_task_in_a_dirty_note_is_refused(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let original = fs::read_to_string(temp.path().join("alpha.md")).expect("alpha fixture");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("space", cx);
        })
        .expect("refused toggle");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("unsaved alpha"),
            original
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("task-message").label(),
                Some(UNSAVED_TASK_TOGGLE)
            );
            assert_eq!(window.find("task-0").selected(), Some(true));
        })
        .expect("refusal shown");
    }

    #[gpui_kit::test]
    fn a_stale_task_row_writes_nothing_and_refreshes(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);
        write(&temp.path().join("alpha.md"), "changed outside\n");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("space", cx);
        })
        .expect("stale toggle");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("external alpha"),
            "changed outside\n"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window.find("task-message");
            assert_eq!(message.label(), Some(STALE_TASK));
            // The refresh dropped alpha's tasks; only beta's task remains.
            assert_eq!(
                window.find("task-0").label(),
                Some("[ ] beta task · scheduled 2026-11-21 · repo sic · follow-up #42")
            );
            assert!(window.try_find("task-1").is_none());
        })
        .expect("stale row refreshed");
    }

    #[gpui_kit::test]
    fn quick_capture_creates_inbox_and_appends_in_order(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("empty vault");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        let inbox = temp.path().join("Inbox.md");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-n", cx);
            window.input("discard me", cx);
            window.press("escape", cx);
        })
        .expect("cancel capture");
        cx.run_until_parked();
        assert!(!inbox.exists(), "Escape must write nothing");

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-n", cx);
            window.press("enter", cx);
        })
        .expect("empty capture");
        cx.run_until_parked();
        assert!(!inbox.exists(), "empty title must write nothing");

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-n", cx);
            window.input("buy milk 📅 2026-12-01", cx);
            window.press("enter", cx);
        })
        .expect("first capture");
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(&inbox).expect("inbox"),
            "- [ ] buy milk 📅 2026-12-01\n"
        );

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-n", cx);
            window.input("ship it", cx);
            window.press("enter", cx);
        })
        .expect("second capture");
        cx.run_until_parked();
        assert_eq!(
            fs::read_to_string(&inbox).expect("inbox"),
            "- [ ] buy milk 📅 2026-12-01\n- [ ] ship it\n"
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-0").label(), Some("Inbox.md"));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("1 note"), "status was {status:?}");
        })
        .expect("inbox listed");
    }

    #[gpui_kit::test]
    fn quick_capture_refreshes_the_tasks_pane(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-n", cx);
            window.input("captured task 📅 2026-12-02", cx);
            window.press("enter", cx);
        })
        .expect("capture task");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(temp.path().join("Inbox.md")).expect("inbox"),
            "- [ ] captured task 📅 2026-12-02\n"
        );
        let selected = cx.update(|cx| {
            let shell = shell.read(cx);
            shell
                .vault
                .as_ref()
                .and_then(|view| view.selected_path().map(str::to_owned))
        });
        assert_eq!(selected.as_deref(), Some("alpha.md"));
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let labels: Vec<String> = (0..5)
                .filter_map(|index| {
                    window
                        .try_find(format!("task-{index}"))
                        .and_then(|row| row.label().map(str::to_owned))
                })
                .collect();
            assert!(
                labels
                    .iter()
                    .any(|label| label == "[ ] captured task · due 2026-12-02"),
                "captured task missing from {labels:?}"
            );
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("5 tasks"), "status was {status:?}");
        })
        .expect("captured task listed");
    }

    #[gpui_kit::test]
    fn quick_capture_refuses_a_dirty_inbox_and_updates_a_clean_one(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("vault");
        let inbox = temp.path().join("Inbox.md");
        write(&inbox, "# Inbox\n");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-n", cx);
            window.input("late", cx);
            window.press("enter", cx);
        })
        .expect("refused capture");
        cx.run_until_parked();

        assert_eq!(
            fs::read_to_string(&inbox).expect("dirty inbox"),
            "# Inbox\n"
        );
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("capture-message").label(),
                Some(UNSAVED_CAPTURE)
            );
            assert!(window.try_find("palette").is_some());
        })
        .expect("refusal stays in the prompt");

        cx.update_window(handle, |_, window, cx| {
            window.press("escape", cx);
            window.press("ctrl-s", cx);
        })
        .expect("save inbox");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-n", cx);
            window.input("after save", cx);
            window.press("enter", cx);
        })
        .expect("capture after save");
        cx.run_until_parked();

        let saved = fs::read_to_string(&inbox).expect("updated inbox");
        assert_eq!(saved, "# Inbox\n!\n- [ ] after save\n");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(editor_value(shell.read(cx), cx), saved);
            assert!(window.try_find("note-dirty").is_none());
        })
        .expect("clean open inbox");
    }

    #[gpui_kit::test]
    fn opening_a_task_with_an_unsaved_buffer_prompts(cx: &mut TestAppContext) {
        let temp = task_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "!", cx);
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("down", cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .expect("open task with dirty buffer");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(window.try_find("replace-prompt").is_some());
            assert_eq!(window.find("tab-notes").selected(), Some(true));
        })
        .expect("prompted task switch");
    }

    #[gpui_kit::test]
    fn empty_vault_has_no_tasks(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("empty vault");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("sidebar-empty").label(), Some("No tasks"));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("0 tasks"), "status was {status:?}");
        })
        .expect("empty tasks");

        open_agenda_pane(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("tab-agenda").selected(), Some(true));
            assert_eq!(window.find("sidebar-empty").label(), Some("No tasks"));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("0 open tasks"), "status was {status:?}");
        })
        .expect("empty agenda");

        open_project_pane(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("tab-projects").selected(), Some(true));
            assert_eq!(window.find("sidebar-empty").label(), Some("No projects"));
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("0 projects"), "status was {status:?}");
        })
        .expect("empty projects");
    }

    struct FakeForge {
        states: BTreeMap<String, Result<FollowUpState, String>>,
    }

    impl Forge for FakeForge {
        fn resolve(&self, link: &FollowUp) -> Result<FollowUpState, ForgeError> {
            match self.states.get(&link.url()) {
                Some(Ok(state)) => Ok(state.clone()),
                Some(Err(message)) => Err(ForgeError::Api(message.clone())),
                None => Err(ForgeError::Api(format!("missing {}", link.url()))),
            }
        }
    }

    fn follow_up_state(title: &str, state: LinkState) -> FollowUpState {
        FollowUpState {
            title: title.to_owned(),
            state,
            updated: None,
        }
    }

    fn follow_up_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(
            &temp.path().join("alpha.md"),
            "\
- [ ] open task follow-up: https://github.com/o/r/issues/1
- [ ] closed task follow-up: https://github.com/o/r/issues/2
- [ ] merged task follow-up: https://github.com/o/r/pull/3
- [ ] unsupported task follow-up: #42
",
        );
        temp
    }

    fn install_forge(
        shell: &Entity<Shell>,
        cx: &mut TestAppContext,
        states: Vec<(&str, Result<FollowUpState, String>)>,
    ) {
        let states = states
            .into_iter()
            .map(|(url, state)| (url.to_owned(), state))
            .collect();
        cx.update_entity(shell, |shell, _| {
            shell.forge = Some(Arc::new(FakeForge { states }));
        });
    }

    #[gpui_kit::test]
    fn follow_up_refresh_completes_closed_and_merged_tasks(cx: &mut TestAppContext) {
        let temp = follow_up_fixture();
        let alpha = temp.path().join("alpha.md");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);
        install_forge(
            &shell,
            cx,
            vec![
                (
                    "https://github.com/o/r/issues/1",
                    Ok(follow_up_state("open", LinkState::Open)),
                ),
                (
                    "https://github.com/o/r/issues/2",
                    Ok(follow_up_state("closed", LinkState::Closed)),
                ),
                (
                    "https://github.com/o/r/pull/3",
                    Ok(follow_up_state("merged", LinkState::Merged)),
                ),
            ],
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-r", cx);
        })
        .expect("refresh follow-ups");
        cx.run_until_parked();

        let text = fs::read_to_string(&alpha).expect("alpha");
        assert_eq!(
            text,
            "\
- [ ] open task follow-up: https://github.com/o/r/issues/1
- [x] closed task follow-up: https://github.com/o/r/issues/2
- [x] merged task follow-up: https://github.com/o/r/pull/3
- [ ] unsupported task follow-up: #42
"
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let open = window.find("task-0");
            let open = open.label().expect("open task");
            assert!(open.starts_with("[ ] open task"), "{open:?}");
            assert!(open.contains("follow-up open"), "{open:?}");
            let closed = window.find("task-2");
            let closed = closed.label().expect("closed task");
            assert!(closed.starts_with("[x] closed task"), "{closed:?}");
            assert!(closed.contains("follow-up closed"), "{closed:?}");
            let merged = window.find("task-3");
            let merged = merged.label().expect("merged task");
            assert!(merged.contains("follow-up merged"), "{merged:?}");
            let message = window.find("follow-ups-message");
            let message = message.label().expect("follow-up message");
            assert!(message.contains("3 follow-ups resolved"), "{message:?}");
            assert!(message.contains("2 tasks completed"), "{message:?}");
            assert!(message.contains("1 link unsupported"), "{message:?}");
        })
        .expect("follow-up rows");
    }

    #[gpui_kit::test]
    fn follow_up_errors_leave_tasks_untouched(cx: &mut TestAppContext) {
        let temp = follow_up_fixture();
        let alpha = temp.path().join("alpha.md");
        let before = fs::read_to_string(&alpha).expect("alpha");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);
        install_forge(
            &shell,
            cx,
            vec![
                ("https://github.com/o/r/issues/1", Err("boom".to_owned())),
                ("https://github.com/o/r/issues/2", Err("boom".to_owned())),
                ("https://github.com/o/r/pull/3", Err("boom".to_owned())),
            ],
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-r", cx);
        })
        .expect("refresh follow-ups");
        cx.run_until_parked();

        assert_eq!(fs::read_to_string(&alpha).expect("alpha"), before);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window.find("follow-ups-message");
            let message = message.label().expect("follow-up message");
            assert!(message.contains("3 links failed"), "{message:?}");
            assert!(message.contains("GitHub request failed"), "{message:?}");
            let row = window.find("task-0");
            let row = row.label().expect("errored task");
            assert!(row.contains("follow-up error"), "{row:?}");
        })
        .expect("follow-up errors");
    }

    #[gpui_kit::test]
    fn follow_up_completion_refuses_a_dirty_note(cx: &mut TestAppContext) {
        let temp = follow_up_fixture();
        let alpha = temp.path().join("alpha.md");
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "dirty", cx);
        open_task_pane(handle, cx);
        install_forge(
            &shell,
            cx,
            vec![
                (
                    "https://github.com/o/r/issues/1",
                    Ok(follow_up_state("open", LinkState::Open)),
                ),
                (
                    "https://github.com/o/r/issues/2",
                    Ok(follow_up_state("closed", LinkState::Closed)),
                ),
                (
                    "https://github.com/o/r/pull/3",
                    Ok(follow_up_state("merged", LinkState::Merged)),
                ),
            ],
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-r", cx);
        })
        .expect("refresh follow-ups");
        cx.run_until_parked();

        let text = fs::read_to_string(&alpha).expect("alpha");
        assert!(text.contains("- [ ] closed task"), "{text:?}");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window.find("follow-ups-message");
            let message = message.label().expect("follow-up message");
            assert!(message.contains("unsaved changes"), "{message:?}");
        })
        .expect("dirty refusal");
    }

    #[test]
    fn completion_rewrites_only_checkbox_spaces() {
        let text = "- [ ] a\n- [x] b\n- [ ] c\n";
        assert_eq!(
            apply_task_completions(text, &[3, 19]).as_deref(),
            Some("- [x] a\n- [x] b\n- [x] c\n")
        );
        assert_eq!(apply_task_completions(text, &[3, 11]), None);
        assert_eq!(apply_task_completions(text, &[text.len()]), None);
        assert_eq!(apply_task_completions("é", &[1]), None);
    }

    #[gpui_kit::test]
    fn projects_pane_lists_projects_and_reports_bad_files(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_project_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("tab-projects").selected(), Some(true));
            assert_eq!(window.find("project-0").label(), Some("Sic · active"));
            assert_eq!(window.find("project-1").label(), Some("Old · done"));
            let error_row = window.find("project-error-0");
            let error = error_row.label().expect("project error label");
            assert!(error.contains("Projects/Broken.md"), "{error:?}");
            assert!(error.contains("milestone 1"), "{error:?}");
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("2 projects"), "status was {status:?}");

            window.press("down", cx);
            assert_eq!(window.find("project-1").selected(), Some(true));
            window.press("up", cx);
            assert_eq!(window.find("project-0").selected(), Some(true));
            window.press("enter", cx);
        })
        .expect("project dashboard");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert!(window.try_find("project-dashboard").is_some());
            assert_eq!(window.find("project-title").label(), Some("Sic"));
            assert_eq!(window.find("project-status").label(), Some("active"));
            assert_eq!(window.find("project-owners").label(), Some("alice, bob"));
            assert_eq!(
                window.find("project-milestone-0").label(),
                Some("[ ] Model · due 2026-12-01")
            );
            assert_eq!(
                window.find("project-milestone-1").label(),
                Some("[x] Ship · due 2027-01-15")
            );
            assert_eq!(
                window.find("project-milestone-2").label(),
                Some("[ ] Later")
            );
            assert_eq!(window.find("project-repo-0").label(), Some("repo"));
            let repo_status = window.find("project-repo-0-status");
            let repo_status = repo_status.label().expect("repo status");
            assert!(repo_status.starts_with("main · clean"), "{repo_status:?}");
            let commit = window.find("project-repo-0-commit-0");
            let commit = commit.label().expect("commit");
            assert!(commit.contains("initial"), "{commit:?}");
            assert_eq!(window.find("project-repo-1").label(), Some("missing"));
            let missing = window.find("project-repo-1-status");
            let missing = missing.label().expect("missing repo status");
            assert!(
                missing.contains("cannot open a git repository"),
                "{missing:?}"
            );
            assert!(missing.contains("missing"), "{missing:?}");
            assert_eq!(
                window.find("task-0").label(),
                Some("[ ] model task · due 2026-12-01 · project Sic")
            );
            assert!(
                window.try_find("task-1").is_none(),
                "another project's task is hidden"
            );
            assert_eq!(
                window.find("task-2").label(),
                Some("[x] old task · project Sic")
            );
            assert_eq!(window.find("task-0").selected(), Some(true));

            window.press("down", cx);
            assert_eq!(window.find("task-2").selected(), Some(true));
            window.press("enter", cx);
        })
        .expect("project task");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert_eq!(window.find("tab-notes").selected(), Some(true));
        })
        .expect("opened task note");
    }

    #[gpui_kit::test]
    fn project_repo_refresh_reads_changes(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_project_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("open dashboard");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let status = window.find("project-repo-0-status");
            assert_eq!(status.label(), Some("main · clean"));
        })
        .expect("clean repo");

        fs::write(temp.path().join("repo/README.md"), "# Changed\n").expect("modify repo");
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("r", cx);
        })
        .expect("refresh repos");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let status = window.find("project-repo-0-status");
            let status = status.label().expect("repo status");
            assert!(status.contains("main"), "{status:?}");
            assert!(status.contains("1 unstaged"), "{status:?}");
        })
        .expect("refreshed repo");
    }

    #[gpui_kit::test]
    fn project_board_and_timeline_views(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_project_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("open dashboard");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("v", cx);

            assert_eq!(
                window.find("project-board-todo").label(),
                Some("Todo · 1 task")
            );
            assert_eq!(
                window.find("project-board-done").label(),
                Some("Done · 1 task")
            );
            assert_eq!(
                window.find("project-board-cancelled").label(),
                Some("Cancelled · 0 tasks")
            );
            assert!(window.try_find("project-card-0").is_some());
            assert!(
                window.try_find("project-card-1").is_none(),
                "another project's task is not on the board"
            );
            assert!(window.try_find("project-card-2").is_some());
            assert_eq!(window.find("project-card-0").selected(), Some(true));
            assert_eq!(window.find("project-view-board").selected(), Some(true));

            window.press("v", cx);
        })
        .expect("board view");

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(
                window.find("timeline-month-2026-12").label(),
                Some("Dec 2026")
            );
            assert_eq!(
                window.find("timeline-month-2027-01").label(),
                Some("Jan 2027")
            );
            assert_eq!(
                window.find("timeline-milestone-0").label(),
                Some("[ ] Model · due 2026-12-01")
            );
            assert_eq!(
                window.find("timeline-milestone-1").label(),
                Some("[x] Ship · due 2027-01-15")
            );
            assert_eq!(window.find("timeline-undated-2").label(), Some("[ ] Later"));
            assert_eq!(window.find("timeline-milestone-0").selected(), Some(true));
            assert_eq!(window.find("project-view-timeline").selected(), Some(true));

            window.press("down", cx);
            assert_eq!(window.find("timeline-milestone-1").selected(), Some(true));
            assert_eq!(window.find("timeline-milestone-0").selected(), Some(false));

            window.press("right", cx);
            assert!(window.try_find("timeline-month-2026-12").is_none());
            assert_eq!(
                window.find("timeline-month-2027-03").label(),
                Some("Mar 2027")
            );
            window.press("left", cx);
            assert_eq!(
                window.find("timeline-month-2026-12").label(),
                Some("Dec 2026")
            );

            window.press("v", cx);
            assert_eq!(window.find("project-view-list").selected(), Some(true));
            assert_eq!(window.find("task-0").selected(), Some(true));
        })
        .expect("timeline view");
    }

    #[gpui_kit::test]
    fn project_board_enter_opens_the_selected_task(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_project_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            window.press("v", cx);
            assert_eq!(window.find("project-card-0").selected(), Some(true));
            window.press("enter", cx);
        })
        .expect("board enter");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert_eq!(window.find("tab-notes").selected(), Some(true));
        })
        .expect("task note");
    }

    #[gpui_kit::test]
    fn empty_project_board_and_timeline_are_explained(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_project_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .expect("open old project");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("project-title").label(), Some("Old"));
            window.press("v", cx);
            assert_eq!(
                window.find("project-board-empty").label(),
                Some("No tasks for this project")
            );
            window.press("v", cx);
            assert_eq!(window.find("timeline-empty").label(), Some("No milestones"));
        })
        .expect("empty views");
    }

    #[test]
    fn timeline_months_cross_the_year_and_milestones_sort_by_due() {
        let months = timeline_months(jiff::civil::Date::constant(2026, 12, 15));
        assert_eq!(
            months,
            [
                jiff::civil::Date::constant(2026, 12, 1),
                jiff::civil::Date::constant(2027, 1, 1),
                jiff::civil::Date::constant(2027, 2, 1),
            ]
        );

        let project = Project {
            title: "P".to_owned(),
            status: "active".to_owned(),
            owners: Vec::new(),
            repos: Vec::new(),
            milestones: vec![
                app_projects::Milestone {
                    name: "none".to_owned(),
                    due: None,
                    done: false,
                },
                app_projects::Milestone {
                    name: "later".to_owned(),
                    due: Some(jiff::civil::Date::constant(2027, 2, 1)),
                    done: false,
                },
                app_projects::Milestone {
                    name: "earlier".to_owned(),
                    due: Some(jiff::civil::Date::constant(2026, 12, 1)),
                    done: false,
                },
            ],
        };
        assert_eq!(dated_milestone_indices(&project), [2, 1]);
        assert_eq!(
            milestone_anchor(&project),
            jiff::civil::Date::constant(2026, 12, 1)
        );
    }

    #[gpui_kit::test]
    fn project_dashboard_opens_the_note_and_escape_returns(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_project_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            assert!(window.try_find("project-dashboard").is_some());
            window.press("e", cx);
        })
        .expect("open project note");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("Projects/Sic.md"));
            assert_eq!(window.find("tab-notes").selected(), Some(true));
        })
        .expect("project note open");

        open_project_pane(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(window.find("tab-projects").selected(), Some(true));
            assert!(window.try_find("project-list").is_some());
            window.press("enter", cx);
            assert!(window.try_find("project-dashboard").is_some());
            window.press("escape", cx);
        })
        .expect("escape dashboard");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("project-dashboard").is_none());
            assert_eq!(window.find("note-path").label(), Some("Projects/Sic.md"));
            assert_eq!(window.find("tab-notes").selected(), Some(true));
        })
        .expect("returned to note");
    }

    #[gpui_kit::test]
    fn project_actions_refuse_a_dirty_buffer(cx: &mut TestAppContext) {
        let temp = project_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, "dirty", cx);
        open_project_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            window.press("enter", cx);
        })
        .expect("dirty task open");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("replace-prompt").is_some());
        })
        .expect("task prompt");

        open_project_pane(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            window.press("e", cx);
        })
        .expect("dirty note open");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("replace-prompt").is_some());
        })
        .expect("note prompt");
    }

    #[gpui_kit::test]
    fn task_index_error_is_shown_and_notes_stay_usable(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("alpha.md"), "plain\n");
        fs::write(temp.path().join("bad.md"), [0xff, 0xfe]).expect("invalid note");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_task_pane(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let error = window.find("task-error");
            let error = error.label().expect("task error");
            assert!(error.contains("UTF-8"), "error was {error:?}");
        })
        .expect("task error");

        open_agenda_pane(handle, cx);
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let error = window.find("agenda-error");
            let error = error.label().expect("agenda error");
            assert!(error.contains("UTF-8"), "error was {error:?}");

            window.press("ctrl-g", cx);
            window.render_frame(cx);
            assert_eq!(window.find("note-path").label(), Some("alpha.md"));
            assert!(window.try_find("note-editor").is_some());
        })
        .expect("agenda error");
    }

    #[gpui_kit::test]
    fn quitting_refuses_an_unsaved_buffer(cx: &mut TestAppContext) {
        let temp = note_fixture();
        let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        append_to_editor(handle, " quit", cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-q", cx);
        })
        .expect("refused quit");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window
                .find("note-message")
                .label()
                .expect("quit message")
                .to_owned();
            assert!(message.contains("save before quitting"), "{message:?}");
        })
        .expect("quit refusal shown");
        assert_eq!(
            fs::read_to_string(temp.path().join("alpha.md")).expect("disk note"),
            "# Alpha\n\n- one\n- two"
        );
    }

    #[gpui_kit::test]
    fn deleting_a_multi_event_resource_is_refused(cx: &mut TestAppContext) {
        let (temp, _, _) = calendar_fixture();
        let (handle, _shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            window.click("calendar-editor-delete", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            let message = window
                .find("calendar-editor-message")
                .label()
                .expect("delete refusal")
                .to_owned();
            assert!(message.contains("several events"), "{message:?}");
        })
        .expect("refused delete");
        cx.run_until_parked();

        let text = fs::read_to_string(temp.path().join("calendar/one.ics")).expect("resource");
        for summary in ["Release day", "Standup", "Hidden", "Weekly"] {
            assert!(text.contains(summary), "{summary:?} missing from {text}");
        }
    }

    #[gpui_kit::test]
    fn editing_a_recurrence_exception_is_refused(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("note.md"), "# Note\n");
        write(
            &temp.path().join("calendar/recurring.ics"),
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:series\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:20261125T100000\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Series\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:series\r\nRECURRENCE-ID:20261202T100000\r\n\
             DTSTAMP:20260101T000000Z\r\nDTSTART:20261202T120000\r\n\
             SUMMARY:Moved\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        );
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            shell.update(cx, |shell, cx| {
                shell.edit_calendar_event(
                    "recurring.ics".to_owned(),
                    "series".to_owned(),
                    window,
                    cx,
                );
            });
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_none());
        })
        .expect("refused edit");
        let message = cx.update(|cx| {
            shell
                .read(cx)
                .calendar
                .as_ref()
                .and_then(|view| view.message.clone())
                .expect("edit refusal")
        });
        assert!(message.contains("recurrence exceptions"), "{message:?}");
    }

    #[gpui_kit::test]
    fn switching_panes_does_not_discard_an_event_draft(cx: &mut TestAppContext) {
        let (temp, _, _) = calendar_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
        cx.run_until_parked();
        open_calendar(handle, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("n", cx);
            window.input("Draft", cx);
            window.press("ctrl-shift-b", cx);
            window.render_frame(cx);
            assert!(window.try_find("calendar-editor").is_some());
            assert!(shell.read(cx).calendar_editor.is_some());
            assert_eq!(shell.read(cx).pane, SidebarPane::Notes);
        })
        .expect("draft kept");
    }
}
