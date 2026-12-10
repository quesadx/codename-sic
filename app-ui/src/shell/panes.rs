//! Loading the task, project, repo and follow-up data behind the panes.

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
        // loading row would blank the board mid-refresh.
        if !(self.showing_view && self.project_open.is_some()) {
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
                shell.clamp_task_selection();
                shell.clamp_project_task_selection();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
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
                    shell.clamp_project_task_selection();
                }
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
        let project_path = project.path().to_owned();
        let declared = project.repo().map(str::to_owned);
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

    /// ctrl-shift-r: resolve every `follow-up:` link, show states and complete closed
    /// tasks in their notes.
    pub(super) fn refresh_follow_ups(
        &mut self,
        _: &RefreshFollowUps,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || matches!(self.follow_ups, FollowUpLoad::Loading) {
            return;
        }
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let forge = match self.forge.clone() {
            Some(forge) => forge,
            None => {
                let resolved = match secrets::resolve(SecretKind::GitHub) {
                    Ok(token) => GitHubForge::new(token.as_ref().map(|secret| secret.expose()))
                        .map(|forge| Arc::new(forge) as Arc<dyn Forge>)
                        .map_err(|error| error.to_string()),
                    Err(error) => Err(error.to_string()),
                };
                match resolved {
                    Ok(forge) => forge,
                    Err(message) => {
                        self.follow_ups = FollowUpLoad::Idle;
                        self.follow_ups_message = Some(message);
                        cx.notify();
                        return;
                    }
                }
            }
        };

        self.follow_ups = FollowUpLoad::Loading;
        self.follow_ups_message = None;
        let task_load_id = self.task_load_id;
        cx.spawn_in(window, async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let mut index = Index::open_in_memory()?;
                    index.rebuild(&vault)?;
                    let mut tasks = index.tasks(&TaskQuery::default())?;
                    sort_tasks(&mut tasks);

                    let mut links: Vec<FollowUp> = Vec::new();
                    let mut skipped = 0usize;
                    for task in &tasks {
                        let Some(raw) = task.follow_up.as_deref() else {
                            continue;
                        };
                        match parse_follow_up(raw) {
                            Ok(link) => {
                                if !links.contains(&link) {
                                    links.push(link);
                                }
                            }
                            Err(_) => skipped += 1,
                        }
                    }

                    let mut results: BTreeMap<FollowUp, Result<FollowUpState, String>> =
                        BTreeMap::new();
                    for link in &links {
                        results.insert(
                            link.clone(),
                            forge.resolve(link).map_err(|error| error.to_string()),
                        );
                    }

                    let mut states = BTreeMap::new();
                    for task in &tasks {
                        let Some(raw) = task.follow_up.as_deref() else {
                            continue;
                        };
                        if let Ok(link) = parse_follow_up(raw)
                            && let Some(result) = results.get(&link)
                        {
                            states.insert(
                                raw.to_owned(),
                                FollowUpView {
                                    result: result.clone(),
                                },
                            );
                        }
                    }
                    Ok::<_, app_core::index::IndexError>((tasks, states, skipped))
                })
                .await;

            let _ = this.update_in(cx, |shell, window, cx| {
                match outcome {
                    Ok((tasks, states, skipped)) => {
                        let resolved = states.values().filter(|view| view.result.is_ok()).count();
                        let failed = states.values().filter(|view| view.result.is_err()).count();
                        let first_error = states
                            .values()
                            .find_map(|view| view.result.as_ref().err().cloned());
                        shell.follow_ups = FollowUpLoad::Loaded(states);
                        // A load started after this refresh holds a newer snapshot;
                        // writing this one would resurrect rows it already dropped.
                        if shell.task_load_id == task_load_id {
                            shell.task_load_id = shell.task_load_id.wrapping_add(1);
                            shell.tasks = TaskList::Loaded(tasks);
                            shell.clamp_task_selection();
                            shell.clamp_project_task_selection();
                        }
                        let (completed, failures) = shell.complete_follow_ups(window, cx);
                        let mut message = format!(
                            "{} resolved · {} completed",
                            count_label(resolved, "follow-up"),
                            count_label(completed, "task")
                        );
                        if skipped > 0 {
                            message.push_str(&format!(
                                " · {} unsupported",
                                count_label(skipped, "link")
                            ));
                        }
                        if failed > 0 {
                            message.push_str(&format!(" · {} failed", count_label(failed, "link")));
                        }
                        if let Some(error) = first_error.or_else(|| failures.first().cloned()) {
                            message.push_str(&format!(" · {error}"));
                        }
                        shell.follow_ups_message = Some(message);
                        shell.refresh_tasks_if_visible(window, cx);
                    }
                    Err(error) => {
                        let message = error.to_string();
                        shell.follow_ups = FollowUpLoad::Idle;
                        shell.follow_ups_message = Some(message);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Complete `todo` tasks whose follow-up is closed or merged.
    ///
    /// Each note is re-read, matching tasks by start offset and title; only the state
    /// byte changes and each note is written at most once.
    pub(super) fn complete_follow_ups(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (usize, Vec<String>) {
        let FollowUpLoad::Loaded(states) = &self.follow_ups else {
            return (0, Vec::new());
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return (0, Vec::new());
        };
        let mut plan: BTreeMap<String, Vec<TaskRecord>> = BTreeMap::new();
        for task in tasks {
            if task.status != TaskStatus::Todo.as_str() {
                continue;
            }
            let Some(raw) = task.follow_up.as_deref() else {
                continue;
            };
            let Some(view) = states.get(raw) else {
                continue;
            };
            let Ok(state) = &view.result else {
                continue;
            };
            if !matches!(state.state, LinkState::Closed | LinkState::Merged) {
                continue;
            }
            plan.entry(task.path.clone())
                .or_default()
                .push(task.clone());
        }
        if plan.is_empty() {
            return (0, Vec::new());
        }
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return (0, Vec::new());
        };
        let mut completed = 0;
        let mut failures = Vec::new();
        for (path, targets) in plan {
            if self.dirty_tab(&path, cx).is_some() {
                failures.push(format!("{path}: unsaved changes"));
                continue;
            }
            let disk = match vault.read_note(&path) {
                Ok(content) => content,
                Err(error) => {
                    failures.push(format!("{path}: {error}"));
                    continue;
                }
            };
            let parsed = app_core::task::parse(&disk.text);
            let mut positions: Vec<usize> = targets
                .iter()
                .filter_map(|target| {
                    parsed
                        .iter()
                        .find(|task| {
                            task.range.start == target.start
                                && task.title == target.title
                                && task.status == TaskStatus::Todo
                        })
                        .map(|task| task.state_range.start)
                })
                .collect();
            positions.sort_unstable();
            positions.dedup();
            if positions.is_empty() {
                continue;
            }
            let Some(text) = apply_task_completions(&disk.text, &positions) else {
                failures.push(format!("{path}: task lines changed on disk"));
                continue;
            };
            match vault.write_note(&path, &text) {
                Ok(hash) => {
                    completed += positions.len();
                    let content = NoteContent { text, hash };
                    self.apply_tab_text(&path, content, window, cx);
                }
                Err(error) => failures.push(format!("{path}: {error}")),
            }
        }
        (completed, failures)
    }

    pub(super) fn show_tasks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_task_pane(SidebarPane::Tasks, window, cx);
    }

    pub(super) fn show_agenda(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let blocked = self.calendar_editor.is_some();
        self.show_task_pane(SidebarPane::Agenda, window, cx);
        // The agenda is the calendar read by due date: keep the grid beside it.
        if !blocked {
            self.show_calendar_view(window, cx);
        }
    }

    /// The task and agenda panes share their load and focus rules.
    fn show_task_pane(&mut self, pane: SidebarPane, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = pane;
        self.showing_view = false;
        self.task_message = None;
        window.focus(&self.focus, cx);
        self.load_tasks(window, cx);
    }

    pub(super) fn show_projects(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Projects;
        self.showing_view = false;
        window.focus(&self.focus, cx);
        self.load_projects(window, cx);
    }

    pub(super) fn show_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Notes;
        self.showing_view = false;
        self.focus_editor(window, cx);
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
