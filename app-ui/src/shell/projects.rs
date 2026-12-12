//! Project folders: the index, the work surface and its actions.

use super::*;

use gpui_kit::PathPromptOptions;

/// Where a new project folder goes; created on demand.
const PROJECTS_DIR: &str = "Projects";

impl Projects {
    pub(super) fn new(list: ProjectList) -> Self {
        let mut titles: BTreeMap<String, usize> = BTreeMap::new();
        for project in &list.folders {
            *titles.entry(project.title.to_lowercase()).or_default() += 1;
        }
        Self {
            folders: list.folders,
            titles,
            errors: list.errors,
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

    pub(super) fn by_path(&self, path: &str) -> Option<&FolderProject> {
        self.folders.iter().find(|project| project.path == path)
    }

    pub(super) fn position(&self, path: &str) -> Option<usize> {
        self.folders.iter().position(|project| project.path == path)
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

    pub(super) fn open_tasks(&self, index: usize, tasks: &TaskList) -> usize {
        let Some(project) = self.get(index) else {
            return 0;
        };
        let TaskList::Loaded(tasks) = tasks else {
            return 0;
        };
        tasks
            .iter()
            .filter(|task| {
                task.status == TaskStatus::Todo.as_str() && task_in_project(task, project)
            })
            .count()
    }
}

impl Projects {
    /// The project that owns a vault path: the longest project folder containing it.
    ///
    /// This is the one project lookup. The Tasks chip and grouping, a task row's
    /// project, and the capture and link code all resolve through it, so when the
    /// registry replaces the marker (M15-007) only this function reads differently.
    pub(super) fn owner(&self, path: &str) -> Option<usize> {
        self.folders
            .iter()
            .enumerate()
            .filter(|(_, project)| project.folder.is_empty() || in_entry(path, &project.folder))
            .max_by_key(|(_, project)| project.folder.len())
            .map(|(slot, _)| slot)
    }

    /// The project folder that owns `path`, as a project.
    pub(super) fn containing(&self, path: &str) -> Option<&FolderProject> {
        self.get(self.owner(path)?)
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
                id: project.path.clone(),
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

pub(super) fn task_in_project(task: &TaskRecord, project: &FolderProject) -> bool {
    project.folder.is_empty() || in_entry(&task.path, &project.folder)
}

impl Shell {
    /// Create the `Projects/<name>` folder and marker, then open its page.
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
        let folder = format!("{PROJECTS_DIR}/{name}");
        let result = {
            let Some(view) = self.vault.as_ref() else {
                self.close_palette(window, cx);
                return;
            };
            app_projects::create(&view.vault, &folder)
        };
        match result {
            Ok(marker) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                self.reload_tree();
                self.project_message = None;
                self.open_project_tab(&marker);
                self.pane = SidebarPane::Projects;
                self.load_projects(window, cx);
                self.load_calendar(window, cx);
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Err(error) => {
                self.entry_message = Some(error.to_string());
                cx.notify();
            }
        }
    }

    /// Turn an existing vault folder into a project in place and open its page.
    pub(super) fn use_folder_as_project(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let folder = folder.trim().replace('\\', "/");
        let folder = folder.trim_matches('/');
        if !valid_entry_name(folder) {
            self.entry_message =
                Some("Enter an existing folder path without dot-prefixed segments.".to_owned());
            cx.notify();
            return;
        }
        if let Some(issue) = self.prompt_guard() {
            self.entry_message = Some(issue);
            cx.notify();
            return;
        }
        let Some(view) = self.vault.as_ref() else {
            self.close_palette(window, cx);
            return;
        };
        if view
            .folders
            .binary_search_by(|f| f.as_str().cmp(folder))
            .is_err()
            && !view.vault.root().join(folder).is_dir()
        {
            self.entry_message = Some(format!("Folder {folder} was not found in the vault."));
            cx.notify();
            return;
        }
        let result = app_projects::create(&view.vault, folder);
        match result {
            Ok(marker) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                self.reload_tree();
                self.project_message = None;
                self.open_project_tab(&marker);
                self.pane = SidebarPane::Projects;
                self.load_projects(window, cx);
                self.load_calendar(window, cx);
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Err(error) => {
                self.entry_message = Some(error.to_string());
                cx.notify();
            }
        }
    }

    /// Whether the folder holds a project marker; the tree and its menu use it.
    pub(super) fn folder_is_project(&self, folder: &str) -> bool {
        let marker = join_path(Some(folder), app_projects::MARKER);
        self.vault
            .as_ref()
            .is_some_and(|view| view.notes.binary_search(&marker).is_ok())
    }

    /// Whether the folder menu should offer Use as project: the folder exists and is
    /// neither a project nor inside one.
    pub(super) fn can_use_as_project(&self, folder: &str) -> bool {
        let Some(view) = &self.vault else {
            return false;
        };
        if view
            .folders
            .binary_search_by(|f| f.as_str().cmp(folder))
            .is_err()
        {
            return false;
        }
        // A marker below this folder would be nested and ignored by the loader.
        if view.notes.iter().any(|note| {
            app_projects::marker_folder(note).is_some_and(|marked| in_entry(marked, folder))
        }) {
            return false;
        }
        let root = view.vault.root();
        let mut ancestor = folder;
        loop {
            if root.join(ancestor).join(app_projects::MARKER).is_file() {
                return false;
            }
            if ancestor.is_empty() {
                break;
            }
            ancestor = ancestor.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
        true
    }

    /// Open the native folder picker and write the chosen repository into the marker.
    pub(super) fn link_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.open_project_ref() else {
            self.repo_message = Some("Open a project first.".to_owned());
            cx.notify();
            return;
        };
        let marker = project.path.clone();
        self.repo_message = None;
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
                    // The page can change while the native picker is open; only the
                    // project that opened it may receive the result.
                    if let Some(path) = paths.into_iter().next()
                        && shell
                            .open_project_ref()
                            .is_some_and(|project| project.path == marker)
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

    /// Remove the `repo:` key and reload the page.
    pub(super) fn remove_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_project_repo(None, window, cx);
    }

    /// Hand the declared repository's resolved path to the OS file manager.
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
        if !path.is_dir() {
            self.repo_message = Some(format!("No repository at {}", path.display()));
            cx.notify();
            return;
        }
        self.repo_message = None;
        cx.open_url(&file_url(&path));
        cx.notify();
    }

    /// Write or clear `repo:` in the open folder project's marker.
    ///
    /// A picked folder must resolve to a git repository before anything is written.
    // shortcut: git discovery runs on the UI thread for one picker result; move it
    // to the background executor if linking a huge repository becomes noticeable.
    pub(super) fn set_project_repo(
        &mut self,
        repo: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.open_project_ref() else {
            self.repo_message = Some("Open a project first.".to_owned());
            cx.notify();
            return;
        };
        let marker = project.path.clone();
        if self.dirty_tab(&marker, cx).is_some() {
            self.repo_message = Some(UNSAVED_REPO.to_owned());
            cx.notify();
            return;
        }
        let value = match repo {
            Some(path) => {
                if app_git::snapshot(&path, 1).is_err() {
                    self.repo_message = Some(format!("Not a git repository: {}", path.display()));
                    cx.notify();
                    return;
                }
                let Some(root) = self
                    .vault
                    .as_ref()
                    .map(|view| view.vault.root().to_path_buf())
                else {
                    return;
                };
                Some(app_projects::repo_value(&root, &path))
            }
            None => None,
        };
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let disk = match vault.read_note(&marker) {
            Ok(content) => content,
            Err(error) => {
                self.repo_message = Some(error.to_string());
                cx.notify();
                return;
            }
        };
        let text = app_core::frontmatter::set_string(&disk.text, "repo", value.as_deref());
        if text == disk.text {
            self.repo_message = None;
            cx.notify();
            return;
        }
        match vault.write_note(&marker, &text) {
            Ok(hash) => {
                self.repo_message = None;
                self.apply_tab_text(&marker, NoteContent { text, hash }, window, cx);
                self.rebuild_tree();
                self.load_projects(window, cx);
            }
            Err(error) => self.repo_message = Some(error.to_string()),
        }
        cx.notify();
    }

    /// Every command, plus the actions the open project adds.
    pub(super) fn command_list(&self) -> Vec<(&'static str, CommandId)> {
        let mut commands = COMMANDS.to_vec();
        let Some(project) = self.open_project_ref() else {
            return commands;
        };
        commands.push(("New note in project", CommandId::ProjectNewNote));
        commands.push(("New task in project", CommandId::ProjectNewTask));
        if project.repo.is_none() {
            commands.push(("Link repository", CommandId::LinkRepository));
        } else {
            commands.push(("Change repository", CommandId::ChangeRepository));
            commands.push(("Remove repository", CommandId::RemoveRepository));
        }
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
        if let Some(index) = self
            .selected_project()
            .and_then(|marker| self.project_index(marker))
        {
            self.repo_message = None;
            self.close_view_tab(index, window, cx);
        } else {
            self.show_projects(window, cx);
        }
    }

    pub(super) fn project_count(&self) -> usize {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.len(),
            _ => 0,
        }
    }

    pub(super) fn project_at(&self, index: usize) -> Option<&FolderProject> {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.get(index),
            _ => None,
        }
    }

    pub(super) fn open_project_ref(&self) -> Option<&FolderProject> {
        let path = self.project_marker()?;
        match &self.projects {
            ProjectState::Loaded(projects) => projects.by_path(path),
            _ => None,
        }
    }

    pub(super) fn clamp_project_state(&mut self) {
        let count = self.project_count();
        if count == 0 {
            self.project_selected = 0;
            self.close_missing_project();
        } else {
            self.project_selected = self.project_selected.min(count - 1);
            match self.open_project_ref().map(|project| project.path.clone()) {
                Some(path) => {
                    if let Some(index) = self.project_position(&path) {
                        self.project_selected = index;
                    }
                }
                None => self.close_missing_project(),
            }
        }
        self.clamp_task_selection();
    }

    fn project_position(&self, path: &str) -> Option<usize> {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.position(path),
            _ => None,
        }
    }

