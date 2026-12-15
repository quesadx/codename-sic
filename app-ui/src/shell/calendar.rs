//! Calendar views, event editor and ICS import/export.

use super::dialogs::dialog_footer;
use super::motion::{SETTLE_REMS, overlay_enter};
use super::*;

use std::path::{Component, Path};
use std::time::Duration;

use app_core::capture::parse_clock;

use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::component::menu::DropdownMenu;

/// Whether a stored link is a vault-relative path with no traversal.
fn is_vault_relative(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && !path.chars().any(char::is_control)
        && !path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        && Path::new(path)
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

impl Shell {
    pub(super) fn toggle_calendar(
        &mut self,
        _: &ToggleCalendar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            return;
        }
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.calendar_selected() {
            self.close_calendar(window, cx);
            return;
        }
        self.show_calendar(window, cx);
    }

    pub(super) fn close_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.calendar_index() else {
            return;
        };
        self.close_view_tab(index, window, cx);
    }

    /// Read every visible `.ics` resource off the UI thread.
    pub(super) fn load_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
        else {
            return;
        };
        self.calendar_data = CalendarLoad::Loading;
        self.calendar_load_id = self.calendar_load_id.wrapping_add(1);
        let load_id = self.calendar_load_id;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move { calendar_view::load(&root) })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.calendar_load_id != load_id {
                    return;
                }
                shell.calendar_data = match result {
                    Ok(data) => {
                        if let Some(view) = shell.calendar_view_mut() {
                            view.message = None;
                            if view.category.as_ref().is_some_and(|category| {
                                !data
                                    .categories()
                                    .iter()
                                    .any(|available| available.eq_ignore_ascii_case(category))
                            }) {
                                view.category = None;
                            }
                        }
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

    pub(super) fn select_calendar_day(&mut self, date: jiff::civil::Date, cx: &mut Context<Self>) {
        if let Some(view) = self.calendar_view_mut() {
            view.anchor = date;
            cx.notify();
        }
    }

    pub(super) fn move_calendar_day(&mut self, days: i64, cx: &mut Context<Self>) {
        if let Some(view) = self.calendar_view_mut() {
            view.anchor = view
                .anchor
                .checked_add(jiff::Span::new().days(days))
                .unwrap_or(view.anchor);
            cx.notify();
        }
    }

    pub(super) fn step_calendar(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some(view) = self.calendar_view_mut() {
            let amount = if forward { 1 } else { -1 };
            let span = match view.span {
                CalendarSpan::Month => jiff::Span::new().months(amount),
                CalendarSpan::Week => jiff::Span::new().weeks(amount),
            };
            view.anchor = view.anchor.checked_add(span).unwrap_or(view.anchor);
            cx.notify();
        }
    }

    pub(super) fn calendar_today(&mut self, cx: &mut Context<Self>) {
        self.select_calendar_day(jiff::ZonedDateTime::now().date(), cx);
    }

    pub(super) fn set_calendar_span(&mut self, span: CalendarSpan, cx: &mut Context<Self>) {
        if let Some(view) = self.calendar_view_mut() {
            view.span = span;
            cx.notify();
        }
    }

    pub(super) fn set_calendar_category(
        &mut self,
        category: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = self.calendar_view_mut() {
            view.category = category;
            cx.notify();
        }
    }

    pub(super) fn calendar_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.day_cursor().is_some() || key == "l" {
            self.day_list_key(key, window, cx);
            return;
        }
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

    /// The Day panel's keyboard row, if it is on the selected day and still exists.
    pub(super) fn day_cursor(&self) -> Option<usize> {
        let view = self.calendar_view()?;
        let (day, row) = view.day_row?;
        (day == view.anchor && row < self.day_targets().len()).then_some(row)
    }

    /// Open tasks due the selected day, in vault-index order.
    fn due_task_indices(&self, day: jiff::civil::Date) -> Vec<usize> {
        let day_text = day.to_string();
        match &self.tasks {
            TaskList::Loaded(tasks) => tasks
                .iter()
                .enumerate()
                .filter(|(_, task)| {
                    task.status == TaskStatus::Todo.as_str()
                        && task_day(task) == Some(day_text.as_str())
                })
                .map(|(index, _)| index)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The Day panel's rows in paint order: due tasks, then all-day, then timed events.
    fn day_targets(&self) -> Vec<DayTarget> {
        let Some(view) = self.calendar_view() else {
            return Vec::new();
        };
        let mut targets: Vec<DayTarget> = self
            .due_task_indices(view.anchor)
            .into_iter()
            .map(DayTarget::Task)
            .collect();
        if let CalendarLoad::Loaded(data) = &self.calendar_data {
            targets.extend(
                day_events(data, view.anchor, view.category.as_deref())
                    .into_iter()
                    .map(|item| DayTarget::Event(item.name.clone(), item.uid.clone())),
            );
        }
        targets
    }

    /// Keys while the Day panel owns the keyboard. L moves in from the grid and back;
    /// Up and Down walk the rows, Enter opens one, Space toggles a task.
    fn day_list_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let targets = self.day_targets();
        let cursor = self.day_cursor();
        let next = match key {
            "l" | "escape" if cursor.is_some() => None,
            "l" if !targets.is_empty() => Some(0),
            "down" => cursor.map(|row| (row + 1).min(targets.len() - 1)),
            "up" => cursor.map(|row| row.saturating_sub(1)),
            "enter" | "space" => {
                match (cursor.and_then(|row| targets.get(row)), key) {
                    (Some(DayTarget::Task(index)), "enter") => self.open_task(*index, window, cx),
                    (Some(DayTarget::Task(index)), _) => self.toggle_task(*index, window, cx),
                    (Some(DayTarget::Event(name, uid)), "enter") => {
                        self.edit_calendar_event(name, uid.clone(), window, cx);
                    }
                    _ => {}
                }
                cursor
            }
            _ => cursor,
        };
        if let Some(view) = self.calendar_view_mut() {
            view.day_row = next.map(|row| (view.anchor, row));
        }
        cx.notify();
    }

    pub(super) fn set_calendar_message(&mut self, message: String, cx: &mut Context<Self>) {
        if let Some(view) = self.calendar_view_mut() {
            view.message = Some(message);
            cx.notify();
        }
    }

    pub(super) fn set_calendar_notice(&mut self, notice: String, cx: &mut Context<Self>) {
        if let Some(view) = self.calendar_view_mut() {
            view.notice = Some(notice);
            cx.notify();
        }
    }

    /// Open an event's linked note, project or folder without opening the event.
    pub(super) fn open_event_link(
        &mut self,
        link: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            return;
        };
        if is_vault_relative(link) {
            let target = root.join(link);
            if app_core::fs::is_dir(&target) {
                if let Some(folder) = self.nearest_project_folder(link) {
                    self.open_project_folder(&folder, window, cx);
                } else {
                    self.reveal_entry(link, cx);
                }
                return;
            }
            if app_core::fs::is_file(&target) && link.ends_with(".md") {
                let known = self.vault.as_ref().is_some_and(|view| {
                    view.notes
                        .binary_search_by(|note| note.as_str().cmp(link))
                        .is_ok()
                });
                if known {
                    // A dirty tab may open its replace prompt; that is not a missing target.
                    self.open_vault_note(link, window, cx);
                    return;
                }
            }
        }
        self.set_calendar_notice(format!("Link target not found: {link}"), cx);
    }

    /// `i`/`e` and the palette commands: type a path in the one-line prompt.
    pub(super) fn open_ics_prompt(
        &mut self,
        mode: PaletteMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vault.is_none() || self.calendar_editor.is_some() {
            return;
        }
        self.show_calendar(window, cx);
        if let Some(view) = self.calendar_view_mut() {
            view.notice = None;
        }
        self.open_palette(mode, window, cx);
    }

    pub(super) fn import_ics(&mut self, input: &str, window: &mut Window, cx: &mut Context<Self>) {
        let input = input.trim();
        if input.is_empty() {
            self.ics_message = Some("Enter a path to an .ics file.".to_owned());
            cx.notify();
            return;
        }
        // Reading happens before any store write; check first so a typo cannot
        // create the empty `calendar/` folder as a side effect.
        let path = PathBuf::from(input);
        if !app_core::fs::is_file(&path) {
            self.ics_message = Some(format!("No .ics file at {input}."));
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
                    count_label(report.components - report.todos, "event")
                );
                // shortcut: imported VTODOs are kept in the calendar folder but no view
                // shows them; show them when calendar tasks get a surface.
                if report.todos > 0 {
                    notice.push_str(&format!(
                        " - {} kept in the calendar folder, not shown yet",
                        count_label(report.todos, "task")
                    ));
                }
                if !report.skipped.is_empty() {
                    notice.push_str(&format!(" - {} skipped", report.skipped.len()));
                }
                if !report.warnings.is_empty() {
                    notice.push_str(&format!(" - {} warnings", report.warnings.len()));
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

    pub(super) fn export_ics(&mut self, input: &str, window: &mut Window, cx: &mut Context<Self>) {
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
                    notice.push_str(&format!(" - {} warnings", report.warnings.len()));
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
    pub(super) fn new_calendar_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_calendar_event_with_link(None, window, cx);
    }

    /// Start a new event with the link field already set, such as from a project page.
    pub(super) fn new_calendar_event_with_link(
        &mut self,
        link: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The form is an overlay over the calendar, not the sidebar; a second
        // click must not silently replace the draft.
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        let Some(anchor) = self.calendar_view().map(|view| view.anchor) else {
            return;
        };
        let uid = new_event_uid();
        let link_select = self.link_select(link.as_deref(), window, cx);
        let fields = EventFields {
            summary: String::new(),
            date: anchor,
            time: None,
            end: None,
            link,
            categories: Vec::new(),
            location: None,
            description: None,
        };
        self.calendar_editor = Some(new_calendar_editor(
            window,
            cx,
            None,
            uid,
            fields,
            false,
            link_select,
        ));
        cx.notify();
    }

    /// `enter`: edit the first event on the selected day.
    pub(super) fn edit_selected_calendar_event(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = match (self.calendar_view(), &self.calendar_data) {
            (Some(view), CalendarLoad::Loaded(data)) => data
                .events_on(view.anchor)
                .find(|item| item.has_category(view.category.as_deref()))
                .map(|item| (item.name.clone(), item.uid.clone())),
            _ => None,
        };
        if let Some((name, uid)) = target {
            self.edit_calendar_event(&name, uid, window, cx);
        }
    }

    /// Re-read the resource and edit one VEVENT in place, keeping its other properties.
    pub(super) fn edit_calendar_event(
        &mut self,
        name: &str,
        uid: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A second event row, such as one in the sidebar, must not replace the draft.
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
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
        let source = match store.read_calendar(name) {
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
                self.set_calendar_message(
                    "This event is no longer in the calendar file.".to_owned(),
                    cx,
                );
                return;
            };
            if matching.next().is_some() {
                self.set_calendar_message(
                    "This event has moved occurrences, which cannot be edited here yet.".to_owned(),
                    cx,
                );
                return;
            }
            event
        };
        // The form edits on the viewer's clock, like the grid shows (D-0055).
        let viewer = jiff::tz::TimeZone::system();
        let (date, time) = match event.start.to_viewer(&viewer) {
            EventTime::Date(date) => (date, None),
            EventTime::DateTime { local, .. } => (local.date(), Some(local.time())),
        };
        let link_select = self.link_select(event.link.as_deref(), window, cx);
        let fields = EventFields {
            summary: event.summary.clone(),
            date,
            time,
            // Only a same-day or overnight timed end fits the form's one End field.
            end: match (event.end.as_ref().map(|end| end.to_viewer(&viewer)), time) {
                (Some(EventEnd::DateTime { local, .. }), Some(start))
                    if local.date() == date
                        || (date.tomorrow().ok() == Some(local.date())
                            && local.time() <= start) =>
                {
                    Some(local.time())
                }
                _ => None,
            },
            link: event.link.clone(),
            categories: event.categories.clone(),
            location: event.location.clone(),
            description: event.description.clone(),
        };
        let mut editor = new_calendar_editor(
            window,
            cx,
            Some(source),
            uid,
            fields,
            event.recurring,
            link_select,
        );
        // A rule finer than the menu (hourly, RDATE only) shows as Custom.
        editor.repeat.label = match event.repeat {
            None if event.recurring => "Custom".to_owned(),
            repeat => repeat_label(repeat),
        };
        editor.reminder.label = loaded_reminder(&event.alarms);
        editor.timed_reminder = time.is_some() && !event.alarms.is_empty();
        self.calendar_editor = Some(editor);
        cx.notify();
    }

    /// Enter or Save: write the form, or keep it open with the error.
    pub(super) fn save_calendar_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    /// Grouped Link targets: projects, open tabs, every note, then plain folders.
    /// A stored link the vault no longer has stays selectable so it is not lost.
    pub(super) fn link_choices(&self, current: Option<&str>) -> Vec<SearchableGroup<String>> {
        // The registry and the repositories, the same set the project lookup reads.
        let mut projects = self.project_folders();
        projects.sort();
        projects.dedup();

        let mut open = Vec::new();
        if let Some(tab) = self.active_tab() {
            open.push(tab.path.clone());
        }
        for (index, tab) in self.note_entries() {
            if Some(index) != self.active && !open.contains(&tab.path) {
                open.push(tab.path.clone());
            }
        }

        let mut notes = self
            .vault
            .as_ref()
            .map(|view| view.notes.clone())
            .unwrap_or_default();
        notes.retain(|note| !open.contains(note));
        let mut folders = self
            .vault
            .as_ref()
            .map(|view| view.folders.clone())
            .unwrap_or_default();
        folders.retain(|folder| !folder.is_empty() && !projects.contains(folder));

        let known = |path: &str| {
            projects
                .iter()
                .chain(&open)
                .chain(&notes)
                .chain(&folders)
                .any(|known| known == path)
        };
        let mut groups = Vec::new();
        if let Some(current) = current.filter(|current| !known(current)) {
            groups.push(SearchableGroup::new("Current link").items(vec![current.to_owned()]));
        }
        if !projects.is_empty() {
            groups.push(SearchableGroup::new("Projects").items(projects));
        }
        if !open.is_empty() {
            groups.push(SearchableGroup::new("Open notes").items(open));
        }
        if !notes.is_empty() {
            groups.push(SearchableGroup::new("All notes").items(notes));
        }
        if !folders.is_empty() {
            groups.push(SearchableGroup::new("Folders").items(folders));
        }
        groups
    }

    fn link_select(
        &self,
        current: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<LinkSelect> {
        let choices = self.link_choices(current);
        let state = cx.new(|cx| {
            LinkSelect::new(SearchableVec::new(choices), None, window, cx).searchable(true)
        });
        if let Some(current) = current {
            let value = current.to_owned();
            state.update(cx, |state, cx| state.set_selected_value(&value, window, cx));
        }
        state
    }

    /// Validate the editor's link against the vault; empty means no link.
    pub(super) fn event_link(&self, raw: &str) -> Result<Option<String>, String> {
        let raw = raw.trim().trim_end_matches('/');
        if raw.is_empty() {
            return Ok(None);
        }
        if !is_vault_relative(raw) {
            return Err("Use a vault-relative path without . or .. segments.".to_owned());
        }
        let Some(view) = &self.vault else {
            return Err("No vault is open.".to_owned());
        };
        if app_core::fs::is_dir(view.vault.root().join(raw)) {
            return Ok(Some(raw.to_owned()));
        }
        let note = if raw.ends_with(".md") {
            raw.to_owned()
        } else {
            format!("{raw}.md")
        };
        // Notes are opened from the vault list, so a disk-only note is not a target.
        if view
            .notes
            .binary_search_by(|path| path.as_str().cmp(&note))
            .is_ok()
        {
            return Ok(Some(note));
        }
        Err(format!("No note or folder at {raw}."))
    }

    pub(super) fn write_calendar_event(
        &self,
        editor: &mut CalendarEditor,
        cx: &App,
    ) -> Result<(), String> {
        let summary = editor.title.read(cx).value().trim().to_string();
        if summary.is_empty() {
            return Err("An event needs a title.".to_string());
        }
        let date = editor.date;
        let time_text = editor.time.read(cx).value().trim().to_string();
        let time = if time_text.is_empty() {
            None
        } else {
            Some(parse_clock(&time_text).ok_or_else(|| {
                "Use a time like 14:00 or 2pm, or leave Time empty for all day.".to_string()
            })?)
        };
        let end_text = editor.end.read(cx).value().trim().to_string();
        let typed_end = if end_text.is_empty() {
            None
        } else {
            Some(
                parse_clock(&end_text)
                    .ok_or("Use a time like 15:00 or 3pm for End, or leave it empty.")?,
            )
        };
        // An untouched end is left to the store, which keeps the event's length: a
        // zero-length or 24-hour event saves, and a start moved past it keeps its hour.
        let untouched = time.is_some() && typed_end.is_some() && typed_end == editor.loaded_end;
        let end = match typed_end.filter(|_| !untouched) {
            None => None,
            Some(end) => {
                // An end before the start is the next day's (overnight), so only an equal
                // one is a mistake.
                match time {
                    None => return Err("An end needs a start time.".to_string()),
                    Some(start) if end == start => {
                        return Err("The end must differ from the start.".to_string());
                    }
                    Some(_) => Some(end),
                }
            }
        };
        // All-day alarms do not fire yet (D-0023), so a reminder would never ring,
        // whether it is picked now or kept from a timed event whose Time was cleared.
        let reminder_kept = editor.reminder.picked.is_none() && editor.timed_reminder;
        if time.is_none() && (matches!(editor.reminder.picked, Some(Some(_))) || reminder_kept) {
            return Err("A reminder needs a start time.".to_string());
        }
        let link_text = editor.link.read(cx).selected_value().cloned();
        let link = self.event_link(link_text.as_deref().unwrap_or(""))?;
        let categories = parse_categories(&editor.categories.read(cx).value());
        let clear_end = editor.loaded_end.is_some() && typed_end.is_none();
        // Untrimmed, so an untouched value compares equal and is not rewritten.
        let text = |value: &str| Some(value.to_owned()).filter(|text| !text.trim().is_empty());
        let fields = EventFields {
            summary,
            date,
            time,
            end,
            link,
            categories,
            location: text(&editor.location.read(cx).value()),
            description: text(&editor.notes.read(cx).value()),
        };
        let (repeat, reminder) = (editor.repeat.picked, editor.reminder.picked);
        let uid = editor.uid.clone();
        let menus = |file: &mut CalendarFile| -> Result<(), app_calendar::Error> {
            if let Some(repeat) = repeat {
                file.set_repeat(&uid, repeat)?;
            }
            if let Some(minutes) = reminder {
                let before = minutes.map(|minutes| Duration::from_secs(u64::from(minutes) * 60));
                file.set_reminder(&uid, before)?;
            }
            Ok(())
        };
        match &mut editor.source {
            Some(source) => {
                let root = self.calendar_root()?;
                let store = CalendarStore::open(root).map_err(|error| error.to_string())?;
                source
                    .calendar
                    .update_event(&editor.uid, &fields, &jiff::tz::TimeZone::system())
                    .and_then(|()| menus(&mut source.calendar))
                    .and_then(|()| {
                        if clear_end {
                            source.calendar.clear_end(&editor.uid)?;
                        }
                        Ok(())
                    })
                    .map_err(event_error)?;
                store
                    .update_calendar(&source.name, &source.calendar, &source.hash)
                    .map_err(|error| match error {
                        StoreError::Conflict { .. } => {
                            "Event changed on disk; cancel, reload the calendar and try again."
                                .to_string()
                        }
                        other => other.to_string(),
                    })?;
            }
            None => {
                let file = CalendarFile::from_event(&editor.uid, &fields)
                    .and_then(|mut file| menus(&mut file).map(|()| file))
                    .map_err(event_error)?;
                self.store_new_event(&editor.uid, &file)?;
            }
        }
        Ok(())
    }

    fn calendar_root(&self) -> Result<std::path::PathBuf, String> {
        self.vault
            .as_ref()
            .map(|view| view.vault.root().join(CALENDAR_DIR))
            .ok_or_else(|| "No vault is open.".to_string())
    }

    /// Write a new one-event `.ics`; the form's Save and the capture prompt both end here.
    pub(super) fn create_event(&self, uid: &str, fields: &EventFields) -> Result<(), String> {
        let calendar = CalendarFile::from_event(uid, fields).map_err(event_error)?;
        self.store_new_event(uid, &calendar)
    }

    pub(super) fn store_new_event(&self, uid: &str, calendar: &CalendarFile) -> Result<(), String> {
        let store =
            CalendarStore::create(self.calendar_root()?).map_err(|error| error.to_string())?;
        store
            .create_calendar(&format!("{uid}.ics"), calendar)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    /// Cancel one occurrence of a series with an EXDATE, after the store's hash check.
    pub(super) fn skip_calendar_occurrence(
        &mut self,
        name: &str,
        uid: &str,
        occurrence: jiff::civil::DateTime,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = self.calendar_root().and_then(|root| {
            let store = CalendarStore::open(root).map_err(|error| error.to_string())?;
            let mut stored = store
                .read_calendar(name)
                .map_err(|error| error.to_string())?;
            stored
                .calendar
                .skip_occurrence(uid, occurrence)
                .map_err(event_error)?;
            store
                .update_calendar(name, &stored.calendar, &stored.hash)
                .map_err(|error| error.to_string())
        });
        match result {
            Ok(_) => self.load_calendar(window, cx),
            Err(message) => self.set_calendar_message(message, cx),
        }
    }

    /// The form's Delete: the edited event goes to the trash and the form closes.
    pub(super) fn delete_calendar_event(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((name, uid)) = self.calendar_editor.as_ref().and_then(|editor| {
            let source = editor.source.as_ref()?;
            Some((source.name.clone(), editor.uid.clone()))
        }) else {
            return;
        };
        match self.trash_calendar_resource(&name, &uid) {
            Ok(summary) => {
                self.calendar_editor = None;
                window.focus(&self.focus, cx);
                self.show_notice(Notice::info(format!("Moved {summary} to trash.")), cx);
                self.load_calendar(window, cx);
            }
            Err(message) => {
                if let Some(editor) = self.calendar_editor.as_mut() {
                    editor.message = Some(message);
                }
            }
        }
        cx.notify();
    }

    /// The form's Delete on a series: the same prompt a series row opens. The form stays
    /// open behind it, so Cancel leaves the draft as it was.
    fn delete_calendar_series_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((name, uid)) = self
            .calendar_editor
            .as_ref()
            .and_then(|editor| Some((editor.source.as_ref()?.name.clone(), editor.uid.clone())))
        else {
            return;
        };
        self.open_delete_series_prompt(&name, &uid, window, cx);
    }

    /// An event row's Delete: the same trash move, reported as a notice.
    pub(super) fn delete_calendar_item(
        &mut self,
        name: &str,
        uid: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The form's own series delete passes; any other row waits for the draft.
        let from_form = self
            .calendar_editor
            .as_ref()
            .is_some_and(|editor| editor.uid == uid);
        let result = match self.prompt_guard().filter(|_| !from_form) {
            Some(message) => Err(message),
            None => self.trash_calendar_resource(name, uid),
        };
        match result {
            Ok(summary) => {
                // Confirmed from the form: the edited series is gone, so is its form.
                if self
                    .calendar_editor
                    .as_ref()
                    .is_some_and(|editor| editor.uid == uid)
                {
                    self.calendar_editor = None;
                    window.focus(&self.focus, cx);
                }
                self.show_notice(Notice::info(format!("Moved {summary} to trash.")), cx);
                self.load_calendar(window, cx);
            }
            Err(message) => self.show_notice(Notice::danger(message), cx),
        }
        cx.notify();
    }

    /// Move the event's `.ics` to the vault's `.trash/`, as a note would go, and return
    /// its title. A file that also holds other events or tasks stays, because moving it
    /// would take them too.
    fn trash_calendar_resource(&self, name: &str, uid: &str) -> Result<String, String> {
        let store =
            CalendarStore::open(self.calendar_root()?).map_err(|error| error.to_string())?;
        let stored = store
            .read_calendar(name)
            .map_err(|error| error.to_string())?;
        let calendar = &stored.calendar;
        let only_this = calendar.todos().next().is_none()
            && calendar
                .events()
                .all(|event| event.is_ok_and(|event| event.uid == uid));
        if !only_this {
            return Err(
                "This event shares its file with other events or tasks, so it cannot be \
                 deleted on its own."
                    .to_owned(),
            );
        }
        let summary = calendar
            .events()
            .find_map(Result::ok)
            .map(|event| event.summary)
            .filter(|summary| !summary.is_empty())
            .unwrap_or_else(|| "the event".to_owned());
        let view = self.vault.as_ref().ok_or("No vault is open.")?;
        view.vault
            .trash(&format!("{CALENDAR_DIR}/{name}"))
            .map_err(|error| {
                tracing::warn!(%error, name, "could not trash a calendar file");
                format!("Could not move {summary} to trash.")
            })?;
        Ok(summary)
    }

    pub(super) fn close_calendar_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.take().is_none() {
            return;
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Open the shared date picker for the form's date field.
    pub(super) fn open_event_date_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(date) = self.calendar_editor.as_ref().map(|editor| editor.date) else {
            return;
        };
        let mut picker = DatePicker::new(
            DateTarget::EventDate,
            "Event date",
            Some(date),
            jiff::ZonedDateTime::now().date(),
        );
        picker.clearable = false;
        self.open_date_picker(picker, window, cx);
    }

    /// A day chosen in the picker goes into the open form; the draft keeps its other fields.
    pub(super) fn apply_event_date(
        &mut self,
        date: Option<jiff::civil::Date>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let (Some(date), Some(editor)) = (date, self.calendar_editor.as_mut()) {
            editor.date = date;
        }
        self.close_date_picker(window, cx);
        if let Some(editor) = &self.calendar_editor {
            editor.title.update(cx, |title, cx| title.focus(window, cx));
        }
    }

    pub(super) fn calendar_editor_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(editor) = &self.calendar_editor else {
            return div().into_any_element();
        };
        let repeat_menu = form_menu(
            "calendar-editor-repeat-pick",
            "Repeat",
            editor.repeat.label.clone(),
            REPEATS
                .map(|repeat| (repeat, repeat_label(repeat)))
                .to_vec(),
            |editor| &mut editor.repeat,
            cx,
        );
        let reminder_menu = form_menu(
            "calendar-editor-reminder-pick",
            "Reminder",
            editor.reminder.label.clone(),
            REMINDERS
                .map(|minutes| (minutes, reminder_label(minutes)))
                .to_vec(),
            |editor| &mut editor.reminder,
            cx,
        );
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let overlay = theme.overlay;

        let field = |label: &'static str, id: &'static str, input: AnyElement| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_xs().text_color(muted).child(label))
                .child(div().id(id).test_support().child(input))
                .into_any_element()
        };
        // Paired fields share a row only while the longest label fits; below
        // that they wrap to one column instead of pushing a control out of line.
        // 14.5rem is 232px at the default 16px rem, the Time label's width.
        let field_min = rems(scale::FIELD);

        // The one shared date input (D-0047): the field shows the day and opens the picker.
        let today = jiff::ZonedDateTime::now().date();
        let date_text = date_picker::picker_date(editor.date, today);
        let date_button = Button::new("calendar-editor-date-pick")
            .outline()
            .w_full()
            // Left-aligned like the Time input beside it; the calendar mark says
            // the field opens a picker, as the Link select's caret does.
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_left()
                            .child(date_text.clone()),
                    )
                    .child(
                        div().id("calendar-editor-date-icon").test_support().child(
                            Icon::default()
                                .path("icons/calendar.svg")
                                .size(rems(scale::ICON))
                                .text_color(muted),
                        ),
                    ),
            )
            .accessibility_label(format!("Event date, {date_text}"))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_event_date_picker(window, cx);
            }));

        // A series deletes every occurrence, so it says so and asks first, as its row does.
        let series = editor.recurring;
        let destructive = editor.source.as_ref().map(|_| {
            Button::new("calendar-editor-delete")
                .label(if series { "Delete series…" } else { "Delete" })
                .danger()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if series {
                        this.delete_calendar_series_from_form(window, cx);
                    } else {
                        this.delete_calendar_event(window, cx);
                    }
                }))
                .into_any_element()
        });
        let footer = dialog_footer(
            destructive,
            Button::new("calendar-editor-cancel")
                .label("Cancel")
                .ghost()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_calendar_editor(window, cx);
                })),
            Button::new("calendar-editor-save")
                .label("Save")
                .primary()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.save_calendar_event(window, cx);
                })),
        );

        overlay_enter(
            div()
                .id("calendar-editor-overlay")
                .test_support()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .flex_col()
                .pt(rems(scale::PANEL_TOP))
                .pb_3()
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
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .justify_center()
                        .items_start()
                        .child(overlay_enter(
                            div()
                                .id("calendar-editor")
                                .test_support()
                                .w(rems(scale::DIALOG))
                                .max_w_full()
                                // A short window scrolls the form instead of pushing
                                // Save and Cancel past the bottom edge.
                                .max_h_full()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .p_4()
                                .border_1()
                                .border_color(border)
                                .bg(theme.popover)
                                .text_color(theme.foreground)
                                .child(
                                    div()
                                        .id("calendar-editor-fields")
                                        .test_support()
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .child(DialogTitle::new().child(
                                            if editor.source.is_some() {
                                                "Edit event"
                                            } else {
                                                "New event"
                                            },
                                        ))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_3()
                                                .child(field(
                                                    "Title",
                                                    "calendar-editor-title",
                                                    Input::new(&editor.title)
                                                        .aria_label("Event title")
                                                        .text_sm()
                                                        .into_any_element(),
                                                ))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap_2()
                                                        .child(
                                                            div().flex_1().min_w(field_min).child(
                                                                field(
                                                                    "Date",
                                                                    "calendar-editor-date",
                                                                    date_button.into_any_element(),
                                                                ),
                                                            ),
                                                        )
                                                        .child(
                                                            // Start and End share one cell so the pair is as wide as Date.
                                                            div()
                                                                .flex_1()
                                                                .min_w(field_min)
                                                                .flex()
                                                                .gap_2()
                                                                .child(
                                                                    div().flex_1().min_w_0().child(
                                                                        field(
                                                                            "Time",
                                                                            "calendar-editor-time",
                                                                            Input::new(
                                                                                &editor.time,
                                                                            )
                                                                            .aria_label(
                                                                                "Event time",
                                                                            )
                                                                            .text_sm()
                                                                            .into_any_element(),
                                                                        ),
                                                                    ),
                                                                )
                                                                .child(
                                                                    div().flex_1().min_w_0().child(
                                                                        field(
                                                                            "End",
                                                                            "calendar-editor-end",
                                                                            Input::new(&editor.end)
                                                                                .aria_label(
                                                                                    "Event end",
                                                                                )
                                                                                .text_sm()
                                                                                .into_any_element(),
                                                                        ),
                                                                    ),
                                                                ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap_2()
                                                        .child(
                                                            div().flex_1().min_w(field_min).child(
                                                                field(
                                                                    "Repeat",
                                                                    "calendar-editor-repeat",
                                                                    repeat_menu,
                                                                ),
                                                            ),
                                                        )
                                                        .child(
                                                            div().flex_1().min_w(field_min).child(
                                                                field(
                                                                    "Reminder",
                                                                    "calendar-editor-reminder",
                                                                    reminder_menu,
                                                                ),
                                                            ),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap_2()
                                                        .child(
                                                            div().flex_1().min_w(field_min).child(
                                                                field(
                                                                    "Categories",
                                                                    "calendar-editor-categories",
                                                                    Input::new(&editor.categories)
                                                                        .aria_label(
                                                                            "Event categories",
                                                                        )
                                                                        .text_sm()
                                                                        .into_any_element(),
                                                                ),
                                                            ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w(field_min)
                                                                .child(field(
                                                                "Link",
                                                                "calendar-editor-link",
                                                                Select::new(&editor.link)
                                                                    .w_full()
                                                                    .menu_width(rems(
                                                                        scale::MENU_WIDE,
                                                                    ))
                                                                    .menu_max_h(rems(
                                                                        scale::MENU_MAX_H,
                                                                    ))
                                                                    .placeholder("No link")
                                                                    .search_placeholder(
                                                                        "Search projects, notes and folders",
                                                                    )
                                                                    .cleanable(true)
                                                                    .accessibility_label(
                                                                        "Event link",
                                                                    )
                                                                    .into_any_element(),
                                                            )),
                                                        ),
                                                )
                                                .child(field(
                                                    "Location",
                                                    "calendar-editor-location",
                                                    Input::new(&editor.location)
                                                        .aria_label("Event location")
                                                        .text_sm()
                                                        .into_any_element(),
                                                ))
                                                .child(field(
                                                    "Notes",
                                                    "calendar-editor-notes",
                                                    Textarea::new(&editor.notes)
                                                        .aria_label("Event notes")
                                                        .text_sm()
                                                        .into_any_element(),
                                                ))
                                                .when(editor.recurring, |fields| {
                                                    fields.child(
                                            div()
                                                .id("calendar-editor-series")
                                                .test_support()
                                                .aria_label(
                                                    "Series - edits apply to every occurrence",
                                                )
                                                .text_xs()
                                                .text_color(muted)
                                                .child(
                                                    "Series - edits apply to every occurrence",
                                                ),
                                        )
                                                })
                                                .when_some(
                                                    editor.message.clone(),
                                                    |fields, message| {
                                                        fields.child(
                                                            div()
                                                                .id("calendar-editor-message")
                                                                .test_support()
                                                                .aria_label(message.clone())
                                                                .text_xs()
                                                                .text_color(danger)
                                                                .child(message),
                                                        )
                                                    },
                                                ),
                                        ),
                                )
                                .child(footer),
                            "calendar-editor-panel",
                            rems(0.),
                            rems(SETTLE_REMS),
                            false,
                        )),
                ),
            "calendar-editor-backdrop",
            rems(0.),
            rems(0.),
            false,
        )
        .into_any_element()
    }

    pub(super) fn calendar_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let background = theme.background;
        let foreground = theme.foreground;

        let Some(view) = self.calendar_view() else {
            return div().into_any_element();
        };
        let today = jiff::ZonedDateTime::now().date();
        let categories = match &self.calendar_data {
            CalendarLoad::Loaded(data) => data.categories(),
            _ => Vec::new(),
        };
        let title = match view.span {
            CalendarSpan::Month => calendar_view::month_label(view.anchor),
            CalendarSpan::Week => calendar_view::week_label(&calendar_view::week_days(view.anchor)),
        };
        let warning = match &self.calendar_data {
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
            .flex_shrink_0()
            // The content fill joins the active Calendar tab; the sidebar fill left it floating.
            .bg(background)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .min_h(rems(scale::BAR))
                    .px_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .min_w_0()
                            .h(rems(scale::BAR))
                            .child(
                                Button::new("calendar-prev")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(IconName::ChevronLeft))
                                    .accessibility_label("Previous")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.step_calendar(false, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("calendar-title")
                                    .test_support()
                                    .aria_label(title.clone())
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    // The period is the surface's title; colour,
                                    // not size, keeps it ahead of the controls.
                                    .text_color(foreground)
                                    .child(title),
                            )
                            .child(
                                Button::new("calendar-next")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(IconName::ChevronRight))
                                    .accessibility_label("Next")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.step_calendar(true, cx);
                                    })),
                            ),
                    )
                    .child(divider(cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(rems(scale::BAR))
                            .flex_shrink_0()
                            .child(text_button(
                                "calendar-today",
                                "Today",
                                false,
                                cx,
                                |this, _, cx| this.calendar_today(cx),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_end()
                            .flex_wrap()
                            .gap_1()
                            .ml_auto()
                            .min_w_0()
                            .when(!categories.is_empty(), |row| {
                                row.child(calendar_category_filter(
                                    categories,
                                    view.category.clone(),
                                    cx,
                                ))
                                .child(divider(cx))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .h(rems(scale::BAR))
                                    .flex_shrink_0()
                                    .child(
                                        Button::new("calendar-new")
                                            .ghost()
                                            .small()
                                            .icon(Icon::new(IconName::Plus))
                                            .label("New event")
                                            .accessibility_label("New event")
                                            .on_click(cx.listener(
                                                |this, _: &ClickEvent, window, cx| {
                                                    this.new_calendar_event(window, cx);
                                                },
                                            )),
                                    ),
                            )
                            .child(divider(cx))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .h(rems(scale::BAR))
                                    .flex_shrink_0()
                                    .child(text_button(
                                        "calendar-month",
                                        "Month",
                                        view.span == CalendarSpan::Month,
                                        cx,
                                        |this, _, cx| {
                                            this.set_calendar_span(CalendarSpan::Month, cx)
                                        },
                                    ))
                                    .child(text_button(
                                        "calendar-week",
                                        "Week",
                                        view.span == CalendarSpan::Week,
                                        cx,
                                        |this, _, cx| {
                                            this.set_calendar_span(CalendarSpan::Week, cx)
                                        },
                                    )),
                            ),
                    ),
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
                        // A confirmation is status, not state: muted, like every notice.
                        .text_color(muted)
                        .px_3()
                        .pb_1()
                        .child(notice),
                )
            });

        let body = match &self.calendar_data {
            // The grid keeps its place while events load, so the tab never flashes a
            // blank pane; the Day panel carries the `Loading calendar…` line.
            CalendarLoad::Loading => {
                let none = CalendarData::default();
                match view.span {
                    CalendarSpan::Month => self.calendar_month(&none, view, today, cx),
                    CalendarSpan::Week => self.calendar_week(&none, view, today, cx),
                }
            }
            CalendarLoad::Error(error) => {
                view_error("calendar-error", error.clone(), cx, |this, window, cx| {
                    this.load_calendar(window, cx);
                })
            }
            // An empty calendar still draws the grid: due tasks and today live there, and
            // a blank first visit reads as broken. The Day panel says the day is quiet.
            CalendarLoad::Loaded(data) => match view.span {
                CalendarSpan::Month => self.calendar_month(data, view, today, cx),
                CalendarSpan::Week => self.calendar_week(data, view, today, cx),
            },
        };

        // The grid and the Day panel are one surface: the panel is a right column, or a
        // strip under the grid when the area is too narrow for both.
        let measure = self.main_measure(window);
        let beside = measure >= scale::DAY_PANEL_BESIDE_MIN;
        let panel =
            self.calendar_day_panel(if beside { scale::DAY_PANEL } else { measure }, beside, cx);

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
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(!beside, |split| split.flex_col())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .child(body),
                    )
                    .child(panel),
            )
            .when(self.calendar_editor.is_some(), |pane| {
                pane.child(self.calendar_editor_view(cx))
            })
            .into_any_element()
    }

    /// The Day panel: open tasks due the selected day, then all-day events, then timed
    /// events, all as shared item rows. Task and event loads fail independently.
    fn calendar_day_panel(&self, width: f32, beside: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let border = theme.border;
        let background = theme.background;
        let Some(view) = self.calendar_view() else {
            return div().into_any_element();
        };
        let today = jiff::ZonedDateTime::now().date();
        let day = view.anchor;
        let category = view.category.as_deref();
        let label = calendar_view::day_label(day, today);

        let mut body: Vec<AnyElement> = Vec::new();
        let due_tasks = self.due_task_indices(day);
        let cursor = self.day_cursor();
        let task_count = due_tasks.len();
        match &self.tasks {
            TaskList::Loading => body.push(
                div()
                    .id("calendar-tasks-loading")
                    .test_support()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(muted)
                    .child("Loading tasks…")
                    .into_any_element(),
            ),
            // A failed task load keeps the events and offers the same retry the
            // calendar's own failure does, so the panel never strands a half-loaded day.
            TaskList::Error(error) => body.push(sidebar_error(
                "calendar-task-error",
                error.clone(),
                cx,
                |this, window, cx| this.load_tasks(window, cx),
            )),
            TaskList::Loaded(_) => {
                for (position, index) in due_tasks.into_iter().enumerate() {
                    body.push(self.day_task_row(
                        position,
                        index,
                        width,
                        cursor == Some(position),
                        cx,
                    ));
                }
            }
        }
        let mut event_count = 0;
        match &self.calendar_data {
            CalendarLoad::Loading => {
                body.push(empty_state("Loading calendar…", muted).into_any_element());
            }
            CalendarLoad::Error(error) => {
                body.push(sidebar_error(
                    "calendar-day-error",
                    error.clone(),
                    cx,
                    |this, window, cx| this.load_calendar(window, cx),
                ));
            }
            CalendarLoad::Loaded(data) => {
                let events = day_events(data, day, category);
                event_count = events.len();
                // Tasks are part of "this day is empty", so wait for their load:
                // a "Nothing on this day" under "Loading tasks…" would be a lie.
                if event_count == 0 && task_count == 0 && matches!(self.tasks, TaskList::Loaded(_))
                {
                    // A missing `calendar/` folder is not the user's concern; a quiet
                    // day reads the same whether or not the folder exists yet.
                    body.push(
                        div()
                            .id("calendar-day-empty")
                            .test_support()
                            .aria_label("Nothing on this day")
                            .p_3()
                            .text_sm()
                            .text_color(muted)
                            .child("Nothing on this day")
                            .into_any_element(),
                    );
                }
                for (position, item) in events.into_iter().enumerate() {
                    body.push(self.day_event_row(
                        position,
                        item,
                        day,
                        width,
                        cursor == Some(task_count + position),
                        cx,
                    ));
                }
            }
        }
        let mut counts = Vec::new();
        if task_count > 0 {
            counts.push(count_label(task_count, "open task"));
        }
        if event_count > 0 {
            counts.push(count_label(event_count, "event"));
        }
        let count = counts.join(" - ");
        let header_label = if count.is_empty() {
            label.clone()
        } else {
            format!("{label} - {count}")
        };
        let day_header = div()
            .id("calendar-day-header")
            .test_support()
            .aria_label(header_label)
            .flex()
            .items_center()
            .flex_wrap()
            .justify_between()
            .gap_2()
            .px_3()
            .py_1()
            .flex_shrink_0()
            .text_xs()
            .text_color(muted)
            // The day is the section heading; the counts stay regular beside it.
            .child(div().child(label))
            .when(!count.is_empty(), |header| {
                header.child(div().min_w_0().truncate().text_color(muted).child(count))
            });

        div()
            .id("calendar-day-panel")
            .test_support()
            .flex_shrink_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(background)
            .border_color(border)
            .when(beside, |panel| panel.w(rems(scale::DAY_PANEL)).border_l_1())
            .when(!beside, |panel| {
                panel
                    .w_full()
                    .h(rems(scale::DAY_PANEL_STACKED_H))
                    // At the minimum window the strip would leave the grid a sliver;
                    // the list scrolls, the grid does not.
                    .max_h(relative(0.4))
                    .border_t_1()
            })
            .child(day_header)
            .child(
                div()
                    .id("calendar-day-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .map(|area| self.scroll_area(area, "calendar-day-list"))
                    .children(body),
            )
            .into_any_element()
    }

    /// One open task due on the selected day, as a shared item row: the marker toggles
    /// it, the row opens its note. The header names the date, so the row's date cell
    /// carries only the priority.
    fn day_task_row(
        &self,
        position: usize,
        index: usize,
        width: f32,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return div().into_any_element();
        };
        let Some(task) = tasks.get(index) else {
            return div().into_any_element();
        };
        let context = task_context_text(task, self.task_project_title(index), &self.inbox);
        let date = task.priority.clone().unwrap_or_default();
        let meta = item_row::item_row_meta(&context, &date);
        let spec = ItemRow {
            id: format!("calendar-day-task-{position}"),
            marker: task_marker(&task.status).to_owned(),
            marker_id: format!("calendar-day-task-toggle-{position}"),
            toggles: true,
            trailing: None,
            title: task.title.clone(),
            context,
            date,
            closed: false,
            selected,
            stacked: item_row::item_row_stacked(&task.title, &meta, width),
        };
        let actions = ItemRowActions {
            open: cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_task(index, window, cx);
            }),
            marker: cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.toggle_task(index, window, cx);
            }),
            menu: task_context_menu(
                DuePrompt {
                    path: task.path.clone(),
                    start: task.start,
                    title: task.title.clone(),
                },
                task.due.is_some(),
                cx.entity().downgrade(),
            ),
        };
        item_row(spec, actions, cx).into_any_element()
    }

    /// One event on the selected day, as a shared item row: the time is the marker, the
    /// row edits the event, the trailing button opens its link.
    fn day_event_row(
        &self,
        position: usize,
        item: &crate::calendar_view::CalendarItem,
        day: jiff::civil::Date,
        width: f32,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = item.day_text_on(day);
        // Only the start day carries the time; an all-day event has no marker.
        let marker = if day == item.start {
            item.time.clone().unwrap_or_default()
        } else {
            String::new()
        };
        let title = text
            .strip_prefix(&format!("{marker} "))
            .filter(|_| !marker.is_empty())
            .unwrap_or(&text)
            .to_owned();
        let categories = item.categories.join(", ");
        let context = match &item.location {
            Some(location) if !categories.is_empty() => format!("{location} - {categories}"),
            Some(location) => location.clone(),
            None => categories,
        };
        let meta = item_row::item_row_meta(&context, "");
        let name = item.name.clone();
        let uid = item.uid.clone();
        let menu_name = item.name.clone();
        let menu_uid = item.uid.clone();
        let skip = shown_occurrence(item);
        let series = item.recurring || item.moved;
        let link = item.link.clone().map(|link| {
            let label = crate::calendar_view::link_label(&link);
            Button::new(format!("calendar-day-event-link-{position}"))
                .flex_none()
                .small()
                .ghost()
                .icon(Icon::default().path("icons/external-link.svg"))
                .accessibility_label(format!("Open {link}"))
                .tooltip(format!("Open {label}"))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_event_link(&link, window, cx);
                }))
                .into_any_element()
        });
        // The link button takes a fixed slot beside the title.
        let room = if link.is_some() {
            width - scale::X8
        } else {
            width
        };
        let spec = ItemRow {
            id: format!("calendar-day-event-{position}"),
            marker_id: format!("calendar-day-event-time-{position}"),
            marker,
            toggles: false,
            trailing: link,
            stacked: item_row::item_row_stacked(&title, &meta, room),
            title,
            context,
            date: String::new(),
            closed: false,
            selected,
        };
        let actions = ItemRowActions {
            open: cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.edit_calendar_event(&name, uid.clone(), window, cx);
            }),
            marker: |_: &ClickEvent, _: &mut Window, _: &mut App| {},
            menu: {
                let shell = cx.entity().downgrade();
                move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                    event_menu(
                        menu,
                        shell.clone(),
                        menu_name.clone(),
                        menu_uid.clone(),
                        skip,
                        series,
                    )
                }
            },
        };
        item_row(spec, actions, cx).into_any_element()
    }

    /// Open tasks by due date, as indices into the loaded list. Month cells and week
    /// columns both list them beside events, so the grid shows what is due, not only
    /// what is scheduled.
    fn open_tasks_by_due(&self) -> BTreeMap<&str, Vec<usize>> {
        let mut due_tasks: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        if let TaskList::Loaded(tasks) = &self.tasks {
            for (index, task) in tasks.iter().enumerate() {
                if task.status == TaskStatus::Todo.as_str()
                    && let Some(due) = task_day(task)
                {
                    due_tasks.entry(due).or_default().push(index);
                }
            }
        }
        due_tasks
    }

    pub(super) fn calendar_month(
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
        let due_tasks = self.open_tasks_by_due();
        let days = calendar_view::month_days(view.anchor);
        let mut weeks = Vec::with_capacity(6);
        for week in days.chunks(7) {
            let mut cells = Vec::with_capacity(7);
            for date in week {
                let due = due_tasks
                    .get(date.to_string().as_str())
                    .map_or(&[][..], Vec::as_slice);
                cells.push(self.calendar_day(*date, data, view, today, due, cx));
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

    pub(super) fn calendar_week(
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
        let category = view.category.as_deref();
        let due_tasks = self.open_tasks_by_due();
        let mut columns = Vec::with_capacity(7);
        for (index, day) in days.iter().enumerate() {
            let date = *day;
            let selected = date == view.anchor;
            let is_today = date == today;
            let mut children: Vec<AnyElement> = Vec::new();
            for (item_index, item) in data
                .events_on(date)
                .filter(|item| item.has_category(category))
                .enumerate()
            {
                children.push(calendar_pill(
                    format!("calendar-event-{date}-{index}-{item_index}"),
                    item,
                    date,
                    cx,
                ));
            }
            if let TaskList::Loaded(tasks) = &self.tasks {
                let due = due_tasks
                    .get(date.to_string().as_str())
                    .map_or(&[][..], Vec::as_slice);
                for (slot, task_index) in due.iter().enumerate() {
                    if let Some(task) = tasks.get(*task_index) {
                        children.push(calendar_task_pill(
                            format!("calendar-task-{date}-{slot}"),
                            task,
                            muted,
                        ));
                    }
                }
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
                    // The lines between days: the pane seam and the window edge
                    // are the outer edges, so only the columns after the first
                    // draw a hairline.
                    .when(index > 0, |column| column.border_l_1())
                    .border_color(border)
                    .p_2()
                    .cursor_pointer()
                    .when(selected, |column| column.bg(active))
                    .when(!selected, move |column| {
                        column.hover(move |column| column.bg(hover))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.select_calendar_day(date, cx);
                    }))
                    .context_menu({
                        let shell = cx.entity().downgrade();
                        move |menu, _, _| {
                            let new_event = shell.clone();
                            menu.item(PopupMenuItem::new("New event").on_click(
                                move |_, window, cx| {
                                    let _ = new_event.update(cx, |this, cx| {
                                        this.select_calendar_day(date, cx);
                                        this.new_calendar_event(window, cx);
                                    });
                                },
                            ))
                        }
                    })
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
                            .map(|area| {
                                self.scroll_area(area, format!("calendar-week-events-{date}"))
                            })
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
        due: &[usize],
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
        let category = view.category.as_deref();
        let events: Vec<_> = data
            .events_on(date)
            .filter(|item| item.has_category(category))
            .collect();
        // A cell lists up to three items, events first and then due tasks, and counts
        // the rest as `+n`; the Day panel holds the full list.
        // shortcut: a short cell clips lines (overflow is hidden), upgrade to a cell
        // height based line count if the smallest window needs it.
        let total = events.len() + due.len();
        let shown = total.min(MONTH_CELL_ITEMS);
        let shown_events = events.len().min(shown);
        // The Monday-first grid: only the columns after the first draw a hairline.
        let left_border = date.weekday().to_monday_zero_offset() != 0;

        let mut children: Vec<AnyElement> = Vec::new();
        children.push(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_end()
                .gap_1()
                .child(
                    div()
                        .text_xs()
                        .when(!in_month, |number| number.text_color(muted))
                        .when(is_today, move |number| number.text_color(accent))
                        .child(date.day().to_string()),
                )
                .into_any_element(),
        );
        for (index, item) in events.iter().take(shown_events).enumerate() {
            children.push(calendar_pill(
                format!("calendar-event-{date}-{index}"),
                item,
                date,
                cx,
            ));
        }
        if let TaskList::Loaded(tasks) = &self.tasks {
            for (slot, index) in due.iter().take(shown - shown_events).enumerate() {
                if let Some(task) = tasks.get(*index) {
                    children.push(calendar_task_pill(
                        format!("calendar-task-{date}-{slot}"),
                        task,
                        muted,
                    ));
                }
            }
        }
        if total > shown {
            let extra = total - shown;
            // Not a control: a click lands on the cell, which selects the day, and the
            // Day panel lists everything on it.
            children.push(
                div()
                    .id(format!("calendar-more-{date}"))
                    .test_support()
                    .aria_label(format!("+{extra} more"))
                    .flex_shrink_0()
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(format!("+{extra}"))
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
            // Only the lines between cells: every cell owns its top and (except
            // the first column) its left hairline, so no seam is drawn twice.
            .border_t_1()
            .when(left_border, |day| day.border_l_1())
            .border_color(border)
            .px_1()
            .py(px(scale::HAIRLINE_PX))
            .line_height(relative(1.1))
            .overflow_hidden()
            .cursor_pointer()
            .text_color(foreground)
            .when(selected, |day| day.bg(active))
            .when(!selected, move |day| day.hover(move |day| day.bg(hover)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.select_calendar_day(date, cx);
            }))
            .context_menu({
                let shell = cx.entity().downgrade();
                move |menu, _, _| {
                    let new_event = shell.clone();
                    menu.item(
                        PopupMenuItem::new("New event").on_click(move |_, window, cx| {
                            let _ = new_event.update(cx, |this, cx| {
                                this.select_calendar_day(date, cx);
                                this.new_calendar_event(window, cx);
                            });
                        }),
                    )
                }
            })
            .children(children)
            .into_any_element()
    }
}

/// An event edit's error as the user reads it: the "invalid event: " prefix is ours.
fn event_error(error: app_calendar::Error) -> String {
    let text = error.to_string();
    text.strip_prefix("invalid event: ")
        .unwrap_or(&text)
        .to_owned()
}

pub(super) fn new_calendar_editor(
    window: &mut Window,
    cx: &mut Context<Shell>,
    source: Option<StoredCalendar>,
    uid: String,
    fields: EventFields,
    recurring: bool,
    link: Entity<LinkSelect>,
) -> CalendarEditor {
    let time = fields
        .time
        .map(|time| time.strftime("%H:%M").to_string())
        .unwrap_or_default();
    let title = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("Required")
            .default_value(fields.summary)
    });
    let time = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("All day")
            .default_value(time)
    });
    let end = fields
        .end
        .map(|end| end.strftime("%H:%M").to_string())
        .unwrap_or_default();
    let end = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("No end")
            .default_value(end)
    });
    let categories = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("None - separate with commas")
            .default_value(fields.categories.join(", "))
    });
    let location = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder("None")
            .default_value(fields.location.unwrap_or_default())
    });
    // Enter breaks the line in Notes; Ctrl+Enter still saves through PressEnter.
    let notes = cx.new(|cx| {
        TextareaState::new(window, cx)
            .auto_grow(2, 6)
            .placeholder("None")
            .default_value(fields.description.unwrap_or_default())
    });
    let mut events = Vec::with_capacity(6);
    events.push(cx.subscribe_in(
        &notes,
        window,
        |shell, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                shell.save_calendar_event(window, cx);
            }
        },
    ));
    for input in [&title, &time, &end, &categories, &location] {
        events.push(
            cx.subscribe_in(input, window, |shell, _, event: &InputEvent, window, cx| {
                // Typing repaints the input itself; only Enter saves.
                if let InputEvent::PressEnter { .. } = event {
                    shell.save_calendar_event(window, cx);
                }
            }),
        );
    }
    title.update(cx, |state, cx| state.focus(window, cx));
    CalendarEditor {
        source,
        uid,
        title,
        date: fields.date,
        time,
        loaded_end: fields.end,
        end,
        categories,
        location,
        notes,
        link,
        recurring,
        repeat: FormChoice::loaded(repeat_label(None)),
        reminder: FormChoice::loaded(reminder_label(None)),
        timed_reminder: false,
        message: None,
        _events: events,
    }
}

