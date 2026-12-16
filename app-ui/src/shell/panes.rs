//! Loading the task, project and repository data behind the panes.

use gpui_kit::ScrollStrategy;

use super::*;

/// Open the shared index and reconcile it with the vault.
///
/// The index is the same one search uses; a rescan stats each note and parses only
/// what changed, instead of rebuilding both FTS tables for every pane open.
/// shortcut: the first pane open on a cold index pays the full rebuild; seed the
/// index at startup if that becomes visible.
pub(super) fn pane_index(vault: &Vault, index_path: Option<&Path>) -> Result<Index, String> {
    match index_path {
        Some(path) => {
            let mut index = Index::open(path).map_err(|error| error.user_message())?;
            index.rescan(vault).map_err(|error| error.user_message())?;
            Ok(index)
        }
        None => {
            let mut index = Index::open_in_memory().map_err(|error| error.user_message())?;
            index.rebuild(vault).map_err(|error| error.user_message())?;
            Ok(index)
        }
    }
}

impl Shell {
    /// Build a throwaway index off the UI thread and query every task.
    ///
    /// The shared on-disk index is a CLI concern for now; the view only needs a
    /// consistent read of the current vault.
    // shortcut: full in-memory rebuild per pane open, upgrade when a vault read is
    // slow enough to notice or live task updates are needed; then share the persistent
    // index and watcher with app-runtime.
    pub(super) fn load_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.task_load_id = self.task_load_id.wrapping_add(1);
        let load_id = self.task_load_id;
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.tasks = TaskList::Loaded(Vec::new());
            cx.notify();
            return;
        };
        let index_path = self.index_path.clone();
        // Keep rows already on screen while the reload runs; swapping in the
        // loading row would blank a view tab or the Tasks view mid-refresh.
        let keep_rows = self.selected_project().is_some()
            || self.home_selected()
            || self.projects_selected()
            || self.calendar_selected()
            || matches!(self.tasks, TaskList::Loaded(_));
        if !keep_rows {
            self.tasks = TaskList::Loading;
        }
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    pane_index(&vault, index_path.as_deref()).and_then(|index| {
                        index
                            .tasks(&TaskQuery::default())
                            .map_err(|error| error.to_string())
                    })
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.task_load_id != load_id {
                    return;
                }
                match result {
                    Ok(tasks) => shell.replace_tasks(tasks),
                    Err(error) => shell.tasks = TaskList::Error(error.to_string()),
                }
                shell.rebuild_task_view();
                shell.clamp_task_selection();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Swap in reloaded tasks with the selection on the same task, not the same index:
    /// a toggle or a date change re-sorts the list. A task that is no longer listed (gone,
    /// or done under a filter that hides it) hands its rendered row to the clamp.
    fn replace_tasks(&mut self, mut tasks: Vec<TaskRecord>) {
        sort_tasks(&mut tasks);
        let selected = match &self.tasks {
            TaskList::Loaded(old) => old.get(self.task_selected).map(|task| DuePrompt {
                path: task.path.clone(),
                start: task.start,
                title: task.title.clone(),
            }),
            _ => None,
        };
        let row = if self.tasks_selected() {
            self.task_visible
                .iter()
                .position(|&index| index == self.task_selected)
        } else {
            self.project_task_indices()
                .iter()
                .position(|&index| index == self.task_selected)
        };
        self.tasks = TaskList::Loaded(tasks);
        if let Some(index) = selected.and_then(|task| self.task_index_of(&task)) {
            self.task_selected = index;
        }
        self.task_row_hint = row;
    }

    /// Recompute what the Tasks view lists from the tasks, the projects, the filter,
    /// the project chip and the grouping.
    ///
    /// Each task maps to its project once per rebuild, so the render path never walks
    /// the project list per row. Until the projects load the list is flat and the
    /// chip is not applied; the project load rebuilds it.
    pub(super) fn rebuild_task_view(&mut self) {
        let TaskList::Loaded(tasks) = &self.tasks else {
            self.task_visible.clear();
            self.task_groups.clear();
            self.task_owners.clear();
            return;
        };
        let today = today();
        let projects = match &self.projects {
            ProjectState::Loaded(projects) => Some(projects),
            _ => None,
        };
        self.task_owners = projects.map_or_else(Vec::new, |projects| projects.owners(tasks));
        // A chip on a project that has gone (renamed, trashed) names nothing.
        let chip = self.tasks_view().and_then(|view| view.project.clone());
        let chip_slot = match (&chip, projects) {
            (Some(path), Some(projects)) => Some(projects.position(path)),
            _ => None,
        };
        let chip_gone = chip_slot == Some(None);
        let chip_slot = chip_slot.flatten();
        let mut listed: Vec<usize> = tasks
            .iter()
            .enumerate()
            .filter(|(index, task)| {
                task_matches(task, self.task_filter, &today)
                    && chip_slot.is_none_or(|slot| {
                        self.task_owners.get(*index).copied().flatten() == Some(slot)
                    })
            })
            .map(|(index, _)| index)
            .collect();
        self.task_groups = match (self.task_grouping, projects) {
            (TaskGrouping::Project, Some(projects)) => {
                projects.group_tasks(&self.task_owners, &listed)
            }
            _ => Vec::new(),
        };
        if !self.task_groups.is_empty() {
            // Navigation follows the grouped order, not the sorted one.
            listed = self
                .task_groups
                .iter()
                .flat_map(|group| group.tasks.iter().copied())
                .collect();
        }
        self.task_visible = listed;
        self.tasks_day = Some(today);
        if chip_gone && let Some(view) = self.tasks_view_mut() {
            view.project = None;
        }
    }

    /// Switch the group-by, reset the list scroll and keep the selection on a listed
    /// row.
    pub(super) fn set_task_grouping(&mut self, grouping: TaskGrouping, cx: &mut Context<Self>) {
        if self.task_grouping != grouping {
            self.task_grouping = grouping;
            self.save_workspace();
            self.task_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.rebuild_task_view();
            self.clamp_task_selection();
            cx.notify();
        }
    }

    /// Switch the filter, like the grouping: save it, restart the list, keep the
    /// selection on a listed row.
    pub(super) fn set_task_filter(&mut self, filter: TaskFilter, cx: &mut Context<Self>) {
        if self.task_filter != filter {
            self.task_filter = filter;
            self.save_workspace();
            self.task_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.rebuild_task_view();
            self.clamp_task_selection();
            cx.notify();
        }
    }

    /// Narrow the list to one project, or to every project with `None`. The chip is
    /// not saved: it is this sitting's focus, not a way of working.
    pub(super) fn set_task_project(&mut self, project: Option<String>, cx: &mut Context<Self>) {
        let Some(view) = self.tasks_view_mut() else {
            return;
        };
        if view.project != project {
            view.project = project;
            self.task_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.rebuild_task_view();
            self.clamp_task_selection();
            cx.notify();
        }
    }

    /// Build the index once and load both project data and tasks.
    ///
    /// The Projects page needs both, so a single background pass reads the index and
    /// runs the task query and the project discovery against it.
    pub(super) fn load_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.project_load_id = self.project_load_id.wrapping_add(1);
        let project_id = self.project_load_id;
        self.task_load_id = self.task_load_id.wrapping_add(1);
        let task_id = self.task_load_id;
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.projects = ProjectState::Loaded(Projects::default());
            self.tasks = TaskList::Loaded(Vec::new());
            cx.notify();
            return;
        };
        let index_path = self.index_path.clone();
        // A page that is already on screen keeps its rows while the reload runs.
        let page_open = self.selected_project().is_some()
            || self.home_selected()
            || self.projects_selected()
            || self.calendar_selected();
        if !page_open {
            self.projects = ProjectState::Loading;
            self.tasks = TaskList::Loading;
        }
        cx.spawn_in(window, async move |this, cx| {
            let (projects, tasks) = cx
                .background_spawn(async move {
                    let index = match pane_index(&vault, index_path.as_deref()) {
                        Ok(index) => index,
                        Err(error) => return (Err(error.clone()), Err(error)),
                    };
                    let tasks = index
                        .tasks(&TaskQuery::default())
                        .map_err(|error| error.to_string());
                    let projects =
                        app_projects::load(&vault, &index).map_err(|error| error.to_string());
                    (projects, tasks)
                })
                .await;
            let _ = this.update_in(cx, |shell, window, cx| {
                if shell.project_load_id == project_id {
                    shell.projects = match projects {
                        Ok(projects) => ProjectState::Loaded(Projects::new(projects)),
                        Err(error) => ProjectState::Error(error),
                    };
                    shell.clamp_project_state();
                    shell.refresh_hub_readme(window, cx);
                    shell.refresh_repo_status(window, cx);
                }
                if shell.task_load_id == task_id {
                    match tasks {
                        Ok(tasks) => shell.replace_tasks(tasks),
                        Err(error) => shell.tasks = TaskList::Error(error),
                    }
                }
                shell.rebuild_task_view();
                shell.clamp_task_selection();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Open or return to the Tasks tab and refresh it. The sidebar goes back to the
    /// notes tree: Tasks is a main-area view, not a sidebar pane (D-0045).
    pub(super) fn show_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.open_tasks_tab();
        self.task_message = None;
        window.focus(&self.focus, cx);
        // The grouping and the project chip need the same combined pass as the
        // project page.
        self.load_projects(window, cx);
        cx.notify();
    }

    /// ctrl-g from another tab: open Tasks as one flat list.
    pub(super) fn show_tasks_flat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_task_grouping(TaskGrouping::Flat, cx);
        self.show_tasks(window, cx);
    }

    /// Open or return to the Projects tab and refresh it. The sidebar goes back to the
    /// notes tree: Projects is a main-area view (D-0045).
    pub(super) fn show_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.open_projects_tab();
        self.project_message = None;
        window.focus(&self.focus, cx);
        self.load_projects(window, cx);
        cx.notify();
    }

    /// The Notes pane. A selected view tab stays selected; focus goes to the tree, not the
    /// editor hidden behind it.
    pub(super) fn show_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.view_selected() {
            window.focus(&self.focus, cx);
        } else {
            self.focus_editor(window, cx);
        }
        cx.notify();
    }

    /// Open or return to the Calendar tab and refresh it. The sidebar goes back to the
    /// notes tree: the Day panel lives inside the tab (D-0045).
    pub(super) fn show_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.show_calendar_view(window, cx);
        // The Day panel and the month cells pair events with the tasks due that day, and
        // name each task's project; reload on every entry so edits made elsewhere show.
        self.load_projects(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Show the calendar in the content pane without moving the sidebar pane.
    pub(super) fn show_calendar_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_calendar_tab(window, cx);
        self.repo_message = None;
    }

    pub(super) fn show_notes_action(
        &mut self,
        _: &ShowNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_none() {
            self.show_notes(window, cx);
        }
    }
}
