//! The bottom status bar.

use super::*;

impl Shell {
    pub(super) fn status_bar(&self, cx: &App) -> impl IntoElement {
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
        if let Some(zoom) = zoom {
            bar = bar.right(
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