/// The occurrence a row shows, as written in the file; all-day ones are at midnight.
/// `None` for a non-recurring event, where "Skip this one" makes no sense.
fn shown_occurrence(item: &crate::calendar_view::CalendarItem) -> Option<jiff::civil::DateTime> {
    item.recurring.then_some(item.occurrence)
}

/// Edit, Skip this one and Delete: the one menu the Day row, the grid pill and the
/// form's context rows share.
fn event_menu(
    menu: PopupMenu,
    shell: WeakEntity<Shell>,
    name: String,
    uid: String,
    occurrence: Option<jiff::civil::DateTime>,
    series: bool,
) -> PopupMenu {
    let edit = shell.clone();
    let (edit_name, edit_uid) = (name.clone(), uid.clone());
    let mut menu = menu.item(
        PopupMenuItem::new("Edit event").on_click(move |_, window, cx| {
            let _ = edit.update(cx, |this, cx| {
                this.edit_calendar_event(&edit_name, edit_uid.clone(), window, cx);
            });
        }),
    );
    if let Some(occurrence) = occurrence {
        let skip = shell.clone();
        let (skip_name, skip_uid) = (name.clone(), uid.clone());
        menu = menu.item(
            PopupMenuItem::new("Skip this one").on_click(move |_, window, cx| {
                let _ = skip.update(cx, |this, cx| {
                    this.skip_calendar_occurrence(&skip_name, &skip_uid, occurrence, window, cx);
                });
            }),
        );
    }
    // A series row (moved occurrences included) deletes every occurrence, so it says so
    // and asks first.
    menu.separator().item(
        PopupMenuItem::new(if series { "Delete series…" } else { "Delete" }).on_click(
            move |_, window, cx| {
                let _ = shell.update(cx, |this, cx| {
                    if series {
                        this.open_delete_series_prompt(&name, &uid, window, cx);
                    } else {
                        this.delete_calendar_item(&name, &uid, window, cx);
                    }
                });
            },
        ),
    )
}

