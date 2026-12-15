//! The Tasks tab (D-0047): filters, a project chip, the group-by toggle and the list
//! of tasks as shared item rows.

use super::*;

use gpui_kit::component::menu::DropdownMenu;

/// One row of the list: a project header or a task. The virtual list needs every
/// row's height before it can lay the view out.
enum TaskRow {
    Group { id: String, label: String },
    Task { index: usize, stacked: bool },
}

/// The filters in strip order, with the element id and label each button carries.
const FILTERS: [(TaskFilter, &str, &str); 5] = [
    (TaskFilter::Today, "task-filter-today", "Today"),
    (TaskFilter::Upcoming, "task-filter-upcoming", "Upcoming"),
    (TaskFilter::Overdue, "task-filter-overdue", "Overdue"),
    (TaskFilter::NoDate, "task-filter-no-date", "No date"),
    (TaskFilter::Done, "task-filter-done", "Done"),
];

/// What an empty list says for a filter.
fn empty_label(filter: TaskFilter) -> &'static str {
    match filter {
        TaskFilter::Today => "Nothing due today",
        TaskFilter::Upcoming => "Nothing upcoming",
        TaskFilter::Overdue => "Nothing overdue",
        TaskFilter::NoDate => "Every open task has a date",
        TaskFilter::Done => "Nothing done or cancelled",
    }
}

impl Shell {
    /// The project a task belongs to, for its row.
    pub(super) fn task_project_title(&self, index: usize) -> Option<&str> {
        let ProjectState::Loaded(projects) = &self.projects else {
            return None;
        };
        let slot = self.task_owners.get(index).copied().flatten()?;
        projects.get(slot).map(|project| project.title.as_str())
    }

    /// The width in rems the main area has: the window less the rail and any sidebar.
    pub(super) fn main_measure(&self, window: &Window) -> f32 {
        let rem = f32::from(window.rem_size());
        let mut width = f32::from(window.viewport_size().width) / rem - scale::BAR;
        if self.layout.sidebar {
            width -= self.sidebar_width;
        }
        width
    }

    /// One task as a shared item row.
    pub(super) fn task_item_row(
        &self,
        index: usize,
        stacked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.task_item_row_with(index, stacked, None, cx)
    }

