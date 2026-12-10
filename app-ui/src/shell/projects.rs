//! Project folders and legacy notes: the merged list, the page and its actions.

use super::*;

use gpui_kit::PathPromptOptions;

/// Where a new project folder goes; created on demand.
const PROJECTS_DIR: &str = "Projects";

/// One project in the merged list.
#[derive(Clone, Copy, Debug)]
pub(super) enum ProjectRef<'a> {
    Folder(&'a FolderProject),
    Legacy(&'a ProjectRecord),
}

impl ProjectRef<'_> {
    pub(super) fn path(&self) -> &str {
        match self {
            Self::Folder(project) => &project.path,
            Self::Legacy(record) => &record.path,
        }
    }

    pub(super) fn title(&self) -> &str {
        match self {
            Self::Folder(project) => &project.title,
            Self::Legacy(record) => &record.project.title,
        }
    }

    pub(super) fn folder(&self) -> Option<&str> {
        match self {
            Self::Folder(project) => Some(&project.folder),
            Self::Legacy(_) => None,
        }
    }

    pub(super) fn repo(&self) -> Option<&str> {
        match self {
            Self::Folder(project) => project.repo.as_deref(),
            Self::Legacy(record) => record.project.repo.as_deref(),
        }
    }

    pub(super) fn notes(&self) -> &[String] {
        match self {
            Self::Folder(project) => &project.notes,
            Self::Legacy(_) => &[],
        }
    }

    pub(super) fn is_legacy(&self) -> bool {
        matches!(self, Self::Legacy(_))
    }
}

impl Projects {
    pub(super) fn new(list: ProjectList) -> Self {
        let mut legacy = list.projects;
        // Sort the stored rows before the order keys are built: the keys are indices
        // into `legacy`, so sorting it afterwards would pair rows with other records.
        legacy.sort_by(|a, b| {
            a.project
                .title
                .to_lowercase()
                .cmp(&b.project.title.to_lowercase())
                .then_with(|| a.path.cmp(&b.path))
        });

        let mut titles: BTreeMap<String, usize> = BTreeMap::new();
        for project in &list.folders {
            *titles.entry(project.title.to_lowercase()).or_default() += 1;
        }
        for record in &legacy {
            *titles
                .entry(record.project.title.to_lowercase())
                .or_default() += 1;
        }

        let mut order: Vec<(String, String, ProjectKey)> = Vec::new();
        for (index, project) in list.folders.iter().enumerate() {
            order.push((
                project.title.to_lowercase(),
                project.folder.clone(),
                ProjectKey::Folder(index),
            ));
        }
        for (index, record) in legacy.iter().enumerate() {
            order.push((
                record.project.title.to_lowercase(),
                record.path.clone(),
                ProjectKey::Legacy(index),
            ));
        }
        order.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));

        Self {
            folders: list.folders,
            legacy,
            order: order.into_iter().map(|(_, _, key)| key).collect(),
            titles,
            errors: list.errors,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.order.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    pub(super) fn get(&self, index: usize) -> Option<ProjectRef<'_>> {
        match self.order.get(index)? {
            ProjectKey::Folder(index) => self.folders.get(*index).map(ProjectRef::Folder),
            ProjectKey::Legacy(index) => self.legacy.get(*index).map(ProjectRef::Legacy),
        }
    }

    pub(super) fn by_path(&self, path: &str) -> Option<ProjectRef<'_>> {
        self.folders
            .iter()
            .find(|project| project.path == path)
            .map(ProjectRef::Folder)
            .or_else(|| {
                self.legacy
                    .iter()
                    .find(|record| record.path == path)
                    .map(ProjectRef::Legacy)
            })
    }

    pub(super) fn position(&self, path: &str) -> Option<usize> {
        (0..self.len()).find(|&index| self.get(index).is_some_and(|item| item.path() == path))
    }

    /// The folder or note path to show when another project shares the title.
    pub(super) fn row_path(&self, index: usize) -> Option<String> {
        let project = self.get(index)?;
        if self
            .titles
            .get(&project.title().to_lowercase())
            .copied()
            .unwrap_or(0)
            <= 1
        {
            return None;
        }
        Some(match project {
            ProjectRef::Folder(project) => project.folder.clone(),
            ProjectRef::Legacy(record) => record.path.clone(),
        })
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

    /// Notes under a folder project, excluding its marker, when the project lists any.
    pub(super) fn note_count(&self, index: usize) -> Option<usize> {
        let ProjectRef::Folder(project) = self.get(index)? else {
            return None;
        };
        Some(
            project
                .notes
                .iter()
                .filter(|path| path.as_str() != project.path)
                .count(),
        )
    }
}