/// The category filter button: one menu item per category from the loaded events.
pub(super) fn calendar_category_filter(
    categories: Vec<String>,
    current: Option<String>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let shell = cx.entity().downgrade();
    // No "Category: All" sentence: the width belongs to the close control at
    // the minimum window. The tooltip and menu name the filter.
    let label = current.clone().unwrap_or_else(|| "All".to_owned());
    let accessible = format!(
        "Filter by category, current {}",
        current.as_deref().unwrap_or("All")
    );
    Button::new("calendar-category-filter")
        .ghost()
        .small()
        .label(label)
        .accessibility_label(accessible)
        .tooltip("Filter by category")
        .dropdown_menu(move |menu, _, _| {
            let all = shell.clone();
            let mut menu = menu.item(
                PopupMenuItem::new("All categories")
                    .checked(current.is_none())
                    .on_click(move |_, _, cx| {
                        let _ = all.update(cx, |this, cx| this.set_calendar_category(None, cx));
                    }),
            );
            for category in &categories {
                let item = shell.clone();
                let value = category.clone();
                let selected = current.as_deref() == Some(category.as_str());
                menu = menu.item(
                    PopupMenuItem::new(category.clone())
                        .checked(selected)
                        .on_click(move |_, _, cx| {
                            let value = value.clone();
                            let _ = item
                                .update(cx, |this, cx| this.set_calendar_category(Some(value), cx));
                        }),
                );
            }
            menu
        })
        .into_any_element()
}

