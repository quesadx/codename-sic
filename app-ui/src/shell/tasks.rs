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
                SidebarPane::Tasks => self
                    .task_scroll
                    .scroll_to_item(next, ScrollStrategy::Nearest),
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

    /// Enter in the capture prompt: append one task to the vault's Inbox note.
    ///
    /// The prompt stays open with its title on failure, so the user can retry.
    pub(super) fn capture_task(
        &mut self,
        title: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
                let mut inserted = false;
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
                    inserted = true;
                }
                if inserted {
                    self.rebuild_tree();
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

    pub(super) fn refresh_tasks_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.pane {
            SidebarPane::Tasks | SidebarPane::Agenda => self.load_tasks(window, cx),
            SidebarPane::Projects => {
                self.load_projects(window, cx);
                self.load_tasks(window, cx);
            }
            SidebarPane::Notes | SidebarPane::Calendar | SidebarPane::Links => {}
        }
    }
}
