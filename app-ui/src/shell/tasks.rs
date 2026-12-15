//! Task selection, toggling, capture and note-writing actions.

use gpui_kit::ScrollStrategy;

use super::*;

impl Shell {
    pub(super) fn toggle_tasks(
        &mut self,
        _: &ToggleTasks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            return;
        }
        if self.tasks_surface() {
            self.leave_tasks(window, cx);
        } else {
            self.show_tasks(window, cx);
        }
    }

    /// Leave the Tasks tab for the note you are in; the tab stays in the strip.
    pub(super) fn leave_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.active {
            Some(index) => self.activate_tab(index, window, cx),
            None => self.show_notes(window, cx),
        }
    }

    /// ctrl-g: from another tab open Tasks as one flat list; inside Tasks toggle the
    /// group-by. It never opens the calendar.
    pub(super) fn toggle_agenda(
        &mut self,
        _: &ToggleAgenda,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            return;
        }
        if !self.tasks_surface() {
            self.show_tasks_flat(window, cx);
            return;
        }
        let next = match self.task_grouping {
            TaskGrouping::Project => TaskGrouping::Flat,
            TaskGrouping::Flat => TaskGrouping::Project,
        };
        self.set_task_grouping(next, cx);
    }

    pub(super) fn move_task_selection(&mut self, key: &str, cx: &mut Context<Self>) {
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
            // The list is virtualised; a selection moved past the viewport would
            // otherwise be invisible and Enter would open an unseen row.
            if self.tasks_selected()
                && let Some(row) = self.task_row_of(next)
            {
                self.task_scroll
                    .scroll_to_item(row, ScrollStrategy::Nearest);
            }
            cx.notify();
        }
    }

    /// Row index of a task in the Tasks view's list, counting its project headers.
    fn task_row_of(&self, task: usize) -> Option<usize> {
        if self.task_groups.is_empty() {
            return self.task_visible.iter().position(|&index| index == task);
        }
        let mut row = 0;
        for group in &self.task_groups {
            row += 1;
            if let Some(offset) = group.tasks.iter().position(|&index| index == task) {
                return Some(row + offset);
            }
            row += group.tasks.len();
        }
        None
    }

    /// The task a view action targets: the Tasks selection or the project page's.
    pub(super) fn task_action_index(&self) -> Option<usize> {
        if self.tasks_surface() {
            return self.listed_task();
        }
        if self.hub_surface() {
            return self
                .project_task_indices()
                .contains(&self.task_selected)
                .then_some(self.task_selected);
        }
        None
    }

    /// `d`: open the date picker for a task.
    pub(super) fn open_due_prompt(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(index),
            _ => None,
        }) else {
            return;
        };
        let current = task.due.as_deref().and_then(|due| due.parse().ok());
        let picker = DatePicker::new(
            DateTarget::TaskDue(DuePrompt {
                path: task.path.clone(),
                start: task.start,
                title: task.title.clone(),
            }),
            format!("Due date for \"{}\"", task.title),
            current,
            jiff::ZonedDateTime::now().date(),
        );
        self.open_date_picker(picker, window, cx);
    }

    /// `shift-d`: remove a task's due date without opening the prompt.
    pub(super) fn clear_task_due(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(task) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(index),
            _ => None,
        }) else {
            return;
        };
        // A scheduled-only task shows "sched", which this key does not touch; say so.
        if task.due.is_none() {
            let message = if task.scheduled.is_some() {
                "This task has a scheduled date, not a due date. Edit ⏳ in its note."
            } else {
                "This task has no due date."
            };
            self.show_notice(Notice::info(message.to_owned()), cx);
            return;
        }
        let prompt = DuePrompt {
            path: task.path.clone(),
            start: task.start,
            title: task.title.clone(),
        };
        self.write_task_due(&prompt, None, window, cx);
    }

    /// Rewrite only that task's `📅` token, from the picker or `shift-d`.
    pub(super) fn write_task_due(
        &mut self,
        prompt: &DuePrompt,
        due: Option<jiff::civil::Date>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let in_prompt = self.date_picker.is_some();
        if self.dirty_tab(&prompt.path, cx).is_some() {
            self.refuse_due(UNSAVED_DUE.to_owned(), in_prompt, cx);
            return;
        }
        // A toggle writing in the background would overwrite this edit, or this its.
        if self.task_toggle_busy {
            self.refuse_due(TOGGLE_BUSY.to_owned(), in_prompt, cx);
            return;
        }
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let disk = match vault.read_note(&prompt.path) {
            Ok(content) => content,
            Err(error) => {
                self.refuse_due(error.to_string(), in_prompt, cx);
                return;
            }
        };
        let task = app_core::task::parse_note(&disk.text)
            .into_iter()
            .find(|task| task.range.start == prompt.start && task.title == prompt.title);
        let Some(task) = task else {
            self.refuse_due(STALE_TASK.to_owned(), in_prompt, cx);
            self.load_tasks(window, cx);
            return;
        };
        let Some(text) = task.set_due(&disk.text, due) else {
            self.refuse_due(STALE_TASK.to_owned(), in_prompt, cx);
            self.load_tasks(window, cx);
            return;
        };
        if text == disk.text {
            self.task_message = None;
            self.close_date_picker(window, cx);
            return;
        }
        match vault.write_note(&prompt.path, &text) {
            Ok(hash) => {
                self.task_message = None;
                let content = NoteContent { text, hash };
                self.apply_tab_text(&prompt.path, content, window, cx);
                self.close_date_picker(window, cx);
                self.refresh_tasks_if_visible(window, cx);
            }
            Err(error) => self.refuse_due(error.to_string(), in_prompt, cx),
        }
        cx.notify();
    }

    fn refuse_due(&mut self, message: String, in_prompt: bool, cx: &mut Context<Self>) {
        if in_prompt && let Some(picker) = self.date_picker.as_mut() {
            picker.message = Some(message);
        } else {
            self.task_message = Some(message);
        }
        cx.notify();
    }

    /// The selected task, when the Tasks view lists it. A filter can hide the
    /// selection, and a key must never act on a row the user cannot see.
    pub(super) fn listed_task(&self) -> Option<usize> {
        (matches!(self.tasks, TaskList::Loaded(_))
            && self.task_visible.contains(&self.task_selected))
        .then_some(self.task_selected)
    }

    /// Where a task a menu or the selection captured sits now, after a reload re-sorted
    /// the list; `None` once it is gone or changed.
    pub(super) fn task_index_of(&self, task: &DuePrompt) -> Option<usize> {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return None;
        };
        tasks.iter().position(|record| {
            record.path == task.path && record.start == task.start && record.title == task.title
        })
    }

    /// Task indices the Tasks view lists, in rendered order.
    pub(super) fn visible_task_indices(&self) -> Vec<usize> {
        match &self.tasks {
            TaskList::Loaded(_) => self.task_visible.clone(),
            _ => Vec::new(),
        }
    }

    /// Keep the selection on a row the current surface renders.
    ///
    /// A load in flight leaves the index alone; the project load clamps before
    /// the task load lands, and resetting there would lose the selection.
    pub(super) fn clamp_task_selection(&mut self) {
        if !matches!(self.tasks, TaskList::Loaded(_)) {
            return;
        }
        // The calendar's Day list and the project page pick rows by task index; only
        // the Tasks view lists a filtered subset to clamp to.
        let visible = if self.tasks_selected() {
            self.visible_task_indices()
        } else if self.hub_surface() {
            self.project_task_indices()
        } else {
            return;
        };
        let hint = self.task_row_hint.take();
        if visible.is_empty() {
            self.task_selected = 0;
        } else if !visible.contains(&self.task_selected) {
            // A toggled task that left the list hands its row to the one shown after it.
            if let Some(row) = hint {
                self.task_selected = visible[row.min(visible.len() - 1)];
                return;
            }
            self.task_selected = visible
                .iter()
                .copied()
                .find(|&index| index > self.task_selected)
                .or_else(|| visible.last().copied())
                .unwrap_or(0);
        }
    }

    /// Open a task's source note with the caret on the task's line.
    pub(super) fn open_task(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(task) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(index),
            _ => None,
        }) else {
            return;
        };
        let (path, title) = (task.path.clone(), task.title.clone());
        // A clicked row is the selection when the user comes back to the pane.
        self.task_selected = index;
        // The caret lands on the task's own text, the same way a search hit does. The
        // needle starts at the checkbox's `] `, so a heading with the same words is not
        // the hit.
        if !title.is_empty() {
            self.pending_caret = Some((path.clone(), format!("{TASK_CARET_ANCHOR}{title}")));
        }
        if !self.open_vault_note(&path, window, cx) {
            self.pending_caret = None;
            self.task_message = Some(format!("{path} is not in the notes list any more."));
            cx.notify();
            return;
        }
        // A note already open in a tab has no load to apply the caret after.
        self.apply_pending_caret(window, cx);
    }

    /// Space: flip the selected task's checkbox in its source note.
    ///
    /// Only the state byte is rewritten; the rest of the note stays byte-identical.
    pub(super) fn toggle_task(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
            self.task_message = Some(unsaved_task_toggle(&record.path));
            cx.notify();
            return;
        }
        // A second toggle while one is running would rewrite from stale bytes; say so
        // instead of dropping the key silently.
        if self.task_toggle_busy {
            self.task_message = Some(TOGGLE_BUSY.to_owned());
            cx.notify();
            return;
        }

        self.task_toggle_busy = true;
        // Re-read so the toggle starts from the bytes on disk, not a stale index row.
        let path = record.path.clone();
        self.spawn_guarded(
            window,
            cx,
            move || toggle_on_disk(&vault, &record),
            |_| true,
            move |shell, result, window, cx| {
                shell.task_toggle_busy = false;
                match result {
                    Ok(content) => {
                        shell.task_message = None;
                        // A buffer typed into while this ran keeps its text; its
                        // next save hits the hash guard and offers overwrite or reload.
                        if shell.dirty_tab(&path, cx).is_none() {
                            shell.apply_tab_text(&path, content, window, cx);
                        }
                    }
                    Err(ToggleError::Stale) => {
                        shell.task_message = Some(STALE_TASK.to_owned());
                    }
                    Err(ToggleError::Io(message)) => shell.task_message = Some(message),
                }
                cx.notify();
                shell.load_tasks(window, cx);
            },
        );
    }

    /// Where ctrl-n captures, and why (D-0048): the note you are in, else the vault
    /// inbox. "The note you are in" is the selected tab only; a view tab captures
    /// into the inbox. A note inside a repository routes to the inbox too, and the
    /// prompt says so, because ksic never writes into a repository.
    pub(super) fn capture_route(&self) -> CaptureRoute {
        let inbox = || self.inbox.clone();
        // On a hub the capture is the project's own checklist, `Tasks.md`; a
        // repository gets the inbox instead, because ksic never writes inside one.
        if let Some(folder) = self.selected_project() {
            let target = join_path(Some(folder), PROJECT_TASKS);
            let repo = self
                .vault
                .as_ref()
                .and_then(|view| repo_folder(view.vault.root(), &target));
            let Some(repo) = repo else {
                return CaptureRoute { target, hint: None };
            };
            // A plain project inside a repository is not one itself; name it right.
            let what = if repo == folder { "is" } else { "is inside" };
            return CaptureRoute {
                target: inbox(),
                hint: Some(format!(
                    "{} {what} a repository, adding to {} instead",
                    self.project_title(folder),
                    note_name(&self.inbox)
                )),
            };
        }
        let Some(path) = self
            .selected
            .and_then(|index| self.tabs.get(index))
            .and_then(Tab::as_note)
            .map(|note| note.path.clone())
        else {
            return CaptureRoute {
                target: inbox(),
                hint: None,
            };
        };
        let in_repo = self
            .vault
            .as_ref()
            .is_some_and(|view| repo_folder(view.vault.root(), &path).is_some());
        if in_repo && path != self.inbox {
            return CaptureRoute {
                target: inbox(),
                hint: Some(format!(
                    "{} is in a repository, adding to {} instead",
                    note_name(&path),
                    note_name(&self.inbox)
                )),
            };
        }
        CaptureRoute {
            target: path,
            hint: None,
        }
    }

    #[cfg(test)]
    pub(super) fn capture_target(&self) -> String {
        self.capture_route().target
    }

    /// Why a dirty note could not be saved ahead of a capture.
    fn capture_save_failure(&self, index: usize) -> String {
        match self.note(index) {
            Some(note) if note.conflict => format!(
                "{} changed on disk: reload or save it before capturing.",
                note_name(&note.path)
            ),
            Some(note) => note.message.as_ref().map_or_else(
                || UNSAVED_CAPTURE.to_owned(),
                |message| format!("Could not save {}: {message}", note_name(&note.path)),
            ),
            None => UNSAVED_CAPTURE.to_owned(),
        }
    }

    /// Enter in the capture prompt: parse the line and append one task to the target
    /// note, or the vault's inbox when the prompt has no target.
    ///
    /// A dirty target is saved first through the normal save path; if that fails the
    /// prompt stays open with the error. The prompt also stays open, with its text,
    /// when the file changed between the read and the write.
    pub(super) fn capture_task(
        &mut self,
        input: &str,
        target: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let capture = app_core::capture::parse(input, jiff::ZonedDateTime::now().date());
        if capture.title.is_empty() {
            self.close_palette(window, cx);
            return;
        }
        if capture.time.is_some() {
            self.capture_event(&capture, window, cx);
            return;
        }
        if self.task_toggle_busy {
            self.capture_message = Some(TOGGLE_BUSY.to_owned());
            cx.notify();
            return;
        }
        let title = capture.task_text();
        let target = target.map_or_else(|| self.inbox.clone(), str::to_owned);
        let target = target.as_str();
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.close_palette(window, cx);
            return;
        };
        if let Some(index) = self.dirty_tab(target, cx)
            && !self.try_save_tab(index, cx)
        {
            self.capture_message = Some(self.capture_save_failure(index));
            cx.notify();
            return;
        }
        let exists = app_core::fs::is_file(vault.root().join(target));
        let existing = if exists {
            match vault.read_note(target) {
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
        let Some(text) = app_core::task::append_capture(&existing, &title) else {
            self.close_palette(window, cx);
            return;
        };
        // Like save: refuse when the file changed between the append and the write.
        // A missing target is created instead, so a file that appeared meanwhile wins.
        if exists
            && !vault
                .read_note(target)
                .is_ok_and(|latest| latest.text == existing)
        {
            self.capture_message = Some(STALE_CAPTURE.to_owned());
            cx.notify();
            return;
        }
        let written = if exists {
            vault.write_note(target, &text)
        } else if let Err(message) = super::commands::create_parents(&vault, target) {
            self.capture_message = Some(message);
            cx.notify();
            return;
        } else {
            vault.create_note(target, &text)
        };
        match written {
            Ok(hash) => {
                let mut inserted = false;
                if let Some(view) = &mut self.vault
                    && !view.notes.iter().any(|note| note == target)
                {
                    let index = view.notes.partition_point(|note| note.as_str() < target);
                    if let Some(selected) = view
                        .selected
                        .as_mut()
                        .filter(|selected| index <= **selected)
                    {
                        *selected += 1;
                    }
                    view.notes.insert(index, target.to_owned());
                    inserted = true;
                }
                if inserted {
                    self.rebuild_tree();
                }
                let content = NoteContent { text, hash };
                self.apply_tab_text(target, content, window, cx);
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

    /// A time or range makes an event, anchored to the hub's folder or the active note and
    /// written through the calendar form's own create path.
    fn capture_event(
        &mut self,
        capture: &app_core::capture::Capture,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if capture.time.is_none() || capture.due.is_none() {
            return;
        }
        let anchor = self.selected_project().map(str::to_owned).or_else(|| {
            let tab = self.tabs.get(self.selected?)?;
            Some(tab.as_note()?.path.clone())
        });
        let written = self.store_capture_event(capture, anchor.as_deref());
        match written {
            Ok(()) => {
                self.capture_message = None;
                self.close_palette(window, cx);
                self.load_calendar(window, cx);
                self.refresh_tasks_if_visible(window, cx);
            }
            Err(message) => {
                self.capture_message = Some(message);
                cx.notify();
            }
        }
    }

    /// Write a capture's event, one-off or weekly, linked to `anchor` when the vault lists it.
    pub(super) fn store_capture_event(
        &self,
        capture: &app_core::capture::Capture,
        anchor: Option<&str>,
    ) -> Result<(), String> {
        let (Some(time), Some(date)) = (&capture.time, capture.due) else {
            return Err("An event needs a time.".to_owned());
        };
        let fields = EventFields {
            summary: capture.title.clone(),
            date,
            time: Some(time.start),
            end: time.end_or_hour(),
            // An anchor the vault does not list stays unlinked rather than failing.
            link: anchor.and_then(|anchor| self.event_link(anchor).ok().flatten()),
            categories: Vec::new(),
            location: None,
            description: None,
        };
        let uid = calendar::new_event_uid();
        match &capture.repeat {
            Some(repeat) => {
                CalendarFile::from_weekly_event(&uid, &fields, &repeat.days, repeat.until)
                    .map_err(|error| error.to_string())
                    .and_then(|file| self.store_new_event(&uid, &file))
            }
            None => self.create_event(&uid, &fields),
        }
    }

    pub(super) fn refresh_tasks_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tasks_selected() || self.calendar_selected() || self.home_selected() {
            self.load_tasks(window, cx);
            return;
        }
        if self.hub_surface() {
            self.load_projects(window, cx);
        }
    }
}

/// Where a capture goes and, when it was sent away from the note you are in, why.
pub(super) struct CaptureRoute {
    pub(super) target: String,
    pub(super) hint: Option<String>,
}

/// The nearest folder above `note` that is a repository (holds `.git`), if any. The
/// vault root is not a candidate: a vault kept in git would otherwise leave nowhere
/// to capture.
pub(super) fn repo_folder(root: &Path, note: &str) -> Option<String> {
    let mut folder = note.rsplit_once('/').map(|(parent, _)| parent)?;
    loop {
        if app_core::fs::path_exists(root.join(folder).join(".git")) {
            return Some(folder.to_owned());
        }
        folder = folder.rsplit_once('/').map(|(parent, _)| parent)?;
    }
}

/// A note's display name: its file name without `.md`.
pub(super) fn note_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".md").unwrap_or(name)
}