/// A form menu. `picked` stays `None` until the user chooses, so an untouched form
/// leaves the file's own rule or alarms alone; `label` is what the menu shows.
pub(super) struct FormChoice<T> {
    pub(super) picked: Option<T>,
    pub(super) label: String,
}

impl<T> FormChoice<T> {
    fn loaded(label: String) -> Self {
        Self {
            picked: None,
            label,
        }
    }
}

const REPEATS: [Option<Frequency>; 5] = [
    None,
    Some(Frequency::Daily),
    Some(Frequency::Weekly),
    Some(Frequency::Monthly),
    Some(Frequency::Yearly),
];

fn repeat_label(repeat: Option<Frequency>) -> String {
    match repeat {
        None => "Does not repeat",
        Some(Frequency::Daily) => "Every day",
        Some(Frequency::Weekly) => "Every week",
        Some(Frequency::Monthly) => "Every month",
        Some(Frequency::Yearly) => "Every year",
    }
    .to_owned()
}

/// Reminder presets in minutes before the start.
const REMINDERS: [Option<u32>; 8] = [
    None,
    Some(0),
    Some(5),
    Some(10),
    Some(15),
    Some(30),
    Some(60),
    Some(1_440),
];

fn reminder_label(minutes: Option<u32>) -> String {
    match minutes {
        None => "No reminder".to_owned(),
        Some(0) => "At start".to_owned(),
        Some(60) => "1 hour before".to_owned(),
        Some(1_440) => "1 day before".to_owned(),
        Some(minutes) => format!("{minutes} min before"),
    }
}

