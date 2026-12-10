//! Loading the task, project and repository data behind the panes.

use gpui_kit::ScrollStrategy;

use super::*;

/// Open the shared index and reconcile it with the vault.
///
/// The index is the same one search uses; a rescan stats each note and parses only
/// what changed, instead of rebuilding both FTS tables for every pane open.
/// shortcut: the first pane open on a cold index pays the full rebuild; seed the
/// index at startup if that becomes visible.
fn pane_index(vault: &Vault, index_path: Option<&Path>) -> Result<Index, String> {
    match index_path {
        Some(path) => {
            let mut index = Index::open(path).map_err(|error| error.to_string())?;
            index.rescan(vault).map_err(|error| error.to_string())?;
            Ok(index)
        }
        None => {
            let mut index = Index::open_in_memory().map_err(|error| error.to_string())?;
            index.rebuild(vault).map_err(|error| error.to_string())?;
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
        // An open dashboard keeps its rows while the reload runs; swapping in the
        // loading row would blank the board or the Day list mid-refresh.
        let dashboard_open = self.showing_view
            && (self.project_open.is_some() || self.pane == SidebarPane::Calendar);
        if !dashboard_open {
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
                shell.tasks = match result {
                    Ok(mut tasks) => {
                        sort_tasks(&mut tasks);
                        TaskList::Loaded(tasks)
                    }
                    Err(error) => TaskList::Error(error.to_string()),
                };
                shell.rebuild_task_groups();
                shell.clamp_task_selection();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Recompute the Tasks-pane grouping from the current tasks and projects.
    ///
    /// Grouping maps each task to its nearest project folder once per load, so the
    /// render path never walks the project list per row. By due needs only the task
    /// list.
    pub(super) fn rebuild_task_groups(&mut self) {
        let TaskList::Loaded(tasks) = &self.tasks else {
            self.task_groups.clear();
            return;
        };
        self.task_groups = match self.task_grouping {
            TaskGrouping::Project => match &self.projects {
                ProjectState::Loaded(projects) => projects.task_groups(tasks),
                _ => Vec::new(),
            },
            TaskGrouping::Due => due_groups(tasks, jiff::ZonedDateTime::now().date()),
        };
    }

    /// Switch the Tasks grouping, reset the list scroll and keep the selection on a
    /// visible row.
    pub(super) fn set_task_grouping(&mut self, grouping: TaskGrouping, cx: &mut Context<Self>) {
        if self.task_grouping != grouping {
            self.task_grouping = grouping;
            self.save_workspace();
            self.task_scroll.scroll_to_item(0, ScrollStrategy::Top);
            self.rebuild_task_groups();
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
        let page_open = self.showing_view && self.project_open.is_some();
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
                }
                if shell.task_load_id == task_id {
                    shell.tasks = match tasks {
                        Ok(mut tasks) => {
                            sort_tasks(&mut tasks);
                            TaskList::Loaded(tasks)
                        }
                        Err(error) => TaskList::Error(error),
                    };
                    shell.clamp_task_selection();
                }
                shell.rebuild_task_groups();
                // A link, change or remove writes the marker and reloads the list;
                // the page's status line must follow the reloaded declaration.
                if shell.showing_view && shell.project_open.is_some() {
                    shell.load_repos(window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Read git facts for the open project's one repository off the UI thread.
    pub(super) fn load_repos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.open_project_ref() else {
            self.repo_load = RepoLoad::Idle;
            self.repo_project = None;
            return;
        };
        let project_path = project.path.clone();
        let declared = project.repo.clone();
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            self.repo_load = RepoLoad::Idle;
            self.repo_project = None;
            return;
        };
        let Some(declared) = declared else {
            self.repo_load = RepoLoad::Idle;
            self.repo_project = Some(project_path);
            return;
        };

        self.repo_project = Some(project_path.clone());
        self.repo_load = RepoLoad::Loading;
        self.repo_load_id = self.repo_load_id.wrapping_add(1);
        let load_id = self.repo_load_id;
        cx.spawn_in(window, async move |this, cx| {
            let views = cx
                .background_spawn(async move {
                    let Some(path) = app_projects::repo_path(&root, &declared) else {
                        return Vec::new();
                    };
                    let result = app_git::snapshot(&path, 5).map_err(|error| error.to_string());
                    vec![RepoView {
                        path: path.to_string_lossy().into_owned(),
                        result,
                    }]
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.repo_load_id != load_id
                    || shell.repo_project.as_deref() != Some(project_path.as_str())
                {
                    return;
                }
                shell.repo_load = RepoLoad::Loaded(views);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn clear_repos(&mut self) {
        self.repo_load = RepoLoad::Idle;
        self.repo_project = None;
        self.repo_message = None;
    }

    pub(super) fn show_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Tasks;
        self.task_message = None;
        window.focus(&self.focus, cx);
        // The project grouping needs the same combined pass as the Projects pane.
        self.load_projects(window, cx);
    }

    /// ctrl-g from another pane: open Tasks grouped by due date.
    pub(super) fn show_tasks_by_due(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_task_grouping(TaskGrouping::Due, cx);
        self.show_tasks(window, cx);
    }

    pub(super) fn show_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Projects;
        window.focus(&self.focus, cx);
        self.load_projects(window, cx);
    }

    /// The Notes lens. A dashboard stays open; focus goes to the tree, not the
    /// editor hidden behind it.
    pub(super) fn show_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Notes;
        if self.is_dashboard_open() {
            window.focus(&self.focus, cx);
        } else {
            self.focus_editor(window, cx);
        }
        cx.notify();
    }

    /// Make the calendar the content surface and its day list the sidebar body.
    pub(super) fn show_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.pane = SidebarPane::Calendar;
        self.show_calendar_view(window, cx);
        // The Day list and the month dots pair events with the tasks due that day;
        // reload on every entry so edits made in another pane are reflected.
        self.load_tasks(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Show the calendar in the content pane without moving the sidebar pane.
    pub(super) fn show_calendar_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar.is_none() {
            self.calendar = Some(CalendarView::new(jiff::ZonedDateTime::now().date()));
            self.load_calendar(window, cx);
        }
        self.project_open = None;
        self.clear_repos();
        self.showing_view = true;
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
