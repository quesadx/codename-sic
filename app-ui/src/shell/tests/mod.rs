use super::*;
use app_core::fs;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::test::{ClickOptions, TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, Entity, Modifiers, Point, TestAppContext, size};
use tempfile::TempDir;

/// How the tests read the shell's tabs. The tab model lives behind these, so
/// swapping it never touches an assertion.
impl Shell {
    /// Open note tabs.
    fn note_count(&self) -> usize {
        self.notes().count()
    }

    fn note_at(&self, index: usize) -> &NoteView {
        self.notes()
            .nth(index)
            .expect("a note tab at that position")
    }

    fn note_at_mut(&mut self, index: usize) -> &mut NoteView {
        self.notes_mut()
            .nth(index)
            .expect("a note tab at that position")
    }

    fn note_at_mut_opt(&mut self, index: usize) -> Option<&mut NoteView> {
        self.notes_mut().nth(index)
    }

    /// Path of the note you are in, selected or kept behind a view.
    fn active_note_path(&self) -> Option<String> {
        self.active_tab().map(|tab| tab.path.clone())
    }

    /// A view (calendar, project page or garden) is the selected tab.
    fn view_active(&self) -> bool {
        self.view_selected()
    }

    fn calendar_tab(&self) -> Option<&CalendarView> {
        self.calendar_view()
    }

    /// Strip index of the first view tab.
    fn view_tab_index(&self) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.as_note().is_none())
    }
    /// Strip index of a file tab by path.
    fn tab_index_file(&self, path: &str) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| matches!(tab, Tab::File(open) if open == path))
    }
}

fn open_shell(vault: Option<PathBuf>, cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>) {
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
    open_shell_with_paths_keymap(
        vault,
        keymap,
        ShellPaths {
            index,
            ..Default::default()
        },
        cx,
    )
}

fn open_shell_with_paths(
    vault: Option<PathBuf>,
    paths: ShellPaths,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_with_paths_keymap(vault, &Keymap::default(), paths, cx)
}

fn open_shell_with_paths_keymap(
    vault: Option<PathBuf>,
    keymap: &Keymap,
    paths: ShellPaths,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    // Most tests predate Home and start on the first note; `open_home_shell` opts out.
    open_shell_start(vault, keymap, paths, true, cx)
}

fn open_shell_start(
    vault: Option<PathBuf>,
    keymap: &Keymap,
    paths: ShellPaths,
    first_note: bool,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    cx.update(gpui_kit::init);
    cx.update(|cx| crate::shell::init(cx, keymap));
    START_ON_FIRST_NOTE.with(|flag| flag.set(first_note));
    let mut shell = None;
    let window = cx.open_window(size(px(800.), px(600.)), |window, cx| {
        let view = cx.new(|cx| Shell::new(vault, paths, window, cx));
        shell = Some(view.clone());
        gpui_kit::base::Root::new(view, window, cx)
    });
    (window.into(), shell.expect("the window ran its builder"))
}

/// A shell that starts as the app does: on Home when nothing restores.
fn open_home_shell(
    vault: &Path,
    paths: ShellPaths,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    open_shell_start(
        Some(vault.to_path_buf()),
        &Keymap::default(),
        paths,
        false,
        cx,
    )
}

/// Open the right panel, as the View menu does.
fn open_right_panel(handle: AnyWindowHandle, shell: &Entity<Shell>, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.toggle_right_panel(window, cx));
    })
    .expect("open the right panel");
    cx.executor().advance_clock(motion::ENTER);
    cx.run_until_parked();
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture dir");
    fs::write(path, contents).expect("fixture file");
}

/// Reveal the top-bar menu strip and let its entrance settle, so its menu
/// cells can be clicked by pointer in tests.
fn reveal_menu_bar(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        if window.try_find("menu-file").is_none() {
            window.click("menu-bar-toggle", cx);
        }
    })
    .expect("reveal the menu bar");
    cx.executor().advance_clock(motion::ENTER * 4);
    cx.run_until_parked();
}

fn fixture_vault() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("zeta.md"), "zeta");
    write(&temp.path().join("alpha.md"), "alpha");
    write(&temp.path().join("folder/beta.md"), "beta");
    temp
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

fn active_editor(shell: &Shell) -> Entity<EditorState> {
    match &active_note(shell).body {
        NoteBody::Loaded { editor, .. } => editor.clone(),
        other => panic!("note is not loaded: {other:?}"),
    }
}