/// What the Reminder menu shows for a loaded event: a preset, or `Custom` for alarms it
/// cannot name (several, absolute, odd offsets).
fn loaded_reminder(alarms: &[app_calendar::Alarm]) -> String {
    use app_calendar::AlarmTrigger;
    let minutes = match alarms {
        [] => return reminder_label(None),
        [alarm] => match alarm.trigger {
            AlarmTrigger::Before(offset) => Some(offset.as_secs()),
            AlarmTrigger::After(offset) if offset.is_zero() => Some(0),
            _ => None,
        },
        _ => None,
    };
    minutes
        .filter(|seconds| seconds % 60 == 0)
        .and_then(|seconds| u32::try_from(seconds / 60).ok())
        .filter(|minutes| REMINDERS.contains(&Some(*minutes)))
        .map_or_else(
            || "Custom".to_owned(),
            |minutes| reminder_label(Some(minutes)),
        )
}

/// A form field that opens a menu of `choices`, shaped like the Date field.
fn form_menu<T: Copy + 'static>(
    id: &'static str,
    name: &'static str,
    label: String,
    choices: Vec<(T, String)>,
    field: fn(&mut CalendarEditor) -> &mut FormChoice<T>,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let shell = cx.entity().downgrade();
    let muted = cx.theme().muted_foreground;
    Button::new(id)
        .outline()
        .w_full()
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(div().min_w_0().truncate().text_left().child(label.clone()))
                .child(
                    Icon::new(IconName::ChevronDown)
                        .size(rems(scale::ICON))
                        .text_color(muted),
                ),
        )
        .accessibility_label(format!("{name}, {label}"))
        .dropdown_menu(move |mut menu, _, _| {
            for (value, text) in &choices {
                let (shell, value, text) = (shell.clone(), *value, text.clone());
                menu = menu.item(
                    PopupMenuItem::new(text.clone())
                        .checked(text == label)
                        .on_click(move |_, _, cx| {
                            let _ = shell.update(cx, |this, cx| {
                                if let Some(editor) = this.calendar_editor.as_mut() {
                                    let choice = field(editor);
                                    // Re-picking what is shown is not a change, so a
                                    // loaded rule or alarm is never rewritten by it.
                                    if choice.label != text {
                                        choice.picked = Some(value);
                                        choice.label = text.clone();
                                    }
                                }
                                cx.notify();
                            });
                        }),
                );
            }
            menu
        })
        .into_any_element()
}

