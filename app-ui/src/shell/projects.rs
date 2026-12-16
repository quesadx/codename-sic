//! Projects: the list tab, the hub tab and their actions (D-0046).
//!
//! A project is a folder in `.ksic/projects.json` or holding a `.git`; ksic writes
//! nothing inside it. Task and event membership is one longest-folder match
//! (`Projects::owner`).

use super::*;

use content::preview_style;
use gpui_kit::PathPromptOptions;

/// Where a new project folder goes; created on demand.
const PROJECTS_DIR: &str = "Projects";

/// What a project's own task file is called; created on the first hub **New task**.
pub(super) const PROJECT_TASKS: &str = "Tasks.md";

impl Projects {
    pub(super) fn new(list: ProjectList) -> Self {
        let mut titles: BTreeMap<String, usize> = BTreeMap::new();
        for project in &list.folders {
            *titles.entry(project.title.to_lowercase()).or_default() += 1;
        }
        Self {
            folders: list.folders,
            titles,
            warning: list.warning,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.folders.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.folders.is_empty()
    }

    pub(super) fn get(&self, index: usize) -> Option<&FolderProject> {
        self.folders.get(index)
    }

    pub(super) fn by_folder(&self, folder: &str) -> Option<&FolderProject> {
        self.folders.iter().find(|project| project.folder == folder)
    }

    pub(super) fn position(&self, folder: &str) -> Option<usize> {
        self.folders
            .iter()
            .position(|project| project.folder == folder)
    }

    /// The folder path to show when another project shares the title.
    pub(super) fn row_path(&self, index: usize) -> Option<String> {
        let project = self.get(index)?;
        if self
            .titles
            .get(&project.title.to_lowercase())
            .copied()
            .unwrap_or(0)
            <= 1
        {
            return None;
        }
        Some(project.folder.clone())
    }

    /// Open tasks of a project, then the earliest due date among them.
    pub(super) fn open_tasks(&self, index: usize, tasks: &TaskList) -> (usize, Option<String>) {
        let (Some(project), TaskList::Loaded(tasks)) = (self.get(index), tasks) else {
            return (0, None);
        };
        let open: Vec<&TaskRecord> = tasks
            .iter()
            .filter(|task| {
                task.status == TaskStatus::Todo.as_str() && self.owns(project, &task.path)
            })
            .collect();
        let next = open
            .iter()
            .filter_map(|task| task_day(task).map(str::to_owned))
            .min();
        (open.len(), next)
    }

    /// The project that owns a vault path: the longest project folder containing it.
    ///
    /// This is the one project lookup. The Tasks chip and grouping, a task row's
    /// project, and the capture and link code all resolve through it.
    pub(super) fn owner(&self, path: &str) -> Option<usize> {
        self.folders
            .iter()
            .enumerate()
            .filter(|(_, project)| in_entry(path, &project.folder))
            .max_by_key(|(_, project)| project.folder.len())
            .map(|(slot, _)| slot)
    }

    /// The owner of each task, in task order; computed once per load, not per frame.
    pub(super) fn owners(&self, tasks: &[TaskRecord]) -> Vec<Option<usize>> {
        tasks.iter().map(|task| self.owner(&task.path)).collect()
    }

    /// Group the listed tasks by project, in project order.
    ///
    /// Tasks outside every project form one "No project" group at the end.
    pub(super) fn group_tasks(&self, owners: &[Option<usize>], listed: &[usize]) -> Vec<TaskGroup> {
        let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); self.len()];
        let mut ungrouped = Vec::new();
        for &index in listed {
            match owners.get(index).copied().flatten() {
                Some(slot) => buckets[slot].push(index),
                None => ungrouped.push(index),
            }
        }
        let mut groups = Vec::new();
        for (slot, indices) in buckets.into_iter().enumerate() {
            if indices.is_empty() {
                continue;
            }
            let Some(project) = self.get(slot) else {
                continue;
            };
            groups.push(TaskGroup {
                id: project.folder.clone(),
                label: project.title.clone(),
                tasks: indices,
            });
        }
        if !ungrouped.is_empty() {
            groups.push(TaskGroup {
                id: "no-project".to_owned(),
                label: "No project".to_owned(),
                tasks: ungrouped,
            });
        }
        groups
    }
}

impl Projects {
    /// Whether `project` owns `path` per [`Projects::owner`]: a task or event under a
    /// nested project counts there only, not in the outer one too.
    pub(super) fn owns(&self, project: &FolderProject, path: &str) -> bool {
        self.owner(path)
            .and_then(|slot| self.get(slot))
            .is_some_and(|owner| owner.folder == project.folder)
    }
}

impl Shell {
    /// [`Self::project_owns`] for task `index`, read from `task_owners` (computed once
    /// per load) so a frame does not scan every project folder for every task.
    fn task_in(&self, index: usize, task: &TaskRecord, project: &FolderProject) -> bool {
        match (&self.projects, self.task_owners.get(index)) {
            (ProjectState::Loaded(projects), Some(owner)) => owner
                .and_then(|slot| projects.get(slot))
                .is_some_and(|owner| owner.folder == project.folder),
            _ => self.project_owns(project, &task.path),
        }
    }

    /// [`Projects::owns`] on the loaded projects.
    pub(super) fn project_owns(&self, project: &FolderProject, path: &str) -> bool {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.owns(project, path),
            _ => in_entry(path, &project.folder),
        }
    }
}

