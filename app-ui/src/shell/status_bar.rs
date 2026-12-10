//! The bottom status bar.

use super::*;

impl Shell {
    pub(super) fn status_bar(&self, cx: &App) -> impl IntoElement {
        // Each count already names its pane; repeating the pane label here would
        // say "Notes · 9 notes". The sidebar toolbar marks the active pane.
        let mut cells = if self.pane == SidebarPane::Calendar {
            let today = jiff::ZonedDateTime::now().date();
            let mut cells = Vec::new();
            match self.calendar.as_ref().map(|view| &view.data) {
                Some(CalendarLoad::Loaded(data)) => {
                    cells.push(count_label(data.items.len(), "event"))
                }
                _ => cells.push("Calendar".to_owned()),
            }
            if let Some(view) = &self.calendar {
                cells.push(calendar_view::day_label(view.anchor, today));
            }
            cells
        } else {
            match &self.vault {
                Some(vault) => match self.pane {
                    SidebarPane::Notes => {
                        let mut cells = vec![note_count(vault.notes.len())];
                        if let Some(NoteView {
                            body: NoteBody::Loaded { editor, .. },
                            words,
                            ..
                        }) = self.active_tab()
                        {
                            // Both counts are O(1): the word cache is maintained from
                            // the editor's edit batches, chars from the rope.
                            cells.push(count_label(words.count(), "word"));
                            cells.push(count_label(editor.read(cx).text().len_chars(), "char"));
                        }
                        cells
                    }
                    SidebarPane::Tasks => vec![match &self.tasks {
                        TaskList::Loaded(tasks) => count_label(
                            tasks
                                .iter()
                                .filter(|task| task.status == TaskStatus::Todo.as_str())
                                .count(),
                            "open task",
                        ),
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
                    SidebarPane::Calendar => Vec::new(),
                    SidebarPane::Projects if self.project_open.is_some() => {
                        match self.open_project_ref() {
                            Some(project) => {
                                let mut facts =
                                    vec![count_label(self.project_task_indices().len(), "task")];
                                if !project.is_legacy() {
                                    let notes = project
                                        .notes()
                                        .iter()
                                        .filter(|path| path.as_str() != project.path())
                                        .count();
                                    facts.push(count_label(notes, "note"));
                                }
                                facts
                            }
                            None => vec![self.pane.label().to_owned()],
                        }
                    }
                    SidebarPane::Projects => vec![match &self.projects {
                        ProjectState::Loaded(projects) => count_label(projects.len(), "project"),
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
        // `refresh_word_counts` settles each tab's `dirty` at frame start, so
        // this scan does not repeat a rope compare per dirty tab.
        let dirty_tabs = self.tabs.iter().filter(|tab| tab.dirty).count();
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
                .h(rems(1.625))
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
        // The caret cell mirrors the editor's own position, like an editor's
        // status line; it is absent while a dashboard or preview owns the pane.
        let caret = self.caret_position(cx);
        let mut right: Vec<AnyElement> = Vec::new();
        if let Some((line, column)) = caret {
            right.push(
                div()
                    .id("status-caret")
                    .aria_label(format!("Line {line}, column {column}"))
                    .test_support()
                    .h(rems(1.625))
                    .flex()
                    .items_center()
                    .px_3()
                    .border_l_1()
                    .border_color(border)
                    .child(format!("Ln {line}, Col {column}"))
                    .into_any_element(),
            );
        }
        if let Some(zoom) = zoom {
            right.push(
                div()
                    .id("status-zoom")
                    .aria_label(zoom.clone())
                    .test_support()
                    .h(rems(1.625))
                    .flex()
                    .items_center()
                    .px_3()
                    .border_l_1()
                    .border_color(border)
                    .child(zoom)
                    .into_any_element(),
            );
        }
        if !right.is_empty() {
            bar = bar.right(div().flex().h(rems(1.625)).items_center().children(right));
        }
        div()
            .id("status")
            .role(Role::Status)
            .test_support()
            .child(bar)
    }

    /// One-based line and column at the active editor's caret, when visible.
    fn caret_position(&self, cx: &App) -> Option<(usize, usize)> {
        if self.is_dashboard_open() {
            return None;
        }
        let note = self.active_tab()?;
        if note.preview {
            return None;
        }
        let NoteBody::Loaded { editor, .. } = &note.body else {
            return None;
        };
        let state = editor.read(cx);
        let position = state.cursor_position();
        // `cursor_position` counts chars in the line, matching the old prefix scan.
        Some((position.line as usize + 1, position.character as usize + 1))
    }
}
