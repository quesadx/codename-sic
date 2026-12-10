//! Project selection, dashboard state and the project dashboard.

use super::*;

/// Where new project notes go; created on demand.
const PROJECTS_DIR: &str = "Projects";

/// A double-quoted YAML scalar.
fn yaml_quote(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

impl Shell {
    /// Create a project note under `Projects/` and open it.
    pub(super) fn create_project(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = name.trim();
        if !valid_entry_name(name) {
            self.entry_message =
                Some("Use a name without empty or dot-prefixed path segments.".to_owned());
            cx.notify();
            return;
        }
        if let Some(issue) = self.prompt_guard() {
            self.entry_message = Some(issue);
            cx.notify();
            return;
        }
        let file = markdown_file_name(name);
        let title = file.strip_suffix(".md").unwrap_or(&file);
        let relative = join_path(Some(PROJECTS_DIR), &file);
        let body = format!(
            "---\ntype: project\ntitle: \"{}\"\nstatus: active\n---\n\n# {title}\n",
            yaml_quote(title)
        );
        let result = {
            let Some(view) = self.vault.as_mut() else {
                self.close_palette(window, cx);
                return;
            };
            match view.vault.create_folder(PROJECTS_DIR) {
                Ok(()) | Err(VaultError::AlreadyExists(_)) => {
                    match view.vault.create_note(&relative, &body) {
                        Ok(_) => Ok(()),
                        Err(VaultError::AlreadyExists(_)) => {
                            Err(format!("{relative} already exists."))
                        }
                        Err(error) => Err(error.to_string()),
                    }
                }
                Err(error) => Err(error.to_string()),
            }
        };
        match result {
            Ok(()) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                self.reload_tree();
                self.open_note(relative, OpenMode::NewTab, window, cx);
                cx.notify();
            }
            Err(message) => {
                self.entry_message = Some(message);
                cx.notify();
            }
        }
    }

    pub(super) fn toggle_projects(
        &mut self,
        _: &ToggleProjects,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            return;
        }
        if self.showing_view && self.project_open.is_some() {
            self.project_open = None;
            self.show_notes(window, cx);
        } else {
            self.show_projects(window, cx);
        }
    }

    pub(super) fn project_count(&self) -> usize {
        match &self.projects {
            ProjectState::Loaded(list) => list.projects.len(),
            _ => 0,
        }
    }

    pub(super) fn project_at(&self, index: usize) -> Option<&ProjectRecord> {
        match &self.projects {
            ProjectState::Loaded(list) => list.projects.get(index),
            _ => None,
        }
    }

    pub(super) fn open_project_record(&self) -> Option<&ProjectRecord> {
        let path = self.project_open.as_deref()?;
        match &self.projects {
            ProjectState::Loaded(list) => list.projects.iter().find(|record| record.path == path),
            _ => None,
        }
    }

    pub(super) fn clamp_project_state(&mut self) {
        let count = self.project_count();
        if count == 0 {
            self.project_selected = 0;
            self.project_open = None;
        } else {
            self.project_selected = self.project_selected.min(count - 1);
            if self.open_project_record().is_none() {
                self.project_open = None;
            }
        }
        self.clamp_project_task_selection();
    }

    pub(super) fn move_project_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(last) = self.project_count().checked_sub(1) else {
            return;
        };
        let current = self.project_selected;
        let next = match key {
            "up" => current.saturating_sub(1),
            "down" => (current + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        if next != current {
            self.project_selected = next;
            cx.notify();
        }
    }

    /// Task indices belonging to the open project, in `sort_tasks` order.
    pub(super) fn project_task_indices(&self) -> Vec<usize> {
        let Some(record) = self.open_project_record() else {
            return Vec::new();
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return Vec::new();
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| task_belongs(task, record))
            .map(|(index, _)| index)
            .collect()
    }

    pub(super) fn move_project_task_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let visible = self.project_task_indices();
        let Some(&last) = visible.last() else {
            return;
        };
        let current = visible
            .iter()
            .position(|&index| index == self.project_task_selected);
        let next = match key {
            "up" => current.map_or(last, |position| visible[position.saturating_sub(1)]),
            "down" => current.map_or(visible[0], |position| {
                visible[(position + 1).min(visible.len() - 1)]
            }),
            "home" => visible[0],
            "end" => last,
            _ => return,
        };
        if next != self.project_task_selected {
            self.project_task_selected = next;
            cx.notify();
        }
    }

    pub(super) fn clamp_project_task_selection(&mut self) {
        let visible = self.project_task_indices();
        if visible.is_empty() {
            self.project_task_selected = 0;
        } else if !visible.contains(&self.project_task_selected) {
            self.project_task_selected = visible[0];
        }
    }

    /// Enter in the Projects pane: open the selected project's dashboard.
    pub(super) fn open_project(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(record) = self.project_at(index) else {
            return;
        };
        let path = record.path.clone();
        let anchor = milestone_anchor(&record.project);
        let selected = dated_milestone_indices(&record.project)
            .first()
            .copied()
            .unwrap_or(0);
        self.project_selected = index;
        self.project_open = Some(path);
        self.calendar = None;
        self.showing_view = true;
        self.project_milestone_selected = selected;
        self.timeline_anchor = anchor;
        self.clamp_project_task_selection();
        self.load_repos(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn cycle_project_view(&mut self, cx: &mut Context<Self>) {
        self.project_view = match self.project_view {
            ProjectView::List => ProjectView::Board,
            ProjectView::Board => ProjectView::Timeline,
            ProjectView::Timeline => ProjectView::List,
        };
        cx.notify();
    }

    pub(super) fn move_milestone_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(project) = self.open_project_record().map(|record| &record.project) else {
            return;
        };
        let visible = dated_milestone_indices(project);
        let Some(&last) = visible.last() else {
            return;
        };
        let current = visible
            .iter()
            .position(|&index| index == self.project_milestone_selected);
        let next = match key {
            "up" => current.map_or(last, |position| visible[position.saturating_sub(1)]),
            "down" => current.map_or(visible[0], |position| {
                visible[(position + 1).min(visible.len() - 1)]
            }),
            "home" => visible[0],
            "end" => last,
            _ => return,
        };
        if next != self.project_milestone_selected {
            self.project_milestone_selected = next;
            cx.notify();
        }
    }

    pub(super) fn shift_timeline(&mut self, months: i64, cx: &mut Context<Self>) {
        if self.project_view != ProjectView::Timeline {
            return;
        }
        self.timeline_anchor = self
            .timeline_anchor
            .checked_add(jiff::Span::new().months(months))
            .unwrap_or(self.timeline_anchor)
            .first_of_month();
        cx.notify();
    }

    /// `e` in the dashboard: open the project note itself.
    pub(super) fn open_project_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.open_project_record().map(|record| record.path.clone()) else {
            return;
        };
        self.open_vault_note(&path, window, cx);
    }

    /// Enter on a dashboard task: open its source note.
    pub(super) fn open_project_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clamp_project_task_selection();
        // Clamping an empty project to 0 would still hit another project's row,
        // so only a task this project shows may open.
        if !self
            .project_task_indices()
            .contains(&self.project_task_selected)
        {
            return;
        }
        let Some(path) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks
                .get(self.project_task_selected)
                .map(|task| task.path.clone()),
            _ => None,
        }) else {
            return;
        };
        self.open_vault_note(&path, window, cx);
    }

    /// `‹ Projects` in the dashboard header: back to the project list.
    pub(super) fn leave_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_open.take().is_none() {
            return;
        }
        self.showing_view = false;
        self.clear_repos();
        self.pane = SidebarPane::Projects;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// escape in the dashboard: return to the note view.
    pub(super) fn close_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_open.take().is_none() {
            return;
        }
        self.showing_view = false;
        self.clear_repos();
        self.show_notes(window, cx);
    }

    pub(super) fn project_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let foreground = cx.theme().foreground;
        let border = cx.theme().border;
        let sidebar = cx.theme().sidebar;

        let Some(record) = self.open_project_record() else {
            return centered_message("project-missing", "No project open".to_owned(), muted)
                .into_any_element();
        };
        let project = &record.project;
        let mut views = div().flex().items_center().gap_1();
        for (view, id, label) in [
            (ProjectView::List, "project-view-list", "List"),
            (ProjectView::Board, "project-view-board", "Board"),
            (ProjectView::Timeline, "project-view-timeline", "Timeline"),
        ] {
            views = views.child(text_button(
                id,
                label,
                self.project_view == view,
                cx,
                move |this, _, cx| {
                    this.project_view = view;
                    cx.notify();
                },
            ));
        }
        // The header is the dashboard's address: how to leave, whose project it
        // is, and the three shapes of the same data.
        let header = div()
            .id("project-header")
            .test_support()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .min_h(rems(2.125))
            .py_1()
            .px_2()
            .bg(sidebar)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .child(
                        Button::new("project-back")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::ChevronLeft))
                            .label("Projects")
                            .accessibility_label("Back to projects")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.leave_project(window, cx);
                            })),
                    )
                    .child(
                        div()
                            .id("project-title")
                            .test_support()
                            .aria_label(project.title.clone())
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(foreground)
                            .child(project.title.clone()),
                    )
                    .child(
                        div()
                            .id("project-status")
                            .test_support()
                            .aria_label(project.status.clone())
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{} · {}", project.status, record.path)),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_shrink_0()
                    .child(views)
                    .child(
                        Button::new("project-close")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Close))
                            .accessibility_label("Close project")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.close_project(window, cx);
                            })),
                    ),
            );

        let mut children: Vec<AnyElement> = Vec::new();
        if !project.owners.is_empty() {
            let owners = project.owners.join(", ");
            children.push(
                div()
                    .id("project-owners")
                    .test_support()
                    .aria_label(owners.clone())
                    .text_sm()
                    .text_color(foreground)
                    .child(format!("Owners: {owners}"))
                    .into_any_element(),
            );
        }

        match self.project_view {
            ProjectView::List => {
                children.extend(self.milestone_section(project, cx));
                children.extend(self.repo_section(record, project, cx));
                children.extend(self.task_section(cx));
            }
            ProjectView::Board => {
                children.extend(self.milestone_section(project, cx));
                children.extend(self.repo_section(record, project, cx));
                children.push(self.board_section(cx));
            }
            ProjectView::Timeline => {
                children.extend(self.repo_section(record, project, cx));
                children.push(self.timeline_section(project, cx));
                children.extend(self.task_section(cx));
            }
        }

        div()
            .id("project-dashboard")
            .test_support()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    // Per project, so opening another project starts at the top
                    // instead of keeping this one's scroll offset.
                    .id(format!("project-body-{}", record.path))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_3()
                    .overflow_y_scroll()
                    .children(children),
            )
            .into_any_element()
    }

    pub(super) fn milestone_section(&self, project: &Project, cx: &App) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let mut rows = vec![
            div()
                .text_xs()
                .text_color(muted)
                .child("Milestones")
                .into_any_element(),
        ];
        if project.milestones.is_empty() {
            rows.push(
                div()
                    .id("project-no-milestones")
                    .text_xs()
                    .text_color(muted)
                    .child("No milestones")
                    .into_any_element(),
            );
            return rows;
        }
        for (index, milestone) in project.milestones.iter().enumerate() {
            let marker = if milestone.done { "[x]" } else { "[ ]" };
            let due = milestone
                .due
                .map(|due| format!(" · due {due}"))
                .unwrap_or_default();
            let label = format!("{marker} {}{due}", milestone.name);
            rows.push(
                div()
                    .id(format!("project-milestone-{index}"))
                    .test_support()
                    .aria_label(label.clone())
                    .text_sm()
                    .text_color(if milestone.done { muted } else { foreground })
                    .child(label)
                    .into_any_element(),
            );
        }
        rows
    }

    pub(super) fn repo_section(
        &self,
        record: &ProjectRecord,
        project: &Project,
        cx: &App,
    ) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let foreground = theme.foreground;
        let mut rows = vec![
            div()
                .text_xs()
                .text_color(muted)
                .child("Repositories")
                .into_any_element(),
        ];
        if project.repos.is_empty() {
            rows.push(
                div()
                    .id("project-no-repos")
                    .text_xs()
                    .text_color(muted)
                    .child("No repositories")
                    .into_any_element(),
            );
            return rows;
        }
        let loaded = match &self.repo_load {
            RepoLoad::Loaded(views)
                if self.repo_project.as_deref() == Some(record.path.as_str()) =>
            {
                Some(views.as_slice())
            }
            _ => None,
        };
        for (index, declared) in project.repos.iter().enumerate() {
            let view =
                loaded.and_then(|views| views.iter().find(|view| &view.declared == declared));
            let mut row = div()
                .id(format!("project-repo-{index}"))
                .test_support()
                .aria_label(declared.clone())
                .flex()
                .flex_col()
                .min_w_0()
                .text_sm()
                .text_color(foreground)
                .child(div().truncate().child(declared.clone()));
            match view {
                Some(view) => {
                    let (label, color) = match &view.result {
                        Ok(snapshot) => (repo_summary(snapshot), muted),
                        Err(error) => (format!("{}: {error}", view.path), danger),
                    };
                    row = row.child(
                        div()
                            .id(format!("project-repo-{index}-status"))
                            .test_support()
                            .aria_label(label.clone())
                            .truncate()
                            .text_xs()
                            .text_color(color)
                            .child(label),
                    );
                    if let Ok(snapshot) = &view.result {
                        for (commit_index, commit) in snapshot.commits.iter().enumerate() {
                            let label = format!(
                                "{} {} — {}, {}",
                                commit.id, commit.summary, commit.author, commit.time
                            );
                            row = row.child(
                                div()
                                    .id(format!("project-repo-{index}-commit-{commit_index}"))
                                    .test_support()
                                    .aria_label(label.clone())
                                    .truncate()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(label),
                            );
                        }
                    }
                }
                None => {
                    let label = if matches!(self.repo_load, RepoLoad::Loading) {
                        "Reading git status…"
                    } else {
                        "Not loaded"
                    };
                    row = row.child(
                        div()
                            .id(format!("project-repo-{index}-status"))
                            .test_support()
                            .aria_label(label)
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(label),
                    );
                }
            }
            rows.push(row.into_any_element());
        }
        rows
    }

    pub(super) fn task_section(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let mut rows = vec![
            div()
                .text_xs()
                .text_color(muted)
                .child("Tasks")
                .into_any_element(),
        ];
        match &self.tasks {
            TaskList::Loading => rows.push(loading_row("project-tasks-loading", muted)),
            TaskList::Error(error) => rows.push(error_row(
                "project-task-error",
                error,
                theme.danger_foreground,
            )),
            TaskList::Loaded(tasks) => {
                let visible = self.project_task_indices();
                if visible.is_empty() {
                    rows.push(
                        div()
                            .id("project-no-tasks")
                            .text_xs()
                            .text_color(muted)
                            .child("No tasks for this project")
                            .into_any_element(),
                    );
                }
                for index in visible {
                    rows.push(
                        task_row(
                            index,
                            &tasks[index],
                            self.project_task_selected == index,
                            &self.follow_ups,
                            cx,
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        rows
    }

    pub(super) fn board_section(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let tasks = match &self.tasks {
            TaskList::Loaded(tasks) => tasks,
            TaskList::Loading => return loading_row("project-board-loading", muted),
            TaskList::Error(error) => {
                return error_row("project-board-error", error, theme.danger_foreground);
            }
        };

        let visible = self.project_task_indices();
        if visible.is_empty() {
            return div()
                .id("project-board")
                .test_support()
                .child(
                    div()
                        .id("project-board-empty")
                        .test_support()
                        .aria_label("No tasks for this project")
                        .text_xs()
                        .text_color(muted)
                        .child("No tasks for this project"),
                )
                .into_any_element();
        }
        let columns = [
            ("todo", "Todo"),
            ("done", "Done"),
            ("cancelled", "Cancelled"),
        ];
        let mut column_rows = Vec::with_capacity(columns.len());
        for (status, label) in columns {
            let indices: Vec<usize> = visible
                .iter()
                .copied()
                .filter(|&index| board_column(&tasks[index].status) == status)
                .collect();
            let heading =
                SharedString::from(format!("{label} · {}", count_label(indices.len(), "task")));
            let mut cards = Vec::with_capacity(indices.len() + 1);
            if indices.is_empty() {
                cards.push(
                    div()
                        .id(format!("project-board-{status}-empty"))
                        .text_xs()
                        .text_color(muted)
                        .child("No tasks")
                        .into_any_element(),
                );
            }
            for index in indices {
                cards.push(
                    project_card(
                        index,
                        &tasks[index],
                        self.project_task_selected == index,
                        &self.follow_ups,
                        cx,
                    )
                    .into_any_element(),
                );
            }
            column_rows.push(
                div()
                    .id(format!("project-board-{status}"))
                    .test_support()
                    .aria_label(heading.clone())
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child(heading))
                    .children(cards)
                    .into_any_element(),
            );
        }
        div()
            .id("project-board")
            .test_support()
            .flex()
            .items_start()
            .gap_3()
            .children(column_rows)
            .into_any_element()
    }

    pub(super) fn timeline_section(&self, project: &Project, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let selected_background = theme.list_active;
        let dated = dated_milestone_indices(project);
        if project.milestones.is_empty() {
            return div()
                .id("project-timeline")
                .test_support()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .id("timeline-empty")
                        .test_support()
                        .aria_label("No milestones")
                        .text_xs()
                        .text_color(muted)
                        .child("No milestones"),
                )
                .into_any_element();
        }

        let months = timeline_months(self.timeline_anchor);
        let mut columns = Vec::with_capacity(months.len());
        for month in months {
            let id = format!("{}-{:02}", month.year(), month.month());
            let label = month.strftime("%b %Y").to_string();
            let mut milestones = Vec::new();
            for &index in &dated {
                let milestone = &project.milestones[index];
                let Some(due) = milestone.due else {
                    continue;
                };
                if due.first_of_month() != month {
                    continue;
                }
                let marker = if milestone.done { "[x]" } else { "[ ]" };
                let text = format!("{marker} {}", milestone.name);
                let selected = self.project_milestone_selected == index;
                milestones.push(
                    div()
                        .id(format!("timeline-milestone-{index}"))
                        .test_support()
                        .aria_selected(selected)
                        .aria_label(format!("{text} · due {due}"))
                        .px_2()
                        .py_1()
                        .text_sm()
                        .text_color(if milestone.done { muted } else { foreground })
                        .when(selected, |item| item.bg(selected_background))
                        .child(text)
                        .into_any_element(),
                );
            }
            columns.push(
                div()
                    .id(format!("timeline-month-{id}"))
                    .test_support()
                    .aria_label(label.clone())
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child(label))
                    .children(milestones)
                    .into_any_element(),
            );
        }

        let undated: Vec<AnyElement> = project
            .milestones
            .iter()
            .enumerate()
            .filter(|(_, milestone)| milestone.due.is_none())
            .map(|(index, milestone)| {
                let marker = if milestone.done { "[x]" } else { "[ ]" };
                let label = format!("{marker} {}", milestone.name);
                let selected = self.project_milestone_selected == index;
                div()
                    .id(format!("timeline-undated-{index}"))
                    .test_support()
                    .aria_label(label.clone())
                    .aria_selected(selected)
                    .text_sm()
                    .text_color(if milestone.done { muted } else { foreground })
                    .when(selected, |item| item.bg(selected_background))
                    .child(label)
                    .into_any_element()
            })
            .collect();

        div()
            .id("project-timeline")
            .test_support()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().items_start().gap_3().children(columns))
            .when(!undated.is_empty(), |timeline| {
                timeline.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().text_color(muted).child("No date"))
                        .children(undated),
                )
            })
            .into_any_element()
    }
}

/// Board column for a status. Unknown states stay with the open tasks, as
/// `task_marker` already draws them, so a new status cannot vanish from the board.
fn board_column(status: &str) -> &'static str {
    match status {
        "done" => "done",
        "cancelled" => "cancelled",
        _ => "todo",
    }
}

fn loading_row(id: &'static str, muted: Hsla) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .text_xs()
        .text_color(muted)
        .child("Loading tasks…")
        .into_any_element()
}

fn error_row(id: &'static str, error: &str, danger: Hsla) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .aria_label(error.to_owned())
        .text_xs()
        .text_color(danger)
        .child(error.to_owned())
        .into_any_element()
}