    /// A task row with an action at its trailing edge, such as Home's date button.
    pub(super) fn task_item_row_with(
        &self,
        index: usize,
        stacked: bool,
        trailing: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return div().into_any_element();
        };
        let Some(task) = tasks.get(index) else {
            return div().into_any_element();
        };
        let today = today();
        let spec = ItemRow {
            id: format!("task-{index}"),
            marker: task_marker(&task.status).to_owned(),
            marker_id: format!("task-toggle-{index}"),
            toggles: true,
            trailing,
            title: task.title.clone(),
            context: task_context_text(task, self.task_project_title(index), &self.inbox),
            date: task_date_text(task, &today),
            closed: task.status != TaskStatus::Todo.as_str(),
            // Home has no row keys, so no row there is the selection.
            selected: self.task_selected == index && !self.home_selected(),
            stacked,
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

    /// The Tasks tab body.
    pub(super) fn tasks_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let background = theme.background;
        let by_project = self.task_grouping == TaskGrouping::Project;

        let mut filters = div()
            .flex()
            .items_center()
            .gap_1()
            .h(rems(scale::BAR))
            .flex_shrink_0();
        for (filter, id, label) in FILTERS {
            filters = filters.child(text_button(
                id,
                label,
                self.task_filter == filter,
                cx,
                move |this, _, cx| this.set_task_filter(filter, cx),
            ));
        }
        let options = div()
            .flex()
            .items_center()
            .gap_1()
            .h(rems(scale::BAR))
            .flex_shrink_0()
            .child(self.project_chip(cx))
            .child(text_button(
                "task-group-project",
                "By project",
                by_project,
                cx,
                move |this, _, cx| {
                    let next = if this.task_grouping == TaskGrouping::Project {
                        TaskGrouping::Flat
                    } else {
                        TaskGrouping::Project
                    };
                    this.set_task_grouping(next, cx);
                },
            ));
        let header = div()
            .id("task-toolbar")
            .test_support()
            .flex()
            .flex_wrap()
            // The same 32px header every view carries, on the content fill that joins
            // the active tab.
            .min_h(rems(scale::BAR))
            .px_3()
            .flex_shrink_0()
            .bg(background)
            .border_b_1()
            .border_color(border)
            .child(filters)
            .child(divider(cx))
            .child(options)
            // The create action sits at the trailing edge, as New event and New
            // project do in their headers.
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(rems(scale::BAR))
                    .flex_shrink_0()
                    .child(
                        // One prompt takes tasks and events, so the label names neither.
                        Button::new("task-capture")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Plus))
                            .label("Capture")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.quick_capture(&QuickCapture, window, cx);
                            })),
                    ),
            );

        let body = match &self.tasks {
            TaskList::Loading => {
                centered_message("tasks-loading", "Loading tasks…".to_owned(), muted)
                    .into_any_element()
            }
            TaskList::Error(error) => {
                view_error("task-error", error.clone(), cx, |this, window, cx| {
                    this.load_tasks(window, cx);
                })
            }
            TaskList::Loaded(tasks) if self.task_visible.is_empty() => {
                let (label, hint) = if tasks.is_empty() {
                    ("No tasks", "Capture a task or write - [ ] in a note.")
                } else if self.tasks_view().is_some_and(|view| view.project.is_some()) {
                    (
                        empty_label(self.task_filter),
                        "Try another filter or project.",
                    )
                } else {
                    (empty_label(self.task_filter), "Try another filter.")
                };
                // A vault with no tasks offers the capture prompt; a filter that happens
                // to be empty only says so, because the filters are in the header.
                let actions = if tasks.is_empty() {
                    vec![
                        Button::new("tasks-empty-capture")
                            .label("Capture")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.quick_capture(&QuickCapture, window, cx);
                            }))
                            .into_any_element(),
                    ]
                } else {
                    Vec::new()
                };
                centered_hint_message(
                    "tasks-empty",
                    label.to_owned(),
                    hint.to_owned(),
                    cx,
                    actions,
                )
                .into_any_element()
            }
            TaskList::Loaded(tasks) => {
                let today = today();
                let width = self.main_measure(window);
                let base = BASE_FONT_SIZE * self.zoom;
                // A project header is taller than a row: 8px padding around the 12px
                // line box, rounded to the size scale.
                let header_height = px(base * scale::X7);
                let task_row = |index: usize| -> Option<(TaskRow, Size<Pixels>)> {
                    let task = tasks.get(index)?;
                    let meta = item_row_meta(
                        &task_context_text(task, self.task_project_title(index), &self.inbox),
                        &task_date_text(task, &today),
                    );
                    let stacked = item_row_stacked(&task.title, &meta, width);
                    Some((
                        TaskRow::Task { index, stacked },
                        size(px(0.), px(base * item_row_height(stacked))),
                    ))
                };
                let mut rows = Vec::new();
                let mut sizes = Vec::new();
                if self.task_groups.is_empty() {
                    for &index in &self.task_visible {
                        if let Some((row, height)) = task_row(index) {
                            rows.push(row);
                            sizes.push(height);
                        }
                    }
                } else {
                    for group in &self.task_groups {
                        // The header names its project and counts what is listed.
                        rows.push(TaskRow::Group {
                            id: format!("task-group-{}", group.id),
                            label: format!(
                                "{} - {}",
                                group.label,
                                count_label(group.tasks.len(), "task")
                            ),
                        });
                        sizes.push(size(px(0.), header_height));
                        for &index in &group.tasks {
                            if let Some((row, height)) = task_row(index) {
                                rows.push(row);
                                sizes.push(height);
                            }
                        }
                    }
                }
                let rows = Rc::new(rows);
                let list_rows = rows.clone();
                let list = div()
                    .id("task-list")
                    .map(|list| {
                        motion::smooth_wheel(list, &self.task_scroll, self.layout.smooth_scroll)
                    })
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        v_virtual_list(
                            cx.entity(),
                            "task-rows",
                            Rc::new(sizes),
                            move |shell, range, _, cx| {
                                let mut children = Vec::with_capacity(range.len());
                                for at in range {
                                    match list_rows.get(at) {
                                        Some(TaskRow::Group { id, label }) => {
                                            children.push(
                                                div()
                                                    .id(id.clone())
                                                    .test_support()
                                                    .aria_label(label.clone())
                                                    .flex()
                                                    .items_center()
                                                    .px_3()
                                                    .py_1()
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .truncate()
                                                            .text_xs()
                                                            .text_color(muted)
                                                            .child(label.clone()),
                                                    )
                                                    .into_any_element(),
                                            );
                                        }
                                        Some(TaskRow::Task { index, stacked }) => {
                                            children
                                                .push(shell.task_item_row(*index, *stacked, cx));
                                        }
                                        None => {}
                                    }
                                }
                                children
                            },
                        )
                        .track_scroll(&self.task_scroll)
                        .flex_1()
                        .min_h_0(),
                    );
                list.into_any_element()
            }
        };

        div()
            .id("tasks-view")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            // A refusal belongs to the view, not to one list state: a refresh that
            // empties the filter must not hide why it happened.
            .when_some(self.task_message.clone(), |view, message| {
                view.child(
                    div()
                        .id("task-message")
                        .test_support()
                        .aria_label(message.clone())
                        .px_3()
                        .py_1()
                        .text_xs()
                        .text_color(danger)
                        .child(message),
                )
            })
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .into_any_element()
    }

    /// The project chip: a menu of the loaded projects that narrows the list to one.
    /// The projects come from the one project lookup the rows and the groups use.
    fn project_chip(&self, cx: &mut Context<Self>) -> AnyElement {
        let shell = cx.entity().downgrade();
        let current = self.tasks_view().and_then(|view| view.project.clone());
        let entries: Vec<(String, String)> = match &self.projects {
            ProjectState::Loaded(projects) => (0..projects.len())
                .filter_map(|slot| {
                    let project = projects.get(slot)?;
                    let label = match projects.row_path(slot) {
                        Some(folder) => format!("{} ({folder})", project.title),
                        None => project.title.clone(),
                    };
                    Some((project.folder.clone(), label))
                })
                .collect(),
            _ => Vec::new(),
        };
        let title = current.as_ref().and_then(|path| {
            entries
                .iter()
                .find(|(entry, _)| entry == path)
                .map(|(_, label)| label.clone())
        });
        let label = title.clone().unwrap_or_else(|| "All projects".to_owned());
        let accessible = format!(
            "Filter by project, current {}",
            title.as_deref().unwrap_or("All projects")
        );
        Button::new("task-project-chip")
            .ghost()
            .small()
            .label(label)
            .accessibility_label(accessible)
            .tooltip("Filter by project")
            .dropdown_menu(move |menu, _, _| {
                let all = shell.clone();
                let mut menu = menu.item(
                    PopupMenuItem::new("All projects")
                        .checked(current.is_none())
                        .on_click(move |_, _, cx| {
                            let _ = all.update(cx, |this, cx| this.set_task_project(None, cx));
                        }),
                );
                for (path, label) in &entries {
                    let item = shell.clone();
                    let value = path.clone();
                    let selected = current.as_deref() == Some(path.as_str());
                    menu = menu.item(
                        PopupMenuItem::new(label.clone())
                            .checked(selected)
                            .on_click(move |_, _, cx| {
                                let value = value.clone();
                                let _ = item
                                    .update(cx, |this, cx| this.set_task_project(Some(value), cx));
                            }),
                    );
                }
                menu
            })
            .into_any_element()
    }

    /// A key on the Tasks tab: move, toggle, open, set or clear a due date, leave.
    pub(super) fn tasks_key(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let listed = self.listed_task();
        match key {
            "escape" => self.leave_tasks(window, cx),
            "space" => {
                if let Some(index) = listed {
                    self.toggle_task(index, window, cx);
                }
            }
            "enter" => {
                if let Some(index) = listed {
                    self.open_task(index, window, cx);
                }
            }
            key if key.eq_ignore_ascii_case("d") => {
                if let Some(index) = listed {
                    if shift {
                        self.clear_task_due(index, window, cx);
                    } else {
                        self.open_due_prompt(index, window, cx);
                    }
                }
            }
            key => self.move_task_selection(key, cx),
        }
    }
}