/// Split the form's comma-separated categories; empty and case-insensitive
/// duplicates are dropped so a round-trip does not grow the list.
fn parse_categories(raw: &str) -> Vec<String> {
    let mut categories: Vec<String> = Vec::new();
    for category in raw.split(',') {
        let category = category.trim();
        if !category.is_empty()
            && !categories
                .iter()
                .any(|known| known.eq_ignore_ascii_case(category))
        {
            categories.push(category.to_owned());
        }
    }
    categories
}

/// Items a month cell lists before it counts the rest as `+n`.
const MONTH_CELL_ITEMS: usize = 3;

/// An open task due on a month cell's day. It has no action of its own: the cell
/// selects the day and the Day panel carries the row.
fn calendar_task_pill(id: String, task: &TaskRecord, muted: Hsla) -> AnyElement {
    let text = format!("{} {}", task_marker(&task.status), task.title);
    div()
        .id(id)
        .test_support()
        .aria_label(text.clone())
        .flex_shrink_0()
        .w_full()
        .truncate()
        .text_xs()
        .text_color(muted)
        .child(text)
        .into_any_element()
}

pub(super) fn calendar_pill(
    id: String,
    item: &crate::calendar_view::CalendarItem,
    date: jiff::civil::Date,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let theme = cx.theme();
    let hover = theme.list_hover;
    let muted = theme.muted_foreground;
    // Timed and all-day events share one colour: the accent marks state, and
    // the leading time already says which kind of event this is. A continuation
    // day is muted so the start day stays the anchor.
    let color = if date == item.start {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let name = item.name.clone();
    let uid = item.uid.clone();
    let menu_name = item.name.clone();
    let menu_uid = item.uid.clone();
    let text = item.text_on(date);
    // The time is metadata and the summary is the title, as in the Day list;
    // the grid keeps one line by truncating the summary, not the whole row.
    let time = (date == item.start).then(|| item.time.clone()).flatten();
    let summary = match &time {
        Some(time) => {
            let prefix = format!("{time} ");
            text.strip_prefix(&prefix).unwrap_or(&text).to_owned()
        }
        None => text.clone(),
    };
    div()
        .id(id)
        .test_support()
        .aria_label(text.clone())
        .flex_shrink_0()
        .text_xs()
        .text_color(color)
        .w_full()
        .truncate()
        .cursor_pointer()
        .hover(move |pill| pill.bg(hover))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.edit_calendar_event(&name, uid.clone(), window, cx);
        }))
        .context_menu({
            let shell = cx.entity().downgrade();
            let skip = shown_occurrence(item);
            let series = item.recurring || item.moved;
            move |menu, _, _| {
                event_menu(
                    menu,
                    shell.clone(),
                    menu_name.clone(),
                    menu_uid.clone(),
                    skip,
                    series,
                )
            }
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .w_full()
                .min_w_0()
                .when_some(time, |row, time| {
                    row.child(div().flex_none().text_color(muted).child(time))
                })
                .child(div().flex_1().min_w_0().truncate().child(summary)),
        )
        .into_any_element()
}

/// A timestamp + pid is unique enough for one local writer; the UID is the file name.
pub(super) fn new_event_uid() -> String {
    format!(
        "{}-{}@ksic",
        jiff::Timestamp::now().as_nanosecond(),
        app_core::fs::process_tag()
    )
}

/// One row of the Day panel, for the keyboard.
enum DayTarget {
    Task(usize),
    /// Event name and uid, as `edit_calendar_event` takes them.
    Event(String, String),
}

/// The day's events as the panel lists them: all-day first, then timed.
fn day_events<'a>(
    data: &'a CalendarData,
    day: jiff::civil::Date,
    category: Option<&str>,
) -> Vec<&'a crate::calendar_view::CalendarItem> {
    let on_day = || {
        data.events_on(day)
            .filter(move |item| item.has_category(category))
    };
    on_day()
        .filter(|item| item.time.is_none())
        .chain(on_day().filter(|item| item.time.is_some()))
        .collect()
}