impl Shell {
    /// Add `Projects/<name>` as a project, creating the folder, and open its hub.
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
        // `Algorithms mon,wed 10:00-11:30 until 2027-05-30` names a course and its weekly
        // lectures; any other text is the project name as typed.
        let timetable = app_core::capture::parse(name, jiff::ZonedDateTime::now().date());
        let timetable = (timetable.repeat.is_some() && timetable.time.is_some())
            .then_some(timetable)
            .filter(|capture| valid_entry_name(&capture.title));
        let name = timetable.as_ref().map_or(name, |capture| &capture.title);
        let folder = format!("{PROJECTS_DIR}/{name}");
        let Some(created) =
            self.add_project(window, cx, |vault| app_projects::create(vault, &folder))
        else {
            return;
        };
        if let Some(capture) = timetable {
            match self.store_capture_event(&capture, Some(&created)) {
                Ok(()) => self.load_calendar(window, cx),
                Err(error) => self.show_notice(
                    Notice::danger(format!(
                        "Created {created}, but the timetable was not saved: {error}"
                    )),
                    cx,
                ),
            }
        }
    }

    /// Register an existing vault folder as a project and open its hub.
    pub(super) fn use_folder_as_project(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = folder.trim().replace('\\', "/");
        let folder = folder.trim_matches('/').to_owned();
        // The folder already exists, so wikilink characters (`C# Basics`) are fine; only
        // empty and hidden segments are refused, as the registry does.
        if folder.is_empty()
            || folder
                .split('/')
                .any(|part| part.is_empty() || part.starts_with('.'))
        {
            self.report_project_error(
                "Enter an existing folder path without dot-prefixed segments.".to_owned(),
                cx,
            );
            return;
        }
        self.add_project(window, cx, |vault| app_projects::register(vault, &folder));
    }

    fn add_project(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        add: impl FnOnce(&Vault) -> Result<String, app_projects::CreateError>,
    ) -> Option<String> {
        if let Some(issue) = self.prompt_guard() {
            self.report_project_error(issue, cx);
            return None;
        }
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            self.close_palette(window, cx);
            return None;
        };
        match add(&vault) {
            Ok(folder) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                self.reload_tree();
                self.open_project_folder(&folder, window, cx);
                Some(folder)
            }
            Err(error) => {
                self.report_project_error(error.to_string(), cx);
                None
            }
        }
    }

    /// In the palette's footer when the palette asked; as a toast from the tree menu,
    /// which has no footer to show it in.
    fn report_project_error(&mut self, message: String, cx: &mut Context<Self>) {
        if self.palette.is_some() {
            self.entry_message = Some(message);
            cx.notify();
        } else {
            self.show_notice(Notice::danger(message), cx);
        }
    }

    /// Whether the folder is a project right now; the tree menu uses it.
    pub(super) fn folder_is_project(&self, folder: &str) -> bool {
        self.project_folders().iter().any(|known| known == folder)
    }

    /// Whether the folder menu should offer Use folder as project: a real folder that is
    /// not a project yet.
    pub(super) fn can_use_as_project(&self, folder: &str) -> bool {
        self.vault.as_ref().is_some_and(|view| {
            view.folders
                .binary_search_by(|f| f.as_str().cmp(folder))
                .is_ok()
        }) && !self.folder_is_project(folder)
    }

    /// The folders that are projects: the loaded list, else the registry and the
    /// repositories the last walk found.
    pub(super) fn project_folders(&self) -> Vec<String> {
        match &self.projects {
            ProjectState::Loaded(loaded) => loaded
                .folders
                .iter()
                .filter(|project| !project.missing)
                .map(|project| project.folder.clone())
                .collect(),
            _ => self.vault.as_ref().map_or_else(Vec::new, |view| {
                app_projects::discover(&view.vault, &view.repos)
                    .into_iter()
                    .map(|project| project.folder)
                    .collect()
            }),
        }
    }

    /// Link a repository to the open project: from the repositories folder when one is
    /// set, else straight through the native folder picker.
    pub(super) fn link_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .open_project_ref()
            .is_none_or(|project| project.is_repo)
        {
            self.repo_message = Some("Open a project that is not a repository first.".to_owned());
            cx.notify();
            return;
        }
        self.repo_message = None;
        // The repositories folder answers first; its last row opens the native picker.
        if !self.repo_choices().is_empty() {
            self.open_palette(PaletteMode::Repos, window, cx);
            return;
        }
        self.pick_repository(window, cx);
    }

    /// Link the repository the native folder picker returns to the open project.
    pub(super) fn pick_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(folder) = self
            .open_project_ref()
            .filter(|project| !project.is_repo)
            .map(|project| project.folder.clone())
        else {
            return;
        };
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use this repository".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver.await;
            let _ = this.update_in(cx, |shell, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    // The hub can change while the native picker is open; only the
                    // project that opened it may receive the result.
                    if let Some(path) = paths.into_iter().next()
                        && shell
                            .open_project_ref()
                            .is_some_and(|project| project.folder == folder)
                    {
                        shell.set_project_repo(Some(path), window, cx);
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    shell.repo_message = Some(format!("Could not choose a repository: {error}"));
                    cx.notify();
                }
                Err(_) => {
                    shell.repo_message = Some("The folder picker closed unexpectedly.".to_owned());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Repositories directly under the `repos_root` setting, as absolute paths.
    pub(super) fn repo_choices(&self) -> Vec<String> {
        self.repos_root.as_deref().map_or_else(Vec::new, |root| {
            app_projects::scan_repos(root)
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect()
        })
    }

    /// Pick the folder that holds the student's repositories and keep it in settings.
    pub(super) fn pick_repos_root(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use this folder for repositories".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver.await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if let Ok(Ok(Some(paths))) = result
                    && let Some(path) = paths.into_iter().next()
                {
                    shell.set_repos_root(path, cx);
                }
            });
        })
        .detach();
    }

    pub(super) fn set_repos_root(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let root = self.vault_root().map(Path::to_path_buf);
        let saved = self
            .app_paths
            .as_ref()
            .map(|paths| paths.save_repos_root(root.as_deref(), &path));
        self.repos_root = Some(path);
        let notice = match saved {
            Some(Err(error)) => Notice::danger(format!("Repositories folder not saved: {error}")),
            _ => Notice::info("Repositories folder set.".to_owned()),
        };
        self.show_notice(notice, cx);
        cx.notify();
    }

    /// Clear the project's linked repository.
    pub(super) fn remove_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_project_repo(None, window, cx);
    }

    /// Hand the project's repository path to the OS file manager.
    pub(super) fn open_repository(&mut self, cx: &mut Context<Self>) {
        let Some(declared) = self
            .open_project_ref()
            .and_then(|project| project.repo.as_deref())
        else {
            return;
        };
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            return;
        };
        let Some(path) = app_projects::repo_path(&root, declared) else {
            return;
        };
        if !app_core::fs::is_dir(&path) {
            self.repo_message = Some(format!("No repository at {}", path.display()));
            cx.notify();
            return;
        }
        self.repo_message = None;
        cx.open_url(&file_url(&path));
        cx.notify();
    }

    /// Write or clear the open project's linked `repo` in the registry.
    ///
    /// A picked folder must resolve to a git repository before anything is written.
    pub(super) fn set_project_repo(
        &mut self,
        repo: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self
            .open_project_ref()
            .map(|project| project.folder.clone())
        else {
            self.repo_message = Some("Open a project first.".to_owned());
            cx.notify();
            return;
        };
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            return;
        };
        let Some(path) = repo else {
            self.write_project_repo(&root, &folder, None, window, cx);
            return;
        };
        // Git discovery can be slow on a huge repository; keep it off the UI thread.
        self.repo_message = Some("Checking repository…".to_owned());
        cx.notify();
        let probe = path.clone();
        self.spawn_guarded(
            window,
            cx,
            move || app_git::snapshot(&probe, 1).is_ok(),
            |_| true,
            move |shell, is_repo, window, cx| {
                if !is_repo {
                    shell.repo_message = Some(format!("Not a git repository: {}", path.display()));
                    cx.notify();
                    return;
                }
                let value = app_projects::repo_value(&root, &path);
                shell.write_project_repo(&root, &folder, Some(value), window, cx);
            },
        );
    }

    fn write_project_repo(
        &mut self,
        root: &Path,
        folder: &str,
        value: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match app_projects::set_repo(root, folder, value.as_deref()) {
            Ok(()) => {
                self.repo_message = None;
                self.reload_tree();
                self.load_projects(window, cx);
            }
            Err(error) => self.repo_message = Some(error.to_string()),
        }
        cx.notify();
    }

    /// Save the description the palette prompt typed, or clear it when empty.
    pub(super) fn set_project_description(
        &mut self,
        folder: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            return;
        };
        match app_projects::set_description(&root, folder, Some(text)) {
            Ok(()) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                self.load_projects(window, cx);
            }
            Err(error) => {
                self.entry_message = Some(error.to_string());
                cx.notify();
            }
        }
    }

    /// "Remove project": the registry entry goes (a repository is hidden instead);
    /// the folder and its files stay. The hub closes.
    pub(super) fn remove_project(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(root) = self
            .vault
            .as_ref()
            .map(|view| view.vault.root().to_path_buf())
        else {
            return;
        };
        match app_projects::remove(&root, folder) {
            Ok(()) => {
                if let Some(index) = self.project_index(folder) {
                    self.drop_view_tab(index);
                }
                self.repo_message = None;
                self.reload_tree();
                self.load_projects(window, cx);
                self.show_notice(Notice::info(format!("Removed project {folder}.")), cx);
            }
            Err(error) => self.show_notice(Notice::danger(error.to_string()), cx),
        }
        cx.notify();
    }

    /// Every command, plus the actions the open project adds.
    pub(super) fn command_list(&self) -> Vec<(&'static str, CommandId)> {
        let mut commands = COMMANDS.to_vec();
        if self.active_tab().is_some() && !self.view_selected() {
            commands.extend(NOTE_COMMANDS);
            if self.active_tab().is_some_and(|tab| !tab.preview) {
                commands.push(("Insert math block", CommandId::InsertMath));
            }
            // The "changed on disk" bar's two buttons, so a conflict needs no pointer.
            if self.active_tab().is_some_and(|tab| tab.conflict) {
                commands.push(("Reload note from disk", CommandId::ReloadFromDisk));
                commands.push(("Overwrite file on disk", CommandId::OverwriteDisk));
            }
        }
        if self.drawing_selected() {
            commands.push(("Toggle drawing properties", CommandId::ToggleDrawingProps));
            commands.push(("Export drawing as PNG", CommandId::ExportDrawingPng));
        }
        let Some(project) = self.open_project_ref() else {
            return commands;
        };
        commands.push(("New note in project", CommandId::ProjectNewNote));
        commands.push(("New task in project", CommandId::ProjectNewTask));
        commands.push(("New event in project", CommandId::ProjectNewEvent));
        commands.push(("Edit project description", CommandId::ProjectDescription));
        if !project.is_repo {
            if project.repo.is_none() {
                commands.push(("Link repository", CommandId::LinkRepository));
            } else {
                commands.push(("Change repository", CommandId::ChangeRepository));
                commands.push(("Remove repository", CommandId::RemoveRepository));
            }
        }
        commands.push(("Remove project", CommandId::RemoveProject));
        commands
    }

    /// Commands that act on the selected task, only while one is in reach.
    pub(super) fn task_commands(&self) -> Vec<(&'static str, CommandId)> {
        if self.task_action_index().is_none() {
            return Vec::new();
        }
        vec![
            ("Set due date", CommandId::SetDueDate),
            ("Clear due date", CommandId::ClearDueDate),
        ]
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
        if self.projects_selected()
            && let Some(index) = self.projects_index()
        {
            self.close_view_tab(index, window, cx);
        } else {
            self.show_projects(window, cx);
        }
    }

    pub(super) fn open_project_ref(&self) -> Option<&FolderProject> {
        let folder = self.project_folder()?;
        match &self.projects {
            ProjectState::Loaded(projects) => projects.by_folder(folder),
            _ => None,
        }
    }

    /// Keep the list selection and the open hubs on projects that still exist. A
    /// hub whose entry is gone closes; a missing folder stays, flagged, until the
    /// user removes the project.
    pub(super) fn clamp_project_state(&mut self) {
        let ProjectState::Loaded(projects) = &self.projects else {
            return;
        };
        let gone: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| {
                matches!(tab, Tab::Project(page) if projects.by_folder(&page.folder).is_none())
            })
            .map(|(index, _)| index)
            .rev()
            .collect();
        for index in gone {
            if self.drop_view_tab(index) == Some(true) {
                self.project_message = Some("Project not found".to_owned());
            }
            self.repo_message = None;
        }
        let count = self.visible_projects(None).len();
        self.project_selected = self.project_selected.min(count.saturating_sub(1));
        self.clamp_task_selection();
    }

    /// The projects the list tab shows, as slots into the project list: the search
    /// narrows them, and the most recently touched come first.
    pub(super) fn visible_projects(&self, cx: Option<&App>) -> Vec<usize> {
        let ProjectState::Loaded(projects) = &self.projects else {
            return Vec::new();
        };
        let query = cx
            .map(|cx| self.project_search.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        let mut slots: Vec<usize> = (0..projects.len())
            .filter(|&slot| {
                projects.get(slot).is_some_and(|project| {
                    query.is_empty()
                        || project.title.to_lowercase().contains(&query)
                        || project.folder.to_lowercase().contains(&query)
                })
            })
            .collect();
        slots.sort_by(|&a, &b| {
            let activity = |slot: usize| projects.get(slot).and_then(|p| p.last_activity);
            activity(b).cmp(&activity(a)).then(a.cmp(&b))
        });
        slots
    }

    pub(super) fn move_project_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let Some(last) = self.visible_projects(Some(cx)).len().checked_sub(1) else {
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

    /// Keys on the Projects list tab.
    pub(super) fn projects_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        // While the search box has focus its own bindings type; Escape and Enter
        // hand the keys back to the list.
        if self.project_search.focus_handle(cx).is_focused(window) {
            if matches!(key, "escape" | "enter" | "down") {
                window.focus(&self.focus, cx);
                cx.notify();
            }
            return;
        }
        match key {
            // Escape closes the list like the other view tabs (Calendar, a project page).
            "escape" => {
                if let Some(index) = self.projects_index() {
                    self.close_view_tab(index, window, cx);
                }
            }
            "enter" => self.open_selected_project(window, cx),
            "/" => self
                .project_search
                .update(cx, |state, cx| state.focus(window, cx)),
            key => self.move_project_selection(key, cx),
        }
    }

    fn open_selected_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let visible = self.visible_projects(Some(cx));
        let Some(folder) =
            visible
                .get(self.project_selected)
                .and_then(|&slot| match &self.projects {
                    ProjectState::Loaded(projects) => projects.get(slot).map(|p| p.folder.clone()),
                    _ => None,
                })
        else {
            return;
        };
        self.open_project_folder(&folder, window, cx);
    }

    /// Open task indices belonging to the open project, in `sort_tasks` order. A
    /// repository has no tasks in its hub (D-0046).
    pub(super) fn project_task_indices(&self) -> Vec<usize> {
        let Some(project) = self.open_project_ref().filter(|project| !project.is_repo) else {
            return Vec::new();
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return Vec::new();
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(index, task)| {
                task.status == TaskStatus::Todo.as_str() && self.task_in(*index, task, project)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Every closed task in the open project; done and cancelled both count.
    pub(super) fn project_closed_count(&self) -> usize {
        let Some(project) = self.open_project_ref().filter(|project| !project.is_repo) else {
            return 0;
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return 0;
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(index, task)| {
                task.status != TaskStatus::Todo.as_str() && self.task_in(*index, task, project)
            })
            .count()
    }

    pub(super) fn move_project_task_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let visible = self.project_task_indices();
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
            cx.notify();
        }
    }

    /// The project folder containing `folder`, read from the registry and the
    /// repositories when the list is not loaded yet.
    pub(super) fn nearest_project_folder(&self, folder: &str) -> Option<String> {
        let folder = folder.trim_matches('/');
        self.project_folders()
            .into_iter()
            .filter(|project| in_entry(folder, project))
            .max_by_key(String::len)
    }

    /// Open a project's hub as a tab and refresh what it shows.
    pub(super) fn open_project_folder(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.open_project_tab(folder);
        self.project_message = None;
        self.repo_message = None;
        self.load_projects(window, cx);
        self.load_calendar(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Enter on a hub task: open its source note.
    pub(super) fn open_project_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clamp_task_selection();
        // Clamping an empty project to 0 would still hit another project's row,
        // so only a task this project shows may open.
        if !self.project_task_indices().contains(&self.task_selected) {
            return;
        }
        let index = self.task_selected;
        self.open_task(index, window, cx);
    }

    /// `Projects` in the hub header: close the hub and show the list.
    pub(super) fn leave_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .selected_project()
            .and_then(|folder| self.project_index(folder))
        else {
            return;
        };
        self.drop_view_tab(index);
        self.repo_message = None;
        self.show_projects(window, cx);
    }

    /// Escape or the tab close control: return to the previous note tab.
    pub(super) fn close_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .selected_project()
            .and_then(|folder| self.project_index(folder))
        else {
            return;
        };
        self.repo_message = None;
        self.close_view_tab(index, window, cx);
    }

    /// Read the open hub's `README.md` for the Overview, when the project has one.
    pub(super) fn refresh_hub_readme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hub_readme_id = self.hub_readme_id.wrapping_add(1);
        let id = self.hub_readme_id;
        let readme = self.open_project_ref().and_then(|project| {
            let path = join_path(Some(&project.folder), "README.md");
            project.notes.contains(&path).then_some(path)
        });
        let (Some(path), Some(vault)) = (readme, self.vault.as_ref().map(|v| v.vault.clone()))
        else {
            self.hub_readme = None;
            return;
        };
        let read_path = path.clone();
        self.spawn_guarded(
            window,
            cx,
            move || vault.read_note(&read_path).ok().map(|note| note.text),
            move |shell| shell.hub_readme_id == id,
            move |shell, text, _, cx| {
                let Some(text) = text else {
                    shell.hub_readme = None;
                    cx.notify();
                    return;
                };
                let state = match shell.hub_readme.take() {
                    Some((_, state)) => state,
                    None => cx.new(|cx| TextViewState::markdown("", cx)),
                };
                state.update(cx, |state, cx| state.set_text(preview_body(&text), cx));
                shell.hub_readme = Some((path, state));
                cx.notify();
            },
        );
    }

    /// Read the open hub's repository state off the UI thread (read-only, D-0046). A
    /// reload of the same hub keeps the old state on screen until the new one lands.
    pub(super) fn refresh_repo_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.open_project_ref().and_then(|project| {
            let declared = project.repo.as_deref()?;
            let root = self.vault.as_ref()?.vault.root();
            Some((
                project.folder.clone(),
                app_projects::repo_path(root, declared)?,
            ))
        });
        let Some((folder, path)) = target else {
            self.repo_status = None;
            return;
        };
        if !matches!(&self.repo_status, Some((open, _)) if *open == folder) {
            self.repo_status = Some((folder.clone(), RepoLoad::Loading));
        }
        self.repo_load_id = self.repo_load_id.wrapping_add(1);
        let load_id = self.repo_load_id;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    app_git::snapshot(&path, REPO_COMMITS).map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.repo_load_id != load_id {
                    return;
                }
                let state = match result {
                    Ok(snapshot) => RepoLoad::Loaded(snapshot),
                    Err(error) => RepoLoad::Error(error),
                };
                shell.repo_status = Some((folder, state));
                cx.notify();
            });
        })
        .detach();
    }

    /// The Projects tab: a search box over one row per project.
    pub(super) fn projects_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let border = theme.border;
        let background = theme.background;
        let danger = theme.danger_foreground;

        let body: AnyElement = match &self.projects {
            ProjectState::Loading => {
                centered_message("projects-loading", "Loading projects…".to_owned(), muted)
                    .into_any_element()
            }
            ProjectState::Error(error) => {
                view_error("projects-error", error.clone(), cx, |this, window, cx| {
                    this.load_projects(window, cx);
                })
            }
            ProjectState::Loaded(projects) => {
                let visible = self.visible_projects(Some(cx));
                let mut rows: Vec<AnyElement> = Vec::new();
                if let Some(warning) = &projects.warning {
                    rows.push(
                        div()
                            .id("projects-warning")
                            .test_support()
                            .aria_label(warning.clone())
                            .px_3()
                            .py_1()
                            .text_xs()
                            .text_color(danger)
                            .child(warning.clone())
                            .into_any_element(),
                    );
                }
                if let Some(message) = &self.project_message {
                    rows.push(line("project-message", message.clone(), muted));
                }
                if projects.is_empty() {
                    rows.push(self.projects_empty(cx));
                } else if visible.is_empty() {
                    rows.push(
                        centered_hint_message(
                            "projects-no-match",
                            "No project matches".to_owned(),
                            "Try another search.".to_owned(),
                            cx,
                            Vec::new(),
                        )
                        .into_any_element(),
                    );
                }
                for (position, &slot) in visible.iter().enumerate() {
                    rows.push(self.project_row(
                        slot,
                        position,
                        self.project_selected == position,
                        cx,
                    ));
                }
                div()
                    .id("project-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .map(|area| self.scroll_area(area, "project-list"))
                    .children(rows)
                    .into_any_element()
            }
        };

        div()
            .id("projects-view")
            .test_support()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("projects-header")
                    .test_support()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    // The same flush 32px bar as every view: the search fills it edge
                    // to edge and a hairline seam separates it from the actions. A
                    // narrow pane wraps the actions under the search, never clips them.
                    .min_h(rems(scale::BAR))
                    .flex_shrink_0()
                    .bg(background)
                    .border_b_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_1()
                            .min_w(rems(scale::FIELD))
                            .h(rems(scale::BAR))
                            .flex()
                            .items_center()
                            // The seam rides the search edge so it disappears with the
                            // wrap instead of standing alone at the actions' start.
                            .border_r_1()
                            .border_color(border)
                            .child(
                                Input::new(&self.project_search)
                                    .appearance(false)
                                    .cleanable(true)
                                    .small()
                                    .prefix(Icon::new(IconName::Search).text_color(muted)),
                            ),
                    )
                    .child(
                        div()
                            .h(rems(scale::BAR))
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .ml_auto()
                            .child(
                                Button::new("project-new")
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(IconName::Plus))
                                    .label("New project")
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.open_entry_prompt(
                                            PaletteMode::NewProject,
                                            None,
                                            None,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("project-use-folder")
                                    .ghost()
                                    .small()
                                    .label("Use folder as project")
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.open_entry_prompt(
                                            PaletteMode::UseFolder,
                                            None,
                                            None,
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            .child(body)
            .into_any_element()
    }

    fn projects_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        centered_hint_message(
            "projects-empty",
            "No projects".to_owned(),
            "A folder with a .git is a project; add any other folder with Use folder as project."
                .to_owned(),
            cx,
            Vec::new(),
        )
        .into_any_element()
    }

    /// One row of the Projects list: title, open tasks and next due, last activity,
    /// repository mark, and a flag for a folder that is gone.
    fn project_row(
        &self,
        slot: usize,
        position: usize,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ProjectState::Loaded(projects) = &self.projects else {
            return div().into_any_element();
        };
        let Some(project) = projects.get(slot) else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let selected_background = theme.list_active;
        let hover_background = theme.list_hover;
        let title = project.title.clone();
        let folder = project.folder.clone();
        let mut parts = Vec::new();
        if project.missing {
            parts.push("missing".to_owned());
        } else {
            // A failed task load omits the count instead of claiming zero.
            if matches!(self.tasks, TaskList::Loaded(_)) && !project.is_repo {
                let (open, next) = projects.open_tasks(slot, &self.tasks);
                if open > 0 {
                    parts.push(format!("{open} open"));
                }
                if let Some(next) = next {
                    parts.push(format!("next {}", dated_short_date(&next, &super::today())));
                }
            }
            // Labelled, or `next 12 Dec - 13 Dec` reads as a date range.
            if let Some(when) = project.last_activity.and_then(activity_label) {
                parts.push(format!("edited {when}"));
            }
            if project.repo.is_some() {
                parts.push("repository".to_owned());
            }
        }
        if let Some(path) = projects.row_path(slot) {
            parts.push(path);
        }
        let detail = parts.join(" - ");
        let label = if detail.is_empty() {
            title.clone()
        } else {
            format!("{title} - {detail}")
        };
        let missing = project.missing;
        let open_folder = folder.clone();
        let menu_folder = folder.clone();
        let shell = cx.entity().downgrade();
        div()
            .id(format!("project-{position}"))
            .role(Role::ListItem)
            .aria_selected(selected)
            .aria_label(label)
            .test_support()
            .flex_shrink_0()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .h(rems(scale::ROW))
            .px_3()
            .cursor_pointer()
            .overflow_hidden()
            .text_color(foreground)
            .when(selected, |row| row.bg(selected_background))
            .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.project_selected = position;
                this.open_project_folder(&open_folder, window, cx);
            }))
            .context_menu(move |menu, _, _| {
                let open = shell.clone();
                let reveal = shell.clone();
                let remove = shell.clone();
                let open_folder = menu_folder.clone();
                let reveal_folder = menu_folder.clone();
                let remove_folder = menu_folder.clone();
                menu.item(
                    PopupMenuItem::new("Open project").on_click(move |_, window, cx| {
                        let _ = open.update(cx, |this, cx| {
                            this.open_project_folder(&open_folder, window, cx);
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new("Reveal in file manager").on_click(move |_, _, cx| {
                        let _ = reveal.update(cx, |this, cx| this.reveal_entry(&reveal_folder, cx));
                    }),
                )
                .item(
                    PopupMenuItem::new("Remove project").on_click(move |_, window, cx| {
                        let _ = remove.update(cx, |this, cx| {
                            this.open_remove_project_prompt(&remove_folder, window, cx);
                        });
                    }),
                )
            })
            .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
            .when(!detail.is_empty(), |row| {
                row.child(
                    div()
                        .flex_none()
                        .max_w(relative(0.6))
                        .truncate()
                        .text_xs()
                        .text_color(if missing { danger } else { muted })
                        .child(detail),
                )
            })
            .into_any_element()
    }

    /// The project hub: one scrolling column per project (D-0046).
    pub(super) fn project_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (muted, danger) = {
            let theme = cx.theme();
            (theme.muted_foreground, theme.danger_foreground)
        };

        let Some(project) = self.open_project_ref() else {
            let label = if matches!(self.projects, ProjectState::Loading) {
                "Loading project…"
            } else {
                "No project open"
            };
            return centered_message("project-missing", label.to_owned(), muted).into_any_element();
        };

        let header = self.project_header(project, cx);
        let mut body: Vec<AnyElement> = Vec::new();
        if project.missing {
            body.push(line(
                "project-folder-missing",
                format!(
                    "The folder {} is gone. Remove the project to clear it.",
                    project.folder
                ),
                danger,
            ));
        } else {
            body.push(self.project_overview(window, project, cx));
            if !project.is_repo {
                body.push(self.project_progress(project, cx));
                body.push(
                    div()
                        .flex()
                        .flex_col()
                        .children(self.project_tasks(cx))
                        .into_any_element(),
                );
            }
            body.push(
                div()
                    .flex()
                    .flex_col()
                    .children(self.project_events(project, cx))
                    .into_any_element(),
            );
            body.push(self.project_recent(project, cx));
            body.push(self.project_repo_row(project, cx));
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
                    // Per project, so opening another project starts at the top.
                    .id(format!("project-body-{}", project.folder))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .py_3()
                    .map(|area| self.scroll_area(area, format!("project-body-{}", project.folder)))
                    .children(body),
            )
            .into_any_element()
    }

    /// The description (edited through the one-line prompt, like every one-line
    /// entry) and the folder's `README.md`, rendered read-only.
    fn project_overview(
        &self,
        window: &Window,
        project: &FolderProject,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let hover = theme.list_hover;
        let folder = project.folder.clone();
        let description = project.description.clone();
        let (text, color) = match &description {
            Some(text) => (text.clone(), foreground),
            None => ("Add a short description".to_owned(), muted),
        };
        let current = description.clone();
        let mut section = div()
            .id("project-overview")
            .test_support()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .child(
                div()
                    .id("project-description")
                    .test_support()
                    .aria_label(text.clone())
                    .cursor_pointer()
                    .text_sm()
                    .text_color(color)
                    .hover(move |row| row.bg(hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_entry_prompt(
                            PaletteMode::ProjectDescription,
                            Some(folder.clone()),
                            current.clone(),
                            window,
                            cx,
                        );
                    }))
                    .child(text),
            );
        if let Some((_, state)) = self
            .hub_readme
            .as_ref()
            .filter(|(path, _)| path == &join_path(Some(&project.folder), "README.md"))
        {
            section = section.child(
                div()
                    .id("project-readme")
                    .test_support()
                    .max_h(rems(scale::X8 * 2.))
                    .overflow_hidden()
                    .child(TextView::new(state).style(preview_style(
                        rems(scale::NOTE_TEXT).to_pixels(window.rem_size()),
                    ))),
            );
        }
        section.into_any_element()
    }

    /// `n of m tasks closed` with a bar, and the next due open task.
    fn project_progress(&self, project: &FolderProject, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let track = theme.border;
        let TaskList::Loaded(tasks) = &self.tasks else {
            return div().into_any_element();
        };
        let owned: Vec<&TaskRecord> = tasks
            .iter()
            .filter(|task| self.project_owns(project, &task.path))
            .collect();
        let total = owned.len();
        let done = owned
            .iter()
            .filter(|task| task.status != TaskStatus::Todo.as_str())
            .count();
        if total == 0 {
            return div().into_any_element();
        }
        let next = owned
            .iter()
            .filter(|task| task.status == TaskStatus::Todo.as_str())
            .filter_map(|task| Some((task_day(task)?.to_owned(), task.title.clone())))
            .min();
        // Cancelled tasks count as closed, the word the status bar uses for the same number.
        let mut label = format!("{done} of {total} tasks closed");
        if let Some((due, title)) = next {
            label.push_str(&format!(
                " - next: {title} ({})",
                dated_short_date(&due, &super::today())
            ));
        }
        div()
            .id("project-progress")
            .test_support()
            .aria_label(label.clone())
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            // One line, truncated: a long next-task title must not wrap the section.
            .child(div().truncate().text_xs().text_color(muted).child(label))
            .child(
                div().h(rems(scale::MARK)).w_full().bg(track).child(
                    div()
                        .h_full()
                        .w(relative(done as f32 / total as f32))
                        // Progress is a fact, not state: the accent stays for focus and today.
                        .bg(muted),
                ),
            )
            .into_any_element()
    }

    /// The last notes edited under the folder: where was I.
    fn project_recent(&self, project: &FolderProject, cx: &mut Context<Self>) -> AnyElement {
        if project.recent.is_empty() {
            return div().into_any_element();
        }
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let hover = theme.list_hover;
        let mut rows = vec![section_heading(
            "project-recent-heading",
            "Recent notes".to_owned(),
            None,
            muted,
        )];
        for (index, path) in project.recent.iter().enumerate() {
            let open = path.clone();
            let name = note_name(path).to_owned();
            let rest = path
                .strip_prefix(&project.folder)
                .and_then(|rest| rest.strip_prefix('/'))
                .and_then(|rest| rest.rsplit_once('/').map(|(parent, _)| parent.to_owned()));
            rows.push(
                div()
                    .id(format!("project-recent-{index}"))
                    .role(Role::ListItem)
                    .aria_label(name.clone())
                    .test_support()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(rems(scale::ROW))
                    .px_3()
                    .cursor_pointer()
                    .text_color(foreground)
                    .hover(move |row| row.bg(hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_vault_note(&open, window, cx);
                    }))
                    .child(div().min_w_0().truncate().text_sm().child(name))
                    .when_some(rest, |row, rest| {
                        row.child(
                            div()
                                .flex_none()
                                .truncate()
                                .text_xs()
                                .text_color(muted)
                                .child(rest),
                        )
                    })
                    .into_any_element(),
            );
        }
        div().flex().flex_col().children(rows).into_any_element()
    }

    /// Upcoming events linked to the project folder or anything under it.
    ///
    /// The section is absent when there is nothing ahead: an empty "No events"
    /// line would take space from the work rows without saying anything.
    fn project_events(&self, project: &FolderProject, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;

        match &self.calendar_data {
            CalendarLoad::Loading => Vec::new(),
            CalendarLoad::Error(error) => vec![
                section_heading("project-events-heading", "Events".to_owned(), None, muted),
                sidebar_error(
                    "project-events-error",
                    error.clone(),
                    cx,
                    |this, window, cx| this.load_calendar(window, cx),
                ),
            ],
            CalendarLoad::Loaded(data) => {
                let items: Vec<_> = data
                    .next_per_event(jiff::ZonedDateTime::now().datetime(), |item| {
                        item.link
                            .as_deref()
                            .is_some_and(|link| self.project_owns(project, link))
                    })
                    .into_iter()
                    .take(5)
                    .collect();
                if items.is_empty() {
                    return Vec::new();
                }
                let mut rows = vec![section_heading(
                    "project-events-heading",
                    "Events".to_owned(),
                    None,
                    muted,
                )];
                for (index, item) in items.into_iter().enumerate() {
                    rows.push(self.project_event_row(index, item, project, cx));
                }
                rows
            }
        }
    }

    fn project_event_row(
        &self,
        index: usize,
        item: &crate::calendar_view::CalendarItem,
        project: &FolderProject,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let hover = theme.list_hover;
        let when = format!(
            "{} - {}",
            crate::calendar_view::day_date(item.start),
            item.time.as_deref().unwrap_or("all-day")
        );
        let label = format!("{when} - {}", item.summary);
        let name = item.name.clone();
        let uid = item.uid.clone();
        let menu_name = name.clone();
        let menu_uid = uid.clone();
        let date = item.start;
        let link = item
            .link
            .as_deref()
            .filter(|link| *link != project.folder)
            .map(crate::calendar_view::link_label);
        div()
            .id(format!("project-event-{index}"))
            .role(Role::ListItem)
            .aria_label(label)
            .test_support()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .h(rems(scale::ROW))
            .px_3()
            .cursor_pointer()
            .overflow_hidden()
            .text_color(foreground)
            .hover(move |row| row.bg(hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_project_event(name.clone(), uid.clone(), date, window, cx);
            }))
            .context_menu({
                let shell = cx.entity().downgrade();
                move |menu, _, _| {
                    let shell = shell.clone();
                    let name = menu_name.clone();
                    let uid = menu_uid.clone();
                    menu.item(
                        PopupMenuItem::new("Edit event").on_click(move |_, window, cx| {
                            let _ = shell.update(cx, |this, cx| {
                                this.open_project_event(
                                    name.clone(),
                                    uid.clone(),
                                    date,
                                    window,
                                    cx,
                                );
                            });
                        }),
                    )
                }
            })
            .child(div().flex_none().text_xs().text_color(muted).child(when))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .child(item.summary.clone()),
            )
            .when_some(link, |row, link| {
                row.child(
                    div()
                        .flex_none()
                        .max_w(rems(scale::X8))
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(link),
                )
            })
            .into_any_element()
    }

    pub(super) fn new_project_event(
        &mut self,
        folder: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_calendar(window, cx);
        self.calendar_today(cx);
        self.new_calendar_event_with_link((!folder.is_empty()).then_some(folder), window, cx);
    }

    pub(super) fn open_project_event(
        &mut self,
        name: String,
        uid: String,
        date: jiff::civil::Date,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_calendar(window, cx);
        self.select_calendar_day(date, cx);
        self.edit_calendar_event(&name, uid, window, cx);
    }

    fn project_header(&self, project: &FolderProject, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let border = theme.border;
        let background = theme.background;
        let title = project.title.clone();
        // A top-level folder's path repeats its title, so show the path only
        // when it adds a parent.
        let path = project.folder.contains('/').then(|| project.folder.clone());
        let folder = project.folder.clone();
        let note_target = Some(folder.clone());
        let event_folder = folder.clone();
        let reveal_folder = folder.clone();
        let remove_folder = folder;
        let missing = project.missing;

        let mut actions = div()
            .flex()
            .items_center()
            .justify_end()
            .flex_wrap()
            .gap_1()
            .ml_auto()
            .min_w_0();
        if !missing {
            actions = actions
                .child(
                    Button::new("project-new-note")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::Plus))
                        .label("New note")
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_entry_prompt(
                                PaletteMode::NewNote,
                                note_target.clone(),
                                None,
                                window,
                                cx,
                            );
                        })),
                )
                .child(
                    Button::new("project-new-task")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::Plus))
                        .label("New task")
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.open_capture_prompt(window, cx);
                        })),
                )
                .child(
                    Button::new("project-new-event")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::Plus))
                        .label("New event")
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.new_project_event(event_folder.clone(), window, cx);
                        })),
                )
                .child(
                    Button::new("project-reveal")
                        .ghost()
                        .small()
                        .label("Reveal")
                        .accessibility_label("Reveal in file manager")
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.reveal_entry(&reveal_folder, cx);
                        })),
                );
        }
        // A folder that is gone has nothing else to offer; an existing project's
        // Remove lives in the list's row menu and the palette. The tab's own close
        // control closes the hub, as it does every view.
        if missing {
            actions = actions.child(
                Button::new("project-remove")
                    .ghost()
                    .small()
                    .label("Remove project")
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_remove_project_prompt(&remove_folder, window, cx);
                    })),
            );
        }

        div()
            .id("project-header")
            .test_support()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .min_h(rems(scale::BAR))
            .py_1()
            .px_3()
            .flex_shrink_0()
            .bg(background)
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
                            .small()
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
                            .aria_label(title.clone())
                            // The hub's own name outranks the path: the path gives
                            // way first, and the name elides only past that.
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(foreground)
                            .child(title),
                    )
                    .when_some(path, |row, path| {
                        row.child(
                            div()
                                .id("project-path")
                                .test_support()
                                .aria_label(path.clone())
                                .min_w_0()
                                .flex_shrink(20.)
                                .truncate()
                                .text_xs()
                                .text_color(muted)
                                .child(path),
                        )
                    }),
            )
            .child(actions)
            .into_any_element()
    }

    /// The repository: its path and Open. A repository project cannot be re-linked or
    /// unlinked (it is its own repo); a plain project can link one elsewhere.
    fn project_repo_row(&self, project: &FolderProject, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let is_repo = project.is_repo;
        let mut section = div()
            .id("project-repository")
            .test_support()
            .flex()
            .flex_col()
            .gap_1()
            .px_3();

        let row: Option<AnyElement> = if let Some(declared) = project.repo.as_deref() {
            let shell = cx.entity().downgrade();
            Some(
                div()
                    .id("project-repo")
                    .test_support()
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(rems(scale::ROW))
                    .child(
                        Icon::default()
                            .path("icons/git-branch.svg")
                            .size(rems(scale::ICON))
                            .text_color(muted),
                    )
                    .child(
                        div()
                            .id("project-repo-path")
                            .test_support()
                            .aria_label(declared.to_owned())
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(declared.to_owned()),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("project-open-repo")
                            .ghost()
                            .small()
                            .label("Open")
                            .accessibility_label("Open repository")
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.open_repository(cx);
                            })),
                    )
                    .context_menu(move |menu, _, _| {
                        // A repository project is its own repo: nothing to change.
                        if is_repo {
                            return menu;
                        }
                        let change = shell.clone();
                        let remove = shell.clone();
                        menu.item(PopupMenuItem::new("Change repository…").on_click(
                            move |_, window, cx| {
                                let _ =
                                    change.update(cx, |this, cx| this.link_repository(window, cx));
                            },
                        ))
                        .item(
                            PopupMenuItem::new("Remove repository").on_click(
                                move |_, window, cx| {
                                    let _ = remove
                                        .update(cx, |this, cx| this.remove_repository(window, cx));
                                },
                            ),
                        )
                    })
                    .into_any_element(),
            )
        } else if !is_repo {
            Some(
                div()
                    .id("project-no-repo")
                    .test_support()
                    .flex()
                    .items_center()
                    .h(rems(scale::ROW))
                    .child(
                        Button::new("project-link-repo")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Plus))
                            .label("Link repository")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.link_repository(window, cx);
                            })),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };
        section = section.children(row);
        let state = self
            .repo_status
            .as_ref()
            .filter(|(folder, _)| *folder == project.folder)
            .map(|(_, state)| state);
        match state {
            Some(RepoLoad::Loading) => {
                section = section.child(line(
                    "project-repo-state",
                    "Reading repository…".to_owned(),
                    muted,
                ));
            }
            Some(RepoLoad::Error(error)) => {
                section = section.child(line("project-repo-state", error.clone(), danger));
            }
            Some(RepoLoad::Loaded(snapshot)) => {
                section = section.child(line("project-repo-state", repo_summary(snapshot), muted));
                for (index, commit) in snapshot.commits.iter().enumerate() {
                    let text = format!("{} {}", commit.id, commit.summary);
                    section = section.child(
                        div()
                            .id(format!("project-repo-commit-{index}"))
                            .test_support()
                            .aria_label(text.clone())
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(text),
                    );
                }
            }
            None => {}
        }
        if let Some(message) = &self.repo_message {
            section = section.child(
                div()
                    .id("project-repo-message")
                    .test_support()
                    .aria_label(message.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(message.clone()),
            );
        }
        div()
            .flex()
            .flex_col()
            .child(section_heading(
                "project-repository-heading",
                "Repository".to_owned(),
                None,
                muted,
            ))
            .child(section)
            .into_any_element()
    }

    fn project_tasks(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let visible = self.project_task_indices();
        let open = visible.len();
        let label = if open == 0 {
            "Tasks".to_owned()
        } else {
            format!("Tasks - {open} open")
        };
        let mut rows = vec![section_heading("project-tasks-heading", label, None, muted)];
        if let Some(message) = &self.task_message {
            rows.push(
                div()
                    .id("project-task-message")
                    .test_support()
                    .aria_label(message.clone())
                    .px_3()
                    .text_xs()
                    .text_color(danger)
                    .child(message.clone())
                    .into_any_element(),
            );
        }
        match &self.tasks {
            TaskList::Loading => rows.push(line(
                "project-tasks-loading",
                "Loading tasks…".to_owned(),
                muted,
            )),
            TaskList::Error(error) => rows.push(sidebar_error(
                "project-task-error",
                error.clone(),
                cx,
                |this, window, cx| this.load_projects(window, cx),
            )),
            TaskList::Loaded(_) => {
                if visible.is_empty() {
                    rows.push(line("project-no-tasks", "No open tasks".to_owned(), muted));
                }
                for index in visible {
                    rows.push(self.task_item_row(index, false, cx));
                }
            }
        }
        rows
    }
}