/// One group of tasks in the Tasks pane: a project folder, a legacy note or the
/// ungrouped remainder.
pub(super) struct TaskGroup {
    pub id: String,
    pub label: String,
    pub open: usize,
    pub tasks: Vec<usize>,
}

impl Projects {
    /// Assign each task to its project folder or legacy note, in list order.
    ///
    /// Tasks outside every project form one "No project" group at the end. Grouping is
    /// computed once per task load, never per frame.
    pub(super) fn task_groups(&self, tasks: &[TaskRecord]) -> Vec<TaskGroup> {
        let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); self.len()];
        let mut ungrouped = Vec::new();
        for (index, task) in tasks.iter().enumerate() {
            let owner = (0..self.len()).find(|&slot| {
                self.get(slot)
                    .is_some_and(|project| task_in_project(task, project))
            });
            match owner {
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
                id: project.path().to_owned(),
                label: project.title().to_owned(),
                open: open_count(tasks, &indices),
                tasks: indices,
            });
        }
        if !ungrouped.is_empty() {
            let open = open_count(tasks, &ungrouped);
            groups.push(TaskGroup {
                id: "no-project".to_owned(),
                label: "No project".to_owned(),
                open,
                tasks: ungrouped,
            });
        }
        groups
    }
}

fn open_count(tasks: &[TaskRecord], indices: &[usize]) -> usize {
    indices
        .iter()
        .filter(|&&index| tasks[index].status == TaskStatus::Todo.as_str())
        .count()
}

