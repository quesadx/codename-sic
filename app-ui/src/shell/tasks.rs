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
        if self.pane == SidebarPane::Projects && self.selected_project().is_some() {
            return self
                .project_task_indices()
                .contains(&self.task_selected)
                .then_some(self.task_selected);
        }
        None
    }

    /// `d`: open the one-line due-date prompt for a task.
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
        let prefill = task
            .due
            .clone()
            .unwrap_or_else(|| jiff::ZonedDateTime::now().date().to_string());
        self.due_prompt = Some(DuePrompt {
            path: task.path.clone(),
            start: task.start,
            title: task.title.clone(),
        });
        self.due_message = None;
        self.open_entry_prompt(PaletteMode::DueDate, None, Some(prefill), window, cx);
        if self.palette.is_none() {
            self.due_prompt = None;
        }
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
        let prompt = DuePrompt {
            path: task.path.clone(),
            start: task.start,
            title: task.title.clone(),
        };
        self.write_task_due(&prompt, None, window, cx);
    }

    /// Enter in the due-date prompt: rewrite only that task's `📅` token.
    pub(super) fn confirm_due(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(prompt) = self.due_prompt.clone() else {
            self.close_palette(window, cx);
            return;
        };
        let Ok(date) = value.trim().parse::<jiff::civil::Date>() else {
            self.due_message = Some(DUE_FORMAT.to_owned());
            cx.notify();
            return;
        };
        self.write_task_due(&prompt, Some(date), window, cx);
    }

    fn write_task_due(
        &mut self,
        prompt: &DuePrompt,
        due: Option<jiff::civil::Date>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let in_prompt = self
            .palette
            .as_ref()
            .is_some_and(|palette| palette.mode == PaletteMode::DueDate);
        if self.dirty_tab(&prompt.path, cx).is_some() {
            self.refuse_due(UNSAVED_DUE.to_owned(), in_prompt, cx);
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
        let task = app_core::task::parse(&disk.text)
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
            self.due_message = None;
            self.task_message = None;
            self.close_palette(window, cx);
            return;
        }
        match vault.write_note(&prompt.path, &text) {
            Ok(hash) => {
                self.due_message = None;
                self.task_message = None;
                let content = NoteContent { text, hash };
                self.apply_tab_text(&prompt.path, content, window, cx);
                self.close_palette(window, cx);
                self.refresh_tasks_if_visible(window, cx);
            }
            Err(error) => self.refuse_due(error.to_string(), in_prompt, cx),
        }
        cx.notify();
    }

    fn refuse_due(&mut self, message: String, in_prompt: bool, cx: &mut Context<Self>) {
        if in_prompt {
            self.due_message = Some(message);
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
        } else if self.pane == SidebarPane::Projects && self.selected_project().is_some() {
            self.project_task_indices()
        } else {
            return;
        };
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
    pub(super) fn open_task(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(index).map(|task| task.path.clone()),
            _ => None,
        }) else {
            return;
        };
        // A clicked row is the selection when the user comes back to the pane.
        self.task_selected = index;
        self.open_vault_note(&path, window, cx);
    }

    /// Space: flip the selected task's checkbox in its source note.
    ///
    /// Only the state byte is rewritten; the rest of the note stays byte-identical.
    // shortcut: the read, rewrite and write run on the UI thread; move them to the
    // background executor when notes grow large.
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

    /// Where ctrl-n captures: the open project, the active note's project, or the
    /// vault Inbox. The prompt names this path.
    pub(super) fn capture_target(&self) -> String {
        if let Some(path) = self.project_marker() {
            return project_capture_path(path);
        }
        if let Some(path) = self.active_tab().map(|tab| tab.path.clone())
            && let Some(target) = self.note_capture_target(&path)
        {
            return target;
        }
        self.inbox.clone()
    }

    /// The nearest project folder's inbox for a note.
    ///
    /// The Projects pane may not have run yet; the marker file is the source of
    /// truth and one capture action can afford a few stats.
    fn note_capture_target(&self, path: &str) -> Option<String> {
        let view = self.vault.as_ref()?;
        let root = view.vault.root();
        let mut folder = path
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("");
        loop {
            if root.join(folder).join(app_projects::MARKER).is_file() {
                return Some(join_path(Some(folder), PROJECT_INBOX));
            }
            if folder.is_empty() {
                break;
            }
            folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
        None
    }

    /// Enter in the capture prompt: append one task to the target note, or the
    /// vault's Inbox when the prompt has no target.
    ///
    /// The prompt stays open with its title on failure, so the user can retry.
    pub(super) fn capture_task(
        &mut self,
        title: &str,
        target: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if title.trim().is_empty() {
            self.close_palette(window, cx);
            return;
        }
        let target = target.map_or_else(|| self.inbox.clone(), str::to_owned);
        let target = target.as_str();
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.close_palette(window, cx);
            return;
        };
        if self.dirty_tab(target, cx).is_some() {
            self.capture_message = Some(UNSAVED_CAPTURE.to_owned());
            cx.notify();
            return;
        }
        let exists = vault.root().join(target).is_file();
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
        let Some(text) = app_core::task::append_capture(&existing, title) else {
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

    pub(super) fn refresh_tasks_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tasks_selected() {
            self.load_tasks(window, cx);
            return;
        }
        match self.pane {
            SidebarPane::Calendar => self.load_tasks(window, cx),
            SidebarPane::Projects => self.load_projects(window, cx),
            SidebarPane::Notes | SidebarPane::Links | SidebarPane::Garden => {}
        }
    }
}

/// The capture note for an open project marker: its folder's `Inbox.md`.
fn project_capture_path(path: &str) -> String {
    let folder = app_projects::marker_folder(path).unwrap_or("");
    join_path(Some(folder), PROJECT_INBOX)
}