/// The line under the capture prompt: the kind and what the parse took.
pub(super) fn capture_preview(input: &str, today: jiff::civil::Date) -> Option<String> {
    if input.trim().is_empty() {
        return None;
    }
    let capture = app_core::capture::parse(input, today);
    let mut parts = vec![
        if capture.time.is_some() {
            "Event"
        } else {
            "Task"
        }
        .to_owned(),
    ];
    if let Some(due) = capture.due {
        let mut date = date_picker::picker_date(due, today);
        if let Some(time) = &capture.time {
            date.push_str(&format!(" {}", time.start.strftime("%H:%M")));
            if let Some(end) = time.end_or_hour() {
                date.push_str(&format!("–{}", end.strftime("%H:%M")));
            }
        }
        parts.push(date);
    }
    if let Some(repeat) = &capture.repeat {
        let days: Vec<String> = repeat
            .days
            .iter()
            .map(|day| format!("{day:?}").chars().take(3).collect())
            .collect();
        let mut text = format!("weekly {}", days.join(", "));
        if let Some(until) = repeat.until {
            text.push_str(&format!(
                " until {}",
                date_picker::picker_date(until, today)
            ));
        }
        parts.push(text);
    }
    // A priority is a task mark; an event would not store it, so the preview must not
    // promise one.
    if let Some(priority) = capture.priority.filter(|_| capture.time.is_none()) {
        parts.push(priority.as_str().to_owned());
    }
    Some(parts.join(" - "))
}

/// Any task write waits for a background toggle, which rewrites the whole note.
const TOGGLE_BUSY: &str = "Saving the last toggle… try again in a moment.";

/// Why a background toggle did not write.
enum ToggleError {
    /// The task is gone or moved since the index row was read.
    Stale,
    Io(String),
}

/// Flip one task's checkbox in the note on disk; only the state byte changes.
fn toggle_on_disk(vault: &Vault, record: &TaskRecord) -> Result<NoteContent, ToggleError> {
    let disk = vault
        .read_note(&record.path)
        .map_err(|error| ToggleError::Io(error.to_string()))?;
    let task = app_core::task::parse_note(&disk.text)
        .into_iter()
        .find(|task| task.range.start == record.start && task.title == record.title)
        .ok_or(ToggleError::Stale)?;
    let status = if task.status == TaskStatus::Todo {
        TaskStatus::Done
    } else {
        TaskStatus::Todo
    };
    let text = task
        .set_status(&disk.text, status)
        .ok_or(ToggleError::Stale)?;
    let hash = vault
        .write_note(&record.path, &text)
        .map_err(|error| ToggleError::Io(error.to_string()))?;
    Ok(NoteContent { text, hash })
}