/// "12 Dec" for the last edit under a project, in local time.
fn activity_label(when: std::time::SystemTime) -> Option<String> {
    let stamp = jiff::Timestamp::try_from(when).ok()?;
    Some(
        stamp
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .strftime("%-d %b")
            .to_string(),
    )
}

/// A section heading inside the hub: 12px like the Tasks group headers, with an
/// optional muted fact at the trailing edge.
fn section_heading(
    id: &'static str,
    label: String,
    trailing: Option<AnyElement>,
    color: Hsla,
) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap_2()
        .px_3()
        .pb_1()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(color)
                .child(label),
        )
        .children(trailing)
        .into_any_element()
}

/// Commits the hub lists under the repository row.
const REPO_COMMITS: usize = 3;

/// `main - 3 changed - 1 ahead - 2 behind`; clean and level parts are omitted.
pub(super) fn repo_summary(snapshot: &app_git::RepoSnapshot) -> String {
    let dirty = snapshot.staged + snapshot.unstaged + snapshot.untracked + snapshot.conflicted;
    let mut parts = vec![
        snapshot
            .branch
            .clone()
            .unwrap_or_else(|| "detached".to_owned()),
    ];
    parts.push(if dirty == 0 {
        "clean".to_owned()
    } else {
        format!("{dirty} changed")
    });
    if snapshot.ahead > 0 {
        parts.push(format!("{} ahead", snapshot.ahead));
    }
    if snapshot.behind > 0 {
        parts.push(format!("{} behind", snapshot.behind));
    }
    parts.join(" - ")
}

fn line(id: &'static str, label: String, color: Hsla) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .aria_label(label.clone())
        .px_3()
        .text_xs()
        .text_color(color)
        .child(label)
        .into_any_element()
}