pub(super) fn task_in_project(task: &TaskRecord, project: ProjectRef<'_>) -> bool {
    match project {
        ProjectRef::Folder(project) => {
            project.folder.is_empty() || in_entry(&task.path, &project.folder)
        }
        ProjectRef::Legacy(record) => task.path == record.path,
    }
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
                self.project_open = Some(marker);
                self.showing_view = true;
                self.pane = SidebarPane::Projects;
                self.load_projects(window, cx);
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
                self.project_open = Some(marker);
                self.showing_view = true;
                self.pane = SidebarPane::Projects;
                self.load_projects(window, cx);
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Err(error) => {
                self.entry_message = Some(error.to_string());
                cx.notify();
            }
        }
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
            self.repo_message = Some("Open a folder project first.".to_owned());
            cx.notify();
            return;
        };
        if project.folder().is_none() {
            self.repo_message = Some("Legacy project notes cannot link a repository.".to_owned());
            cx.notify();
            return;
        }
        let marker = project.path().to_owned();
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
                            .is_some_and(|project| project.path() == marker)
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

    /// Remove the `repo:` key and reload the status.
    pub(super) fn remove_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_project_repo(None, window, cx);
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
            self.repo_message = Some("Open a folder project first.".to_owned());
            cx.notify();
            return;
        };
        if project.folder().is_none() {
            self.repo_message =
                Some("Legacy project notes cannot change their repository.".to_owned());
            cx.notify();
            return;
        }
        let marker = project.path().to_owned();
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
                self.load_projects(window, cx);
            }
            Err(error) => self.repo_message = Some(error.to_string()),
        }
        cx.notify();
    }

    /// Every command, plus the actions the open folder project adds.
    pub(super) fn command_list(&self) -> Vec<(&'static str, CommandId)> {
        let mut commands = COMMANDS.to_vec();
        let Some(project) = self.open_project_ref() else {
            return commands;
        };
        if project.folder().is_none() {
            return commands;
        }
        commands.push(("New note in project", CommandId::ProjectNewNote));
        commands.push(("New task in project", CommandId::ProjectNewTask));
        if project.repo().is_none() {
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
        if self.showing_view && self.project_open.is_some() {
            self.project_open = None;
            self.showing_view = false;
            self.clear_repos();
            self.show_notes(window, cx);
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

    pub(super) fn project_at(&self, index: usize) -> Option<ProjectRef<'_>> {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.get(index),
            _ => None,
        }
    }

    pub(super) fn open_project_ref(&self) -> Option<ProjectRef<'_>> {
        let path = self.project_open.as_deref()?;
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
            match self
                .open_project_ref()
                .map(|project| project.path().to_owned())
            {
                Some(path) => {
                    if let Some(index) = self.project_position(&path) {
                        self.project_selected = index;
                    }
                }
                None => self.close_missing_project(),
            }
        }
        self.clamp_project_task_selection();
    }

    fn project_position(&self, path: &str) -> Option<usize> {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.position(path),
            _ => None,
        }
    }

    /// Drop a page whose folder or legacy note is gone; the list stays usable.
    fn close_missing_project(&mut self) {
        let was_showing = self.showing_view;
        if self.project_open.take().is_some() {
            self.showing_view = false;
            self.clear_repos();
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

    /// Task indices belonging to the open project, in `sort_tasks` order.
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
            .filter(|(_, task)| task_in_project(task, project))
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
        let path = project.path().to_owned();
        self.project_selected = index;
        self.project_open = Some(path);
        self.project_message = None;
        self.calendar = None;
        self.showing_view = true;
        self.clamp_project_task_selection();
        self.load_repos(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// `e` on the page: open the marker note, or the legacy note itself.
    pub(super) fn open_project_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self
            .open_project_ref()
            .map(|project| project.path().to_owned())
        else {
            return;
        };
        self.open_vault_note(&path, window, cx);
    }

    /// Enter on a page task: open its source note.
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

    /// `‹ Projects`: back to the project list and close the view tab.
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

    /// Escape or the tab close control: return to the previous note tab.
    pub(super) fn close_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_open.take().is_none() {
            return;
        }
        self.showing_view = false;
        self.clear_repos();
        self.show_notes(window, cx);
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
        let mut body: Vec<AnyElement> = Vec::new();
        if project.is_legacy() {
            body.push(
                div()
                    .id("project-legacy-banner")
                    .test_support()
                    .text_xs()
                    .text_color(muted)
                    .child(
                        "Legacy project note. Move it into its own folder to use folder projects.",
                    )
                    .into_any_element(),
            );
        }
        body.push(self.project_repo_row(project, cx));
        body.extend(self.project_tasks(cx));
        body.extend(self.project_notes(project, cx));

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
                    .id(format!("project-body-{}", project.path()))
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_3()
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }

    fn project_header(&self, project: ProjectRef<'_>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let border = theme.border;
        let sidebar = theme.sidebar;
        let title = project.title().to_owned();
        let path = match project.folder() {
            Some("") => "Vault root".to_owned(),
            Some(folder) => folder.to_owned(),
            None => project.path().to_owned(),
        };

        let mut actions = div().flex().items_center().gap_1().flex_shrink_0();
        if let Some(folder) = project.folder().map(str::to_owned) {
            let note_target = (!folder.is_empty()).then(|| folder.clone());
            actions = actions.child(
                Button::new("project-new-note")
                    .ghost()
                    .xsmall()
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
            );
            let inbox = join_path(Some(&folder), CAPTURE_NOTE);
            actions = actions.child(
                Button::new("project-new-task")
                    .ghost()
                    .xsmall()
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
            );
        }

        div()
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
                            .aria_label(title.clone())
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .id("project-path")
                            .test_support()
                            .aria_label(path.clone())
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(path),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_shrink_0()
                    .child(actions)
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
            )
            .into_any_element()
    }

    fn project_repo_row(&self, project: ProjectRef<'_>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let mut section = div()
            .id("project-repository")
            .test_support()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().text_color(muted).child("Repository"));

        let Some(declared) = project.repo() else {
            section = section.child(
                div()
                    .id("project-no-repo")
                    .test_support()
                    .text_sm()
                    .text_color(muted)
                    .child("No repository linked"),
            );
            if project.folder().is_some() {
                section = section.child(
                    div().flex().child(
                        Button::new("project-link-repo")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Plus))
                            .label("Link repository")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.link_repository(window, cx);
                            })),
                    ),
                );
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
            return section.into_any_element();
        };

        let mut row = div()
            .id("project-repo")
            .test_support()
            .flex()
            .flex_col()
            .gap_1();

        let matching = self.repo_project.as_deref() == Some(project.path());
        let (label, color) = match (&self.repo_load, matching) {
            (RepoLoad::Loaded(views), true) => match views.first() {
                Some(view) => match &view.result {
                    Ok(snapshot) => (
                        repo_summary(snapshot),
                        if snapshot.conflicted > 0 {
                            danger
                        } else {
                            muted
                        },
                    ),
                    Err(error) => (format!("{}: {error}", view.path), danger),
                },
                None => ("No repository linked".to_owned(), muted),
            },
            _ => ("Reading git status…".to_owned(), muted),
        };
        row = row.child(
            div()
                .id("project-repo-status")
                .test_support()
                .aria_label(label.clone())
                .text_xs()
                .text_color(color)
                .child(label),
        );

        if matching
            && let RepoLoad::Loaded(views) = &self.repo_load
            && let Some(Ok(snapshot)) = views.first().map(|view| &view.result)
            && let Some(commit) = snapshot.commits.first()
        {
            let label = format!("{} {}", commit.id, commit.summary);
            row = row.child(
                div()
                    .id("project-repo-commit")
                    .test_support()
                    .aria_label(label.clone())
                    .text_xs()
                    .text_color(muted)
                    .truncate()
                    .child(label),
            );
        }

        row = row.child(
            div()
                .id("project-repo-path")
                .test_support()
                .aria_label(declared.to_owned())
                .text_xs()
                .text_color(muted)
                .child(declared.to_owned()),
        );
        if let Some(message) = &self.repo_message {
            row = row.child(
                div()
                    .id("project-repo-message")
                    .test_support()
                    .aria_label(message.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(message.clone()),
            );
        }
        if project.folder().is_some() {
            let shell = cx.entity().downgrade();
            let row = row.context_menu(move |menu, _, _| {
                let change = shell.clone();
                let remove = shell.clone();
                menu.item(PopupMenuItem::new("Change repository…").on_click(
                    move |_, window, cx| {
                        let _ = change.update(cx, |this, cx| this.link_repository(window, cx));
                    },
                ))
                .item(
                    PopupMenuItem::new("Remove repository").on_click(move |_, window, cx| {
                        let _ = remove.update(cx, |this, cx| this.remove_repository(window, cx));
                    }),
                )
            });
            section.child(row).into_any_element()
        } else {
            section.child(row).into_any_element()
        }
    }

    fn project_tasks(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let mut rows = vec![section_label("Tasks", muted)];
        if let Some(message) = &self.task_message {
            rows.push(
                div()
                    .id("project-task-message")
                    .test_support()
                    .aria_label(message.clone())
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
                let visible = self.project_task_indices();
                if visible.is_empty() {
                    rows.push(line("project-no-tasks", "No tasks yet", muted));
                }
                for index in visible {
                    rows.push(
                        task_row(
                            index,
                            &tasks[index],
                            self.project_task_selected == index,
                            cx,
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        rows
    }

    fn project_notes(&self, project: ProjectRef<'_>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(folder) = project.folder() else {
            return Vec::new();
        };
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let hover = theme.list_hover;
        let marker = project.path();
        let notes: Vec<&String> = project
            .notes()
            .iter()
            .filter(|path| path.as_str() != marker)
            .collect();
        let mut rows = vec![section_label("Notes", muted)];
        if notes.is_empty() {
            rows.push(line("project-no-notes", "No notes yet", muted));
            return rows;
        }

        let mut names: BTreeMap<&str, usize> = BTreeMap::new();
        for path in &notes {
            let relative = relative_path(path, folder);
            let name = relative.rsplit('/').next().unwrap_or(relative);
            *names.entry(name).or_default() += 1;
        }

        for (index, path) in notes.into_iter().enumerate() {
            let relative = relative_path(path, folder);
            let name = relative.rsplit('/').next().unwrap_or(relative);
            let label = if names.get(name).copied().unwrap_or(0) > 1 {
                relative.to_owned()
            } else {
                name.to_owned()
            };
            let open_path = path.clone();
            let menu_path = path.clone();
            rows.push(
                div()
                    .id(format!("project-note-{index}"))
                    .test_support()
                    .aria_label(label.clone())
                    .flex()
                    .items_center()
                    .h(rems(1.5))
                    .px_2()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(foreground)
                    .hover(move |row| row.bg(hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_vault_note(&open_path, window, cx);
                    }))
                    .context_menu({
                        let shell = cx.entity().downgrade();
                        move |menu, _, _| {
                            let open = shell.clone();
                            let new_tab = shell.clone();
                            let open_path = menu_path.clone();
                            let new_tab_path = menu_path.clone();
                            menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
                                let _ = open.update(cx, |this, cx| {
                                    this.open_vault_note(&open_path, window, cx);
                                });
                            }))
                            .item(
                                PopupMenuItem::new("Open in new tab").on_click(
                                    move |_, window, cx| {
                                        let _ = new_tab.update(cx, |this, cx| {
                                            this.open_note(
                                                new_tab_path.clone(),
                                                OpenMode::NewTab,
                                                window,
                                                cx,
                                            );
                                        });
                                    },
                                ),
                            )
                        }
                    })
                    .child(label)
                    .into_any_element(),
            );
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
        let title = project.title().to_owned();
        let mut parts = Vec::new();
        // A failed task load omits the count instead of claiming zero.
        if matches!(self.tasks, TaskList::Loaded(_)) {
            parts.push(format!("{} open", self.project_task_count(index)));
        }
        parts.push(match self.note_count(index) {
            Some(notes) => count_label(notes, "note"),
            None => "legacy".to_owned(),
        });
        if let Some(path) = self.row_path(index) {
            parts.push(path);
        }
        let detail = parts.join(" · ");
        let label = format!("{title} · {detail}");
        let open = cx.entity().downgrade();
        div()
            .id(format!("project-{index}"))
            .role(Role::ListItem)
            .aria_selected(selected)
            .aria_label(label)
            .test_support()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .h(rems(1.625))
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
            .child(div().flex_none().text_xs().text_color(muted).child(detail))
            .into_any_element()
    }

    fn project_task_count(&self, index: usize) -> usize {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.open_tasks(index, &self.tasks),
            _ => 0,
        }
    }

    fn note_count(&self, index: usize) -> Option<usize> {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.note_count(index),
            _ => None,
        }
    }

    fn row_path(&self, index: usize) -> Option<String> {
        match &self.projects {
            ProjectState::Loaded(projects) => projects.row_path(index),
            _ => None,
        }
    }
}

