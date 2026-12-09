//! Project selection, dashboard state and the project dashboard.

use super::*;

impl Shell {
    pub(super) fn toggle_projects(
        &mut self,
        _: &ToggleProjects,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            return;
        }
        if self.pane == SidebarPane::Projects {
            self.project_open = None;
            self.show_notes(window, cx);
        } else {
            self.show_projects(window, cx);
        }
    }

    /// ctrl-shift-c: swap the content pane to the read-only calendar and back.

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
        let Some(note_index) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.iter().position(|note| note == &path))
        else {
            return;
        };
        self.project_open = None;
        self.clear_repos();
        self.pane = SidebarPane::Notes;
        self.select(note_index, window, cx);
        cx.notify();
    }

    /// Enter on a dashboard task: open its source note.
    pub(super) fn open_project_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks
                .get(self.project_task_selected)
                .map(|task| task.path.clone()),
            _ => None,
        }) else {
            return;
        };
        let Some(note_index) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.iter().position(|note| note == &path))
        else {
            return;
        };
        self.project_open = None;
        self.clear_repos();
        self.pane = SidebarPane::Notes;
        self.select(note_index, window, cx);
        cx.notify();
    }

    /// escape in the dashboard: return to the note view.
    pub(super) fn close_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_open.take().is_none() {
            return;
        }
        self.clear_repos();
        self.show_notes(window, cx);
    }

    pub(super) fn project_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let foreground = theme.foreground;

        let Some(record) = self.open_project_record() else {
            return centered_message("project-missing", "No project open".to_owned(), muted)
                .into_any_element();
        };
        let project = &record.project;
        let mut views = div().flex().items_center().gap_1();
        for (view, label) in [
            (ProjectView::List, "List"),
            (ProjectView::Board, "Board"),
            (ProjectView::Timeline, "Timeline"),
        ] {
            let active = self.project_view == view;
            views = views.child(
                div()
                    .id(format!("project-view-{}", label.to_lowercase()))
                    .test_support()
                    .aria_label(label)
                    .aria_selected(active)
                    .h(rems(1.5))
                    .px_2()
                    .text_sm()
                    .when(active, |button| button.bg(theme.list_active))
                    .hover(move |button| button.bg(theme.list_hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.project_view = view;
                        cx.notify();
                    }))
                    .child(label),
            );
        }
        let hint = match self.project_view {
            ProjectView::Timeline => {
                "e edit note · r refresh repos · v view · enter open task · ←→ months · esc close"
            }
            _ => "e edit note · r refresh repos · v view · enter open task · esc close",
        };
        let mut children: Vec<AnyElement> = vec![
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .id("project-title")
                                .test_support()
                                .aria_label(project.title.clone())
                                .text_sm()
                                .text_color(foreground)
                                .child(project.title.clone()),
                        )
                        .child(div().flex_1())
                        .child(views),
                )
                .child(
                    div()
                        .id("project-status")
                        .test_support()
                        .aria_label(project.status.clone())
                        .text_sm()
                        .text_color(muted)
                        .child(format!("{} · {}", project.status, record.path)),
                )
                .child(
                    div()
                        .id("project-hint")
                        .test_support()
                        .aria_label(hint)
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(hint),
                )
                .into_any_element(),
        ];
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
                children.extend(self.milestone_section(project, muted, foreground));
                children.extend(self.repo_section(record, project, muted, danger, foreground));
                children.extend(self.task_section(cx));
            }
            ProjectView::Board => {
                children.extend(self.milestone_section(project, muted, foreground));
                children.extend(self.repo_section(record, project, muted, danger, foreground));
                children.push(self.board_section(cx));
            }
            ProjectView::Timeline => {
                children.extend(self.repo_section(record, project, muted, danger, foreground));
                children.push(self.timeline_section(project, muted, foreground, theme.list_active));
                children.extend(self.task_section(cx));
            }
        }

        div()
            .id("project-dashboard")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_3()
            .overflow_y_scroll()
            .children(children)
            .into_any_element()
    }

    pub(super) fn milestone_section(
        &self,
        project: &Project,
        muted: Hsla,
        foreground: Hsla,
    ) -> Vec<AnyElement> {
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
        muted: Hsla,
        danger: Hsla,
        foreground: Hsla,
    ) -> Vec<AnyElement> {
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
                        "Not loaded; press r"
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
        let danger = theme.danger_foreground;
        let mut rows = vec![
            div()
                .text_xs()
                .text_color(muted)
                .child("Tasks")
                .into_any_element(),
        ];
        match &self.tasks {
            TaskList::Loading => rows.push(
                div()
                    .id("project-tasks-loading")
                    .text_xs()
                    .text_color(muted)
                    .child("Loading tasks…")
                    .into_any_element(),
            ),
            TaskList::Error(error) => rows.push(
                div()
                    .id("project-task-error")
                    .test_support()
                    .aria_label(error.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(error.clone())
                    .into_any_element(),
            ),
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
        let danger = theme.danger_foreground;
        let TaskList::Loaded(tasks) = &self.tasks else {
            return match &self.tasks {
                TaskList::Loading => div()
                    .id("project-board-loading")
                    .text_xs()
                    .text_color(muted)
                    .child("Loading tasks…")
                    .into_any_element(),
                TaskList::Error(error) => div()
                    .id("project-board-error")
                    .test_support()
                    .aria_label(error.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(error.clone())
                    .into_any_element(),
                TaskList::Loaded(_) => unreachable!(),
            };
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
                .filter(|&index| tasks[index].status == status)
                .collect();
            let count = count_label(indices.len(), "task");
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
                    .aria_label(format!("{label} · {count}"))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{label} · {count}")),
                    )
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

    pub(super) fn timeline_section(
        &self,
        project: &Project,
        muted: Hsla,
        foreground: Hsla,
        selected_background: Hsla,
    ) -> AnyElement {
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
                div()
                    .id(format!("timeline-undated-{index}"))
                    .test_support()
                    .aria_label(label.clone())
                    .aria_selected(self.project_milestone_selected == index)
                    .text_sm()
                    .text_color(if milestone.done { muted } else { foreground })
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