    /// Drop a page whose folder is gone; the list stays usable.
    fn close_missing_project(&mut self) {
        // A page whose project is gone: close it, and say so when it was on screen.
        let Some(marker) = self.project_marker().map(str::to_owned) else {
            return;
        };
        let Some(index) = self.project_index(&marker) else {
            return;
        };
        if let Some(was_showing) = self.drop_view_tab(index) {
            self.repo_message = None;
            if was_showing {
                self.project_message = Some("Project not found".to_owned());
            }
        }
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

    /// Open task indices belonging to the open project, in `sort_tasks` order.
    pub(super) fn project_task_indices(&self) -> Vec<usize> {
        let Some(project) = self.open_project_ref() else {
            return Vec::new();
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return Vec::new();
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| {
                task.status == TaskStatus::Todo.as_str() && task_in_project(task, project)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Every closed task in the open project; done and cancelled both count.
    pub(super) fn project_closed_count(&self) -> usize {
        let Some(project) = self.open_project_ref() else {
            return 0;
        };
        let TaskList::Loaded(tasks) = &self.tasks else {
            return 0;
        };
        tasks
            .iter()
            .filter(|task| {
                task.status != TaskStatus::Todo.as_str() && task_in_project(task, project)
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

    /// Enter in the Projects pane: open the selected project's page.
    pub(super) fn open_project(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.project_at(index) else {
            return;
        };
        let path = project.path.clone();
        self.project_selected = index;
        self.open_project_tab(&path);
        self.project_message = None;
        self.repo_message = None;
        self.clamp_task_selection();
        self.load_calendar(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The project folder containing `folder`, read from disk when the list is not
    /// loaded yet. Nested markers are ignored by the loader, so the outermost marker
    /// is the project that owns the path.
    pub(super) fn nearest_project_folder(&self, folder: &str) -> Option<String> {
        let folder = folder.trim_matches('/');
        if let ProjectState::Loaded(projects) = &self.projects
            && let Some(project) = projects.containing(folder)
        {
            return Some(project.folder.clone());
        }
        let root = &self.vault.as_ref()?.vault.root();
        let mut folder = folder;
        let mut found = None;
        loop {
            let marker = if folder.is_empty() {
                app_projects::MARKER.to_owned()
            } else {
                format!("{folder}/{}", app_projects::MARKER)
            };
            if root.join(marker).is_file() {
                found = Some(folder.to_owned());
            }
            if folder.is_empty() {
                return found;
            }
            folder = folder.rsplit_once('/').map_or("", |(parent, _)| parent);
        }
    }

    /// Open a project from the Notes tree: its folder may not be in the list yet.
    pub(super) fn open_project_folder(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let marker = join_path(Some(folder), app_projects::MARKER);
        self.open_project_tab(&marker);
        self.project_message = None;
        self.repo_message = None;
        self.pane = SidebarPane::Projects;
        self.load_projects(window, cx);
        self.load_calendar(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// `e` on the page: open the marker note.
    pub(super) fn open_project_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.open_project_ref().map(|project| project.path.clone()) else {
            return;
        };
        self.open_vault_note(&path, window, cx);
    }

    /// Enter on a page task: open its source note.
    pub(super) fn open_project_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clamp_task_selection();
        // Clamping an empty project to 0 would still hit another project's row,
        // so only a task this project shows may open.
        if !self.project_task_indices().contains(&self.task_selected) {
            return;
        }
        let Some(path) = (match &self.tasks {
            TaskList::Loaded(tasks) => tasks.get(self.task_selected).map(|task| task.path.clone()),
            _ => None,
        }) else {
            return;
        };
        self.open_vault_note(&path, window, cx);
    }

    /// `‹ Projects`: back to the project list and close the view tab.
    pub(super) fn leave_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .selected_project()
            .and_then(|marker| self.project_index(marker))
        else {
            return;
        };
        self.drop_view_tab(index);
        self.repo_message = None;
        self.pane = SidebarPane::Projects;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Escape or the tab close control: return to the previous note tab.
    pub(super) fn close_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .selected_project()
            .and_then(|marker| self.project_index(marker))
        else {
            return;
        };
        self.repo_message = None;
        self.close_view_tab(index, window, cx);
    }

    pub(super) fn project_content(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;

        let Some(project) = self.open_project_ref() else {
            let label = if matches!(self.projects, ProjectState::Loading) {
                "Loading project…"
            } else {
                "No project open"
            };
            return centered_message("project-missing", label.to_owned(), muted).into_any_element();
        };

        let header = self.project_header(project, cx);
        // The repository is context, the tasks are the work, the events are the
        // plan: identity first, then the two lists, rows contiguous inside a
        // section and only the sections take a gap.
        let body: Vec<AnyElement> = vec![
            self.project_repo_row(project, cx),
            div()
                .flex()
                .flex_col()
                .children(self.project_tasks(cx))
                .into_any_element(),
            div()
                .flex()
                .flex_col()
                .children(self.project_events(project, cx))
                .into_any_element(),
        ];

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
                    .id(format!("project-body-{}", project.path))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .py_3()
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }

    /// Upcoming events linked to the project folder or anything under it.
    ///
    /// The section is absent when there is nothing ahead: an empty "No events"
    /// line would take space from the work rows without saying anything.
    fn project_events(&self, project: &FolderProject, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let today = jiff::ZonedDateTime::now().date();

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
                    .items
                    .iter()
                    .filter(|item| item.last >= today)
                    .filter(|item| {
                        item.link.as_deref().is_some_and(|link| {
                            project.folder.is_empty() || in_entry(link, &project.folder)
                        })
                    })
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
            item.start.strftime("%a %d %b"),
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
        let path = if project.folder.is_empty() {
            Some("Vault root".to_owned())
        } else if project.folder.contains('/') {
            Some(project.folder.clone())
        } else {
            None
        };
        let folder = project.folder.clone();
        let note_target = (!folder.is_empty()).then(|| folder.clone());
        let event_folder = folder.clone();
        let inbox = join_path(Some(&folder), PROJECT_INBOX);
        let hover = theme.list_hover;

        let actions = div()
            .flex()
            .items_center()
            .justify_end()
            .flex_wrap()
            .gap_1()
            .ml_auto()
            .min_w_0()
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
                        this.open_entry_prompt(
                            PaletteMode::Capture,
                            Some(inbox.clone()),
                            None,
                            window,
                            cx,
                        );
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
                Button::new("project-close")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Close))
                    .accessibility_label("Close project")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.close_project(window, cx);
                    })),
            );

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
                            // The page's own name outranks the path: the path gives
                            // way first, and the name elides only past that.
                            .min_w_0()
                            .truncate()
                            .cursor_pointer()
                            .text_sm()
                            // The page's own name outranks the actions beside it
                            // without leaving the 14px UI size.
                            .text_color(foreground)
                            .hover(move |title| title.bg(hover))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_project_note(window, cx);
                            }))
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