fn section_label(label: &'static str, color: Hsla) -> AnyElement {
    div()
        .text_xs()
        .text_color(color)
        .child(label)
        .into_any_element()
}

fn relative_path<'a>(path: &'a str, folder: &str) -> &'a str {
    path.strip_prefix(folder)
        .unwrap_or(path)
        .trim_start_matches('/')
}

fn line(id: &'static str, label: &'static str, color: Hsla) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .aria_label(label)
        .text_xs()
        .text_color(color)
        .child(label)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn legacy(path: &str, title: &str) -> ProjectRecord {
        ProjectRecord {
            path: path.to_owned(),
            project: app_projects::Project {
                title: title.to_owned(),
                repo: None,
            },
        }
    }

    #[test]
    fn legacy_rows_keep_their_record_after_the_title_sort() {
        let projects = Projects::new(ProjectList {
            folders: Vec::new(),
            // Index order is by path, not by title.
            projects: vec![legacy("a.md", "Zed"), legacy("z.md", "Alpha")],
            errors: Vec::new(),
        });

        assert_eq!(projects.len(), 2);
        let first = projects.get(0).expect("first row");
        assert_eq!(first.title(), "Alpha");
        assert_eq!(first.path(), "z.md");
        let second = projects.get(1).expect("second row");
        assert_eq!(second.title(), "Zed");
        assert_eq!(second.path(), "a.md");
    }
}