fn tab_paths(shell: &Shell) -> Vec<String> {
    shell.notes().map(|tab| tab.path.clone()).collect()
}

fn active_path(shell: &Shell) -> Option<String> {
    shell.active_tab().map(|tab| tab.path.clone())
}

fn tab_dirty(window: &Window, shell: &Shell, _cx: &App) -> bool {
    active_path(shell).is_some_and(|path| window.try_find(format!("tab-dirty:{path}")).is_some())
}

fn loaded_note(shell: &Shell, cx: &App) -> (String, NoteContent) {
    let note = active_note(shell);
    match &note.body {
        // The tab keeps no second copy of the text; a clean tab's editor holds it.
        NoteBody::Loaded { editor, hash, .. } => (
            note.path.clone(),
            NoteContent {
                text: editor.read(cx).text().to_string(),
                hash: *hash,
            },
        ),
        other => panic!("note is not loaded: {other:?}"),
    }
}

fn editor_value(shell: &Shell, cx: &App) -> String {
    active_editor(shell).read(cx).value().to_string()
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
        editor.update(cx, |state, cx| state.set_cursor(offset, cx));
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

/// Emit an editor event as zorite does for a link click, without hit-testing text.
fn emit_editor_event(shell: &Entity<Shell>, event: EditorEvent, cx: &mut TestAppContext) {
    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    cx.update(|cx| editor.update(cx, |_, cx| cx.emit(event)));
    cx.run_until_parked();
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
    // The new tab fades in on the strip's figure; let it land before tests click it.
    cx.executor().advance_clock(motion::ENTER);
}

/// Two open tasks and one done task due today, one open tomorrow, plus two
/// events today.
fn calendar_day_fixture() -> (TempDir, jiff::civil::Date) {
    let today = jiff::ZonedDateTime::now().date();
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
             END:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
        ),
    );
    (temp, today)
}

/// `alpha.md` opens first; one event today links to `target.md`.
fn event_link_fixture() -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    write(&temp.path().join("target.md"), "# Target\n");
    let today = jiff::ZonedDateTime::now().date();
    write(
        &temp.path().join("calendar/one.ics"),
        &format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:link\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:{today}\r\nSUMMARY:Linked\r\n\
             X-SIC-LINK:target.md\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n",
            today = today.strftime("%Y%m%d"),
        ),
    );
    temp
}

// --- editor hardening (M8-016) ---

// --- calendar hardening (M8-016) ---

// --- palette and content hardening (M8-016) ---

// --- chrome hardening (M8-016) ---

// --- nav hardening (M8-016) ---

// --- editor focus hardening follow-up (M8-016) ---

// --- shell hardening (M8-016) ---

/// A vault with three notes plus the plumbing ksic keeps in it: the event store and
/// its own state folder, both holding a Markdown file that must never surface.
fn plumbing_fixture() -> TempDir {
    let temp = fixture_vault();
    write(
        &temp.path().join("calendar/event.ics"),
        "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n",
    );
    write(
        &temp.path().join("calendar/stray.md"),
        "# Stray\n\nplumbingneedle\n",
    );
    write(&temp.path().join(".ksic/state.md"), "plumbingneedle\n");
    write(&temp.path().join(".ksic/workspace.json"), "{}");
    temp
}

/// A shell over `vault` with throwaway app directories, so its `.ksic/` files load.
fn open_shell_with_app_paths(
    vault: &Path,
    config: &Path,
    cx: &mut TestAppContext,
) -> (AnyWindowHandle, Entity<Shell>) {
    let app = AppPaths::from_dirs(
        config.to_path_buf(),
        config.join("data"),
        config.join("state"),
    );
    open_shell_with_paths(
        Some(vault.to_path_buf()),
        ShellPaths {
            app: Some(app),
            ..Default::default()
        },
        cx,
    )
}

mod calendar_tab;
mod chrome;
mod drawing_tab;
mod garden_perf;
mod garden_tab;
mod home;
mod links;
mod math;
mod note_tabs;
mod notes;
mod open_perf;
mod palette_search;
mod pdf;
mod perf_m49;
mod shape_reuse;
mod split_windows;
mod tab_model;
mod tab_motion;
mod themes;
mod vault_tree;
mod welcome;
