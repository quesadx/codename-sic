//! The bottom status bar.

use super::*;

impl Shell {
    pub(super) fn status_bar(&self, cx: &App) -> impl IntoElement {
        // Each count already names its pane; repeating the pane label here would
        // say "Notes - 9 notes". The sidebar toolbar marks the active pane.
        let mut cells = if let Some(cells) = self.garden_status() {
            cells
        } else if self.pane == SidebarPane::Calendar {
            let today = jiff::ZonedDateTime::now().date();
            let mut cells = Vec::new();
            match &self.calendar_data {
                CalendarLoad::Loaded(data) => cells.push(count_label(data.items.len(), "event")),
                _ => cells.push("Calendar".to_owned()),
            }
            if let Some(view) = self.calendar_view() {
                cells.push(calendar_view::day_label(view.anchor, today));
            }
            cells
        } else {
            match &self.vault {
                Some(vault) => match self.pane {
                    SidebarPane::Notes => {
                        let mut cells = vec![note_count(vault.notes.len())];
                        if let Some(NoteView { words, .. }) = self.active_tab() {
                            // Both counts come from the one tab cache, so the word
                            // and char cells cannot disagree in a frame.
                            cells.push(count_label(words.count(), "word"));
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
                    SidebarPane::Calendar => Vec::new(),
                    SidebarPane::Garden => Vec::new(),
                    SidebarPane::Projects if self.project_marker().is_some() => {
                        match self.open_project_ref() {
                            Some(_) => {
                                let mut facts = vec![count_label(
                                    self.project_task_indices().len(),
                                    "open task",
                                )];
                                let closed = self.project_closed_count();
                                if closed > 0 {
                                    facts.push(count_label(closed, "closed task"));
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
        let dirty_tabs = self.notes().filter(|tab| tab.dirty).count();
        if dirty_tabs == 1 {
            cells.push("unsaved".to_owned());
        } else if dirty_tabs > 1 {
            cells.push(count_label(dirty_tabs, "unsaved tab"));
        }
        let percent = (self.zoom * 100.0).round() as i32;
        let zoom = (percent != 100).then(|| format!("{percent}%"));
        let border = cx.theme().status_bar_border;
        // Each fact is a cell cut by a full-height hairline, so the bar snaps to
        // the same 24px grid as the rows above it. The last cell closes its
        // group, mirroring the right group's leading cut; the window edges stay
        // open.
        let facts = cells.len();
        let mut bar = StatusBar::new().h(rems(scale::ROW)).py_0().px_0().left(
            div()
                .id("status-vault")
                .aria_label(cells.join(" - "))
                .test_support()
                .flex()
                .h(rems(scale::ROW))
                .items_center()
                .children(cells.into_iter().enumerate().map(|(index, cell)| {
                    div()
                        .h_full()
                        .flex()
                        .items_center()
                        .px_3()
                        .when(index > 0, |cell| cell.border_l_1())
                        .when(index + 1 == facts, |cell| cell.border_r_1())
                        .border_color(border)
                        .child(cell)
                })),
        );
        // The char count and the caret cell mirror the live buffer, so they
        // ride in the right group rather than with the vault facts.
        let chars = match (self.pane, self.active_tab()) {
            (
                SidebarPane::Notes,
                Some(NoteView {
                    body: NoteBody::Loaded { .. },
                    words,
                    ..
                }),
            ) => Some(words.chars()),
            _ => None,
        };
        let caret = self.caret_position(cx);
        let mut right: Vec<AnyElement> = Vec::new();
        if let Some(chars) = chars {
            right.push(
                div()
                    .id("status-chars")
                    .aria_label(count_label(chars, "char"))
                    .test_support()
                    .h(rems(scale::ROW))
                    .flex()
                    .items_center()
                    .px_3()
                    .border_l_1()
                    .border_color(border)
                    .child(count_label(chars, "char"))
                    .into_any_element(),
            );
        }
        if let Some((line, column)) = caret {
            right.push(
                div()
                    .id("status-caret")
                    .aria_label(format!("Line {line}, column {column}"))
                    .test_support()
                    .h(rems(scale::ROW))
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
                    .h(rems(scale::ROW))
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
            bar = bar.right(
                div()
                    .flex()
                    .h(rems(scale::ROW))
                    .items_center()
                    .children(right),
            );
        }
        div()
            .id("status")
            .role(Role::Status)
            .test_support()
            .child(bar)
    }

    /// One-based line and column at the active editor's caret, when visible.
    fn caret_position(&self, cx: &App) -> Option<(usize, usize)> {
        if self.view_selected() {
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
        let text = state.text();
        let cursor = state.cursor().min(text.len());
        let before = &text[..cursor];
        let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let column = before
            .rsplit('\n')
            .next()
            .map_or(0, |line| line.chars().count())
            + 1;
        Some((line, column))
    }
}
