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
        match self.pane {
            SidebarPane::Notes
            | SidebarPane::Agenda
            | SidebarPane::Calendar
            | SidebarPane::Projects
            | SidebarPane::Links => self.show_tasks(window, cx),
            SidebarPane::Tasks => self.show_notes(window, cx),
        }
    }

    /// ctrl-g: toggle the agenda, which groups open tasks by due date.
    pub(super) fn toggle_agenda(
        &mut self,
        _: &ToggleAgenda,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            return;
        }
        match self.pane {
            SidebarPane::Agenda => self.show_notes(window, cx),
            SidebarPane::Notes
            | SidebarPane::Tasks
            | SidebarPane::Calendar
            | SidebarPane::Projects
            | SidebarPane::Links => self.show_agenda(window, cx),
        }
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
            // The lists are virtualised; a selection moved past the viewport
            // would otherwise be invisible and Enter would open an unseen row.
            match self.pane {
                SidebarPane::Tasks => {
                    if let Some(row) = self.task_row_of(next) {
                        self.task_scroll
                            .scroll_to_item(row, ScrollStrategy::Nearest);
                    }
                }
                SidebarPane::Agenda => {
                    if let Some(row) = self.agenda_row(next) {
                        self.agenda_scroll
                            .scroll_to_item(row, ScrollStrategy::Nearest);
                    }
                }
                _ => {}
            }
            cx.notify();
        }
    }

    /// Flat row index of a task in the Tasks pane's project headers.
    fn task_row_of(&self, task: usize) -> Option<usize> {
        if self.task_groups.is_empty() {
            return Some(task);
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

    /// The task a pane action targets: the Tasks/Agenda selection or the project page's.
    pub(super) fn task_action_index(&self) -> Option<usize> {
        match self.pane {
            SidebarPane::Tasks | SidebarPane::Agenda => match &self.tasks {
                TaskList::Loaded(tasks) if tasks.get(self.task_selected).is_some() => {
                    Some(self.task_selected)
                }
                _ => None,
            },
            SidebarPane::Projects if self.showing_view && self.project_open.is_some() => self
                .project_task_indices()
                .contains(&self.project_task_selected)
                .then_some(self.project_task_selected),
            _ => None,
        }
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

    /// Flat row index of a task in the agenda's interleaved group headers.
    fn agenda_row(&self, task: usize) -> Option<usize> {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return None;
        };
        let mut row = 0;
        for group in agenda_groups(tasks, jiff::ZonedDateTime::now().date()) {
            row += 1;
            if let Some(offset) = group.tasks.iter().position(|&index| index == task) {
                return Some(row + offset);
            }
            row += group.tasks.len();
        }
        None
    }

    /// Task indices visible in the current pane. The agenda hides closed tasks.
    pub(super) fn visible_task_indices(&self) -> Vec<usize> {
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
    pub(super) fn clamp_task_selection(&mut self) {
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
    pub(super) fn open_task(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(index).map(|task| task.path.clone()),
            _ => None,
        }) else {
            return;
        };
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
        if let Some(path) = self.project_open.as_deref() {
            return project_capture_path(path);
        }
        if let Some(path) = self.active_tab().map(|tab| tab.path.clone())
            && let Some(target) = self.note_capture_target(&path)
        {
            return target;
        }
        CAPTURE_NOTE.to_owned()
    }

    /// A note's project inbox, or the note itself for a legacy project.
    fn note_capture_target(&self, path: &str) -> Option<String> {
        if let ProjectState::Loaded(projects) = &self.projects {
            for index in 0..projects.len() {
                let Some(project) = projects.get(index) else {
                    continue;
                };
                if project.is_legacy() && project.path() == path {
                    return Some(path.to_owned());
                }
                if let Some(folder) = project.folder()
                    && in_entry(path, folder)
                {
                    return Some(join_path(Some(folder), CAPTURE_NOTE));
                }
            }
        }
        // The Projects pane may not have run yet; the marker file is the source of
        // truth and one capture action can afford a few stats.
        let view = self.vault.as_ref()?;
        let root = view.vault.root();
        let mut folder = path
            .rsplit_once('/')
            .map(|(parent, _)| parent)
            .unwrap_or("");
        loop {
            if root.join(folder).join(app_projects::MARKER).is_file() {
                return Some(join_path(Some(folder), CAPTURE_NOTE));
            }
            if folder.is_empty() {
                break;
            }
            folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
        let note = view.vault.read_note(path).ok()?;
        app_projects::parse(path, &note.text)
            .ok()
            .flatten()
            .map(|_| path.to_owned())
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
        let target = target.unwrap_or(CAPTURE_NOTE);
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
        match self.pane {
            SidebarPane::Tasks | SidebarPane::Agenda => self.load_tasks(window, cx),
            SidebarPane::Projects => self.load_projects(window, cx),
            SidebarPane::Notes | SidebarPane::Calendar | SidebarPane::Links => {}
        }
    }
}

/// The capture note for an open project: its `Inbox.md`, or a legacy note itself.
fn project_capture_path(path: &str) -> String {
    if path == app_projects::MARKER || path.ends_with(&format!("/{}", app_projects::MARKER)) {
        let folder = path
            .strip_suffix(&format!("/{}", app_projects::MARKER))
            .unwrap_or("");
        return join_path(Some(folder), CAPTURE_NOTE);
    }
    path.to_owned()
}