    fn project_repo_row(&self, project: &FolderProject, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let mut section = div()
            .id("project-repository")
            .test_support()
            .flex()
            .flex_col()
            .gap_1()
            .px_3();

        let row: AnyElement = if let Some(declared) = project.repo.as_deref() {
            let shell = cx.entity().downgrade();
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
                    let change = shell.clone();
                    let remove = shell.clone();
                    menu.item(PopupMenuItem::new("Change repository…").on_click(
                        move |_, window, cx| {
                            let _ = change.update(cx, |this, cx| this.link_repository(window, cx));
                        },
                    ))
                    .item(
                        PopupMenuItem::new("Remove repository").on_click(move |_, window, cx| {
                            let _ =
                                remove.update(cx, |this, cx| this.remove_repository(window, cx));
                        }),
                    )
                })
                .into_any_element()
        } else {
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
                .into_any_element()
        };
        section = section.child(row);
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
        section.into_any_element()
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
        // The closed count rides on the section line: the status bar carries it
        // too, so it never earns a row of its own.
        let closed = match &self.tasks {
            TaskList::Loaded(_) => {
                let count = self.project_closed_count();
                (count > 0).then(|| {
                    let label = count_label(count, "closed task");
                    div()
                        .id("project-closed-count")
                        .test_support()
                        .aria_label(label.clone())
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child(label)
                        .into_any_element()
                })
            }
            _ => None,
        };
        let mut rows = vec![section_heading(
            "project-tasks-heading",
            label,
            closed,
            muted,
        )];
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
            TaskList::Loading => rows.push(line("project-tasks-loading", "Loading tasks…", muted)),
            TaskList::Error(error) => rows.push(sidebar_error(
                "project-task-error",
                error.clone(),
                cx,
                |this, window, cx| this.load_projects(window, cx),
            )),
            TaskList::Loaded(tasks) => {
                if visible.is_empty() {
                    rows.push(line("project-no-tasks", "No open tasks", muted));
                }
                for index in visible {
                    rows.push(
                        task_row(
                            index,
                            &tasks[index],
                            self.task_selected == index,
                            task_details(&tasks[index], &self.inbox),
                            cx,
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        rows
    }

    /// One row for the Projects pane.
    pub(super) fn project_row(
        &self,
        index: usize,
        selected: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(project) = self.project_at(index) else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let foreground = theme.sidebar_foreground;
        let muted = theme.muted_foreground;
        let selected_background = theme.list_active;
        let hover_background = theme.list_hover;
        let title = project.title.clone();
        let mut parts = Vec::new();
        // A failed task load omits the count instead of claiming zero; zero open
        // tasks is a clean state, not a fact worth the row.
        if matches!(self.tasks, TaskList::Loaded(_)) {
            let open = self.project_task_count(index);
            if open > 0 {
                parts.push(format!("{open} open"));
            }
        }
        if let Some(path) = self.row_path(index) {
            parts.push(path);
        }
        let detail = parts.join(" - ");
        let label = if detail.is_empty() {
            title.clone()
        } else {
            format!("{title} - {detail}")
        };
        let open = cx.entity().downgrade();
        div()
            .id(format!("project-{index}"))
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
                this.open_project(index, window, cx);
            }))
            .context_menu(move |menu, _, _| {
                let open = open.clone();
                menu.item(
                    PopupMenuItem::new("Open project").on_click(move |_, window, cx| {
                        let _ = open.update(cx, |this, cx| this.open_project(index, window, cx));
                    }),
                )
            })
            .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
            .when(!detail.is_empty(), |row| {
                row.child(
                    div()
                        .flex_none()
                        // The title leads: the count and a colliding path share
                        // the trailing edge without squeezing the title below
                        // 60% of the row.
                        .max_w(relative(0.4))
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(detail),
                )
            })
            .into_any_element()
    }

    fn project_task_count(&self, index: usize) -> usize {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.open_tasks(index, &self.tasks),
            _ => 0,
        }
    }

    fn row_path(&self, index: usize) -> Option<String> {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.row_path(index),
            _ => None,
        }
    }
}

/// A section heading inside the project page: 12px like the Tasks group
/// headers, with an optional muted fact at the trailing edge.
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

fn line(id: &'static str, label: &'static str, color: Hsla) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .aria_label(label)
        .px_3()
        .text_xs()
        .text_color(color)
        .child(label)
        .into_any_element()
}
