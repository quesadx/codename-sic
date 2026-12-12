//! Sidebar pane toolbar, list bodies and the wikilink actions.

use super::*;

/// One fixed-height task row: a group header or a task. The virtual list needs
/// both before it can lay the pane out.
enum TaskRow {
    Group { id: String, label: String },
    Task { index: usize, show_due: bool },
}

impl Shell {
    pub(super) fn show_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.pane = SidebarPane::Links;
        window.focus(&self.focus, cx);
        if self.index_path.is_none() {
            self.backlinks =
                BacklinkLoad::Error("Links are unavailable: no index path.".to_owned());
            cx.notify();
            return;
        }
        self.backlinks = BacklinkLoad::Loading;
        self.rescan_index(window, cx);
    }

    /// Query the persistent index for notes linking to the open note.
    pub(super) fn load_backlinks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.backlink_load_id = self.backlink_load_id.wrapping_add(1);
        let load_id = self.backlink_load_id;
        let Some(path) = self.active_tab().map(|tab| tab.path.clone()) else {
            self.backlinks = BacklinkLoad::Loaded(Vec::new());
            cx.notify();
            return;
        };
        let Some(index_path) = self.index_path.clone() else {
            self.backlinks =
                BacklinkLoad::Error("Links are unavailable: no index path.".to_owned());
            cx.notify();
            return;
        };

        self.backlinks = BacklinkLoad::Loading;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    Index::open(&index_path)
                        .and_then(|index| index.backlinks(&path))
                        .map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                shell.apply_backlinks(load_id, result, cx)
            });
        })
        .detach();
        cx.notify();
    }

    /// Apply one background backlink query, unless a newer one superseded it.
    pub(super) fn apply_backlinks(
        &mut self,
        load_id: u64,
        result: Result<Vec<String>, String>,
        cx: &mut Context<Self>,
    ) {
        if self.backlink_load_id != load_id {
            return;
        }
        self.backlinks = match result {
            Ok(paths) => BacklinkLoad::Loaded(paths),
            Err(error) => BacklinkLoad::Error(error),
        };
        self.clamp_backlink_selection();
        cx.notify();
    }

    pub(super) fn clamp_backlink_selection(&mut self) {
        let count = match &self.backlinks {
            BacklinkLoad::Loaded(paths) => paths.len(),
            _ => 0,
        };
        self.backlink_selected = self.backlink_selected.min(count.saturating_sub(1));
    }

    /// Re-query when the pane is visible; note changes do not alter the index.
    pub(super) fn refresh_links_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == SidebarPane::Links && self.index_ready {
            self.load_backlinks(window, cx);
        }
    }

    /// Request an index refresh when the pane is visible, e.g. after a save.
    pub(super) fn reindex_links_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane == SidebarPane::Links {
            self.rescan_index(window, cx);
        }
        // A plant's leaves and roots read the same index, so a save or rename
        // while the Garden is the open surface refreshes it in place.
        if self.garden.is_some() && self.showing_view {
            self.load_garden(window, cx);
        }
    }

    pub(super) fn move_backlink_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        let BacklinkLoad::Loaded(paths) = &self.backlinks else {
            return;
        };
        let Some(last) = paths.len().checked_sub(1) else {
            return;
        };
        let next = match key {
            "up" => self.backlink_selected.saturating_sub(1),
            "down" => (self.backlink_selected + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        if next != self.backlink_selected {
            self.backlink_selected = next;
            cx.notify();
        }
    }

    /// Enter or click on a backlink row: open that note.
    pub(super) fn open_backlink(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = (match &self.backlinks {
            BacklinkLoad::Loaded(paths) => paths.get(index).cloned(),
            _ => None,
        }) else {
            return;
        };
        // The index that produced the row can outlive the vault listing; the
        // new-tab path opens it anyway, so Enter must reach the same note
        // instead of doing nothing. A note deleted since indexing shows its
        // read error in the tab.
        if !self.open_vault_note(&path, window, cx) {
            self.open_note(path, OpenMode::Replace, window, cx);
        }
    }

    /// ctrl-enter: open or create the `[[wikilink]]` under the caret.
    pub(super) fn open_link(&mut self, _: &OpenLink, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_link(OpenMode::Replace, window, cx);
    }

    pub(super) fn open_in_new_tab(
        &mut self,
        _: &OpenInNewTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_selected_in_new_tab(window, cx);
    }

    /// Ctrl-enter on the link under the caret, in the active mode.
    pub(super) fn follow_link(
        &mut self,
        mode: OpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.active_tab().is_some_and(|tab| tab.preview) {
            return;
        }
        let Some(link) = self.link_under_caret(cx) else {
            self.set_active_message("No link under the cursor.".to_owned(), cx);
            return;
        };
        self.follow_wikilink(&link.target, mode, window, cx);
    }

    /// Resolve a wikilink target through the vault and open it, creating a
    /// missing note once. Shared by ctrl-enter and a Live-mode link click.
    pub(super) fn follow_wikilink(
        &mut self,
        target: &str,
        mode: OpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if target.starts_with("refs:") {
            self.set_active_message("Reference lists are not supported.".to_owned(), cx);
            return;
        }
        let Some(name) = target
            .split(['#', '^'])
            .next()
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            self.set_active_message("Link has no note target.".to_owned(), cx);
            return;
        };

        let resolved = self.vault.as_ref().and_then(|vault| {
            Resolver::new(&vault.notes)
                .wikilink(target)
                .map(str::to_owned)
        });
        let (path, created) = match resolved {
            Some(path) => (path, false),
            None => {
                let relative = markdown_file_name(name);
                let created =
                    self.vault
                        .as_mut()
                        .map(|view| match view.vault.create_note(&relative, "") {
                            Ok(_) | Err(VaultError::AlreadyExists(_)) => Ok(relative),
                            Err(error) => Err(error.to_string()),
                        });
                match created {
                    Some(Ok(path)) => (path, true),
                    Some(Err(message)) => {
                        self.set_active_message(message, cx);
                        return;
                    }
                    None => return,
                }
            }
        };
        // A created note is not in the remembered list yet.
        if let Some(vault) = &mut self.vault
            && !vault.notes.iter().any(|note| note == &path)
        {
            vault.notes.push(path.clone());
            vault.notes.sort();
            self.rebuild_tree();
        }
        let mode = if created { OpenMode::NewTab } else { mode };
        self.open_note(path, mode, window, cx);
    }

    /// A Live-mode `[text](target)` click: `http(s)` opens externally, a local
    /// Markdown path goes through the vault resolver, anything else is a notice.
    pub(super) fn open_markdown_link(
        &mut self,
        target: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if target.starts_with("http://") || target.starts_with("https://") {
            cx.open_url(target);
            return;
        }
        let source = self.active_tab().map(|tab| tab.path.clone());
        let resolved = source.and_then(|source| {
            self.vault.as_ref().and_then(|vault| {
                Resolver::new(&vault.notes)
                    .markdown(&source, target)
                    .map(str::to_owned)
            })
        });
        match resolved {
            Some(path) => {
                self.open_note(path, OpenMode::Replace, window, cx);
            }
            None => self.set_active_message(format!("Cannot open {target}."), cx),
        }
    }

    pub(super) fn set_active_message(&mut self, message: String, cx: &mut Context<Self>) {
        if let Some(note) = self.active_tab_mut() {
            note.message = Some(message);
        }
        cx.notify();
    }

    /// Ctrl-shift-enter and the palette command: selected row or caret link in a tab.
    pub(super) fn open_selected_in_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(palette) = &self.palette {
            let Some(selected) = palette.state.read(cx).selected_index() else {
                return;
            };
            let mode = palette.mode;
            let path = palette.ranked.get(selected.row).cloned();
            let hit = palette.hits.get(selected.row).cloned();
            let query = palette.state.read(cx).query(cx).to_string();
            match mode {
                PaletteMode::Notes => {
                    if let Some(path) = path {
                        self.close_palette(window, cx);
                        self.open_note(path, OpenMode::NewTab, window, cx);
                    }
                }
                PaletteMode::Search => {
                    if let Some(hit) = hit {
                        self.close_palette(window, cx);
                        self.pending_caret = Some((hit.path.clone(), query));
                        if self.open_note(hit.path, OpenMode::NewTab, window, cx) {
                            self.apply_pending_caret(window, cx);
                        } else {
                            self.pending_caret = None;
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        self.open_context_in_new_tab(window, cx);
    }

    /// Open the focused link or the selected row in a new tab.
    pub(super) fn open_context_in_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar.is_some() {
            return;
        }
        // In the editor, ctrl-shift-enter follows the link under the caret.
        let editor_focused = self.active_tab().is_some_and(|tab| {
            matches!(&tab.body, NoteBody::Loaded { editor, .. }
                if editor.read(cx).focus_handle(cx).is_focused(window))
        });
        if editor_focused {
            self.follow_link(OpenMode::NewTab, window, cx);
            return;
        }
        let path = match self.pane {
            SidebarPane::Notes => self
                .vault
                .as_ref()
                .and_then(|vault| vault.selected_path().map(str::to_owned)),
            SidebarPane::Links => match &self.backlinks {
                BacklinkLoad::Loaded(paths) => paths.get(self.backlink_selected).cloned(),
                _ => None,
            },
            SidebarPane::Tasks => match &self.tasks {
                TaskList::Loaded(tasks) => {
                    tasks.get(self.task_selected).map(|task| task.path.clone())
                }
                _ => None,
            },
            SidebarPane::Projects if self.project_open.is_some() => match &self.tasks {
                TaskList::Loaded(tasks) => {
                    tasks.get(self.task_selected).map(|task| task.path.clone())
                }
                _ => None,
            },
            SidebarPane::Projects => self
                .project_at(self.project_selected)
                .map(|project| project.path.clone()),
            SidebarPane::Calendar => None,
            SidebarPane::Garden => None,
        };
        if let Some(path) = path {
            self.open_note(path, OpenMode::NewTab, window, cx);
        }
    }

    /// The wikilink fact whose source range contains the editor caret.
    pub(super) fn link_under_caret(&self, cx: &App) -> Option<app_core::markdown::Wikilink> {
        let note = self.active_tab()?;
        let NoteBody::Loaded { editor, .. } = &note.body else {
            return None;
        };
        let state = editor.read(cx);
        let caret = state.cursor();
        app_core::markdown::parse(state.text())
            .wikilinks
            .into_iter()
            .find(|link| link.range.start <= caret && caret <= link.range.end)
    }

    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let background = theme.sidebar;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;

        let body = if let Some(error) = &self.error {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .child(
                    div()
                        .id("sidebar-error")
                        .aria_label(error.clone())
                        .test_support()
                        .text_sm()
                        .text_color(danger)
                        .child(error.clone()),
                )
                .into_any_element()
        } else if self.vault.is_some() {
            match self.pane {
                SidebarPane::Notes => self.notes_body(cx),
                SidebarPane::Tasks => self.task_body(cx),
                SidebarPane::Calendar => self.calendar_body(cx),
                SidebarPane::Projects => self.project_body(cx),
                SidebarPane::Links => self.link_body(cx),
                SidebarPane::Garden => self.notes_body(cx),
            }
        } else {
            empty_state("No vault open", muted).into_any_element()
        };

        div()
            .id("sidebar")
            .test_support()
            .relative()
            .w(rems(self.sidebar_width))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(background)
            .on_drag_move(cx.listener(Self::resize_sidebar))
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            // Hugging the outer edge keeps the whole grab band inside the panel.
            // shortcut: pointer-only resize, add arrow keys on a focused
            // splitter when keyboard resizing is required.
            .child(
                resize_handle("sidebar-resize", Axis::Horizontal)
                    .inside(match self.layout.sidebar_side {
                        SidebarSide::Left => HandleEdge::Trailing,
                        SidebarSide::Right => HandleEdge::Leading,
                    })
                    .role(Role::Splitter)
                    .aria_label("Resize sidebar")
                    .on_double_click(cx.listener(|this, _, _, cx| {
                        this.set_sidebar_width(SIDEBAR_WIDTH, cx);
                    }))
                    .on_drag(SidebarResize, |drag, _, _, cx| cx.new(|_| drag.clone())),
            )
    }

    /// The vertical rail down the window edge: the pane options, then a
    /// hairline and the two create actions pinned to the bottom. It sits
    /// outside the sidebar, so the sidebar's outer edge stays the one the
    /// resize handle rides.
    pub(super) fn rail(&self, cx: &mut Context<Self>) -> AnyElement {
        // No vault: the sidebar shows how to open one; a rail would be dead.
        if self.vault.is_none() {
            return div().into_any_element();
        }
        let theme = cx.theme();
        let background = theme.sidebar;
        let border = theme.sidebar_border;
        let on_left = self.layout.sidebar_side == SidebarSide::Left;
        let (toggle_label, toggle_icon) = match (self.layout.sidebar, on_left) {
            (true, true) => ("Hide sidebar", IconName::PanelLeftClose),
            (true, false) => ("Hide sidebar", IconName::PanelRightClose),
            (false, true) => ("Show sidebar", IconName::PanelLeftOpen),
            (false, false) => ("Show sidebar", IconName::PanelRightOpen),
        };

        let mut cells = Vec::with_capacity(SidebarPane::ALL.len());
        for pane in SidebarPane::ALL {
            cells.push(pane_tool(pane.tab_id(), pane, self.pane == pane, cx));
        }

        div()
            .id("sidebar-rail")
            .test_support()
            .w(rems(scale::BAR))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(background)
            .when(on_left, |rail| rail.border_r_1().border_color(border))
            .when(!on_left, |rail| rail.border_l_1().border_color(border))
            .children(cells)
            .child(div().flex_1())
            .child(div().h(px(scale::HAIRLINE_PX)).bg(border))
            .child(rail_cell(
                "rail-sidebar",
                toggle_label,
                Icon::new(toggle_icon),
                toggle_label.to_owned(),
                false,
                cx,
                |this, _, cx| this.toggle_sidebar(cx),
            ))
            .child(div().h(px(scale::HAIRLINE_PX)).bg(border))
            .child(rail_cell(
                "rail-new-note",
                "New note",
                Icon::new(IconName::Plus),
                "New note".to_owned(),
                false,
                cx,
                |this, window, cx| {
                    this.open_entry_prompt(PaletteMode::NewNote, None, None, window, cx);
                },
            ))
            .child(rail_cell(
                "rail-new-folder",
                "New folder",
                Icon::default().path("icons/folder-plus.svg"),
                "New folder".to_owned(),
                false,
                cx,
                |this, window, cx| {
                    this.open_entry_prompt(PaletteMode::NewFolder, None, None, window, cx);
                },
            ))
            .into_any_element()
    }

    pub(super) fn task_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.sidebar_border;
        let by_project = self.task_grouping == TaskGrouping::Project;
        // At the narrowest sidebar the two full labels no longer fit; the
        // grouping names alone keep the header complete.
        let (project_label, due_label) = if self.sidebar_width < SIDEBAR_LABEL_MIN {
            ("Project", "Due")
        } else {
            ("By project", "By due")
        };

        let header = div()
            .id("task-grouping")
            .test_support()
            .flex()
            .items_center()
            .gap_1()
            .h(rems(scale::ROW))
            // 4px plus the buttons' own 8px aligns their text with the rows'
            // 12px; the labels shorten below 11.5rem.
            .px_1()
            .flex_shrink_0()
            .border_b_1()
            .border_color(border)
            .child(text_button(
                "task-group-project",
                project_label,
                by_project,
                cx,
                |this, _, cx| this.set_task_grouping(TaskGrouping::Project, cx),
            ))
            .child(text_button(
                "task-group-due",
                due_label,
                !by_project,
                cx,
                |this, _, cx| this.set_task_grouping(TaskGrouping::Due, cx),
            ));

        let body = match &self.tasks {
            TaskList::Loading => empty_state("Loading tasks…", muted).into_any_element(),
            TaskList::Error(error) => {
                sidebar_error("task-error", error.clone(), cx, |this, window, cx| {
                    this.load_tasks(window, cx);
                })
            }
            TaskList::Loaded(tasks) if tasks.is_empty() => empty_tasks(tasks, by_project, cx),
            TaskList::Loaded(tasks) if !by_project && self.task_groups.is_empty() => {
                empty_tasks(tasks, by_project, cx)
            }
            TaskList::Loaded(tasks) => {
                // The row model interleaves group headers and tasks once; the
                // virtual list still builds only the rows in view.
                let row_height = tree_row_height(self.zoom);
                // A group header is taller than a row: 8px padding around the
                // 12px line box, rounded to the size scale.
                let header_height = px(BASE_FONT_SIZE * self.zoom * scale::X7);
                let mut rows = Vec::new();
                let mut sizes = Vec::new();
                if self.task_groups.is_empty() {
                    for index in 0..tasks.len() {
                        rows.push(TaskRow::Task {
                            index,
                            show_due: true,
                        });
                        sizes.push(size(px(0.), row_height));
                    }
                } else {
                    for group in &self.task_groups {
                        // By due names the bucket; By project counts its open work.
                        let label = if by_project {
                            format!("{} - {} open", group.label, group.open)
                        } else {
                            group.label.clone()
                        };
                        rows.push(TaskRow::Group {
                            id: format!("task-group-{}", group.id),
                            label,
                        });
                        sizes.push(size(px(0.), header_height));
                        // Overdue spans several dates, so its rows keep the due; a
                        // dated bucket already names it.
                        let show_due = by_project || group.id == "overdue";
                        for &index in &group.tasks {
                            rows.push(TaskRow::Task { index, show_due });
                            sizes.push(size(px(0.), row_height));
                        }
                    }
                }
                let rows = Rc::new(rows);
                let list_rows = rows.clone();
                let list = div()
                    .id("task-list")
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
                                let TaskList::Loaded(tasks) = &shell.tasks else {
                                    return Vec::new();
                                };
                                let selected = shell.task_selected;
                                let mut children = Vec::with_capacity(range.len());
                                for index in range {
                                    let Some(row) = list_rows.get(index) else {
                                        continue;
                                    };
                                    match row {
                                        TaskRow::Group { id, label } => {
                                            children.push(
                                                div()
                                                    .id(id.clone())
                                                    .test_support()
                                                    .aria_label(label.clone())
                                                    .flex()
                                                    .items_center()
                                                    .px_3()
                                                    .py_1()
                                                    // One line like every row; the narrow
                                                    // sidebar ellipsizes instead of wrapping
                                                    // into the row below.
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
                                        TaskRow::Task { index, show_due } => {
                                            if let Some(task) = tasks.get(*index) {
                                                let details = if shell.sidebar_width
                                                    >= SIDEBAR_METADATA_MIN
                                                {
                                                    sidebar_task_detail(
                                                        task,
                                                        *show_due,
                                                        &shell.inbox,
                                                    )
                                                } else {
                                                    String::new()
                                                };
                                                children.push(
                                                    task_row(
                                                        *index,
                                                        task,
                                                        selected == *index,
                                                        details,
                                                        cx,
                                                    )
                                                    .into_any_element(),
                                                );
                                            }
                                        }
                                    }
                                }
                                children
                            },
                        )
                        .track_scroll(&self.task_scroll)
                        .flex_1()
                        .min_h_0(),
                    );
                let task_message = self.task_message.as_ref().map(|message| {
                    div()
                        .id("task-message")
                        .test_support()
                        .aria_label(message.clone())
                        .px_3()
                        .py_1()
                        .text_xs()
                        .text_color(danger)
                        .child(message.clone())
                });
                let no_open = (by_project
                    && tasks
                        .iter()
                        .all(|task| task.status != TaskStatus::Todo.as_str()))
                .then(|| {
                    div()
                        .id("task-no-open")
                        .test_support()
                        .aria_label("No open tasks")
                        .px_3()
                        .py_1()
                        .text_xs()
                        .text_color(muted)
                        .child("No open tasks - closed tasks shown")
                });
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .when_some(task_message, |body, message| body.child(message))
                    .when_some(no_open, |body, line| body.child(line))
                    .child(list)
                    .into_any_element()
            }
        };

        div()
            .id("task-pane")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(header)
            // The action is pinned to the pane's foot in every state; a short
            // loading or error line must not float it up under the header.
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .child(pane_action(
                "task-capture",
                "Capture task",
                cx,
                |this, window, cx| this.quick_capture(&QuickCapture, window, cx),
            ))
            .into_any_element()
    }

    pub(super) fn project_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.projects {
            ProjectState::Loading => empty_state("Loading projects…", muted).into_any_element(),
            ProjectState::Error(error) => {
                sidebar_error("project-error", error.clone(), cx, |this, window, cx| {
                    this.load_projects(window, cx);
                })
            }
            ProjectState::Loaded(projects) if projects.is_empty() && projects.errors.is_empty() => {
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(empty_state_hint(
                        "No projects",
                        "Create one, or use an existing folder.",
                        cx,
                    ))
                    .child(div().flex_1())
                    .child(pane_action(
                        "project-new",
                        "New project",
                        cx,
                        |this, window, cx| {
                            this.open_entry_prompt(PaletteMode::NewProject, None, None, window, cx);
                        },
                    ))
                    .into_any_element()
            }
            ProjectState::Loaded(projects) => {
                let mut rows = Vec::with_capacity(projects.len() + projects.errors.len() + 1);
                if let Some(message) = &self.project_message {
                    rows.push(
                        div()
                            .id("project-message")
                            .test_support()
                            .aria_label(message.clone())
                            .px_3()
                            .py_1()
                            .text_xs()
                            .text_color(muted)
                            .child(message.clone())
                            .into_any_element(),
                    );
                }
                for index in 0..projects.len() {
                    rows.push(self.project_row(index, self.project_selected == index, cx));
                }
                for (index, error) in projects.errors.iter().enumerate() {
                    let label = format!("{}: {}", error.path, error.error);
                    rows.push(
                        div()
                            .id(format!("project-error-{index}"))
                            .test_support()
                            .aria_label(label.clone())
                            .px_3()
                            .py_1()
                            .text_xs()
                            .text_color(danger)
                            .child(label)
                            .into_any_element(),
                    );
                }
                div()
                    .id("project-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("project-list-rows")
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .children(rows),
                    )
                    .child(pane_action(
                        "project-new",
                        "New project",
                        cx,
                        |this, window, cx| {
                            this.open_entry_prompt(PaletteMode::NewProject, None, None, window, cx);
                        },
                    ))
                    .into_any_element()
            }
        }
    }

    pub(super) fn link_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        match &self.backlinks {
            BacklinkLoad::Loading => empty_state("Loading links…", muted).into_any_element(),
            BacklinkLoad::Error(error) => {
                sidebar_error("links-error", error.clone(), cx, |this, window, cx| {
                    this.show_links(window, cx);
                })
            }
            BacklinkLoad::Loaded(paths) if paths.is_empty() => {
                empty_state_hint("No backlinks", "No other note links here yet.", cx)
                    .into_any_element()
            }
            BacklinkLoad::Loaded(paths) => {
                let mut rows = Vec::with_capacity(paths.len());
                let show_parent = self.sidebar_width >= SIDEBAR_METADATA_MIN;
                for (index, path) in paths.iter().enumerate() {
                    rows.push(backlink_row(
                        index,
                        path,
                        self.backlink_selected == index,
                        show_parent,
                        cx,
                    ));
                }
                div()
                    .id("backlink-list")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            }
        }
    }

    pub(super) fn select_pane(
        &mut self,
        pane: SidebarPane,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.layout.sidebar {
            self.toggle_sidebar(cx);
        }
        match pane {
            SidebarPane::Notes => self.show_notes(window, cx),
            SidebarPane::Tasks => self.show_tasks(window, cx),
            SidebarPane::Calendar => self.show_calendar(window, cx),
            SidebarPane::Projects => self.show_projects(window, cx),
            SidebarPane::Links => self.show_links(window, cx),
            SidebarPane::Garden => self.show_garden(window, cx),
        }
    }

    /// The Calendar Day list: open tasks due the selected day, then all-day
    /// events, then timed events. Task and event loads fail independently.
    // shortcut: the Day list is pointer-first, add a focus model when it becomes a
    // primary task surface.
    pub(super) fn calendar_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let Some(view) = &self.calendar else {
            return empty_state("Loading calendar…", muted).into_any_element();
        };
        let today = jiff::ZonedDateTime::now().date();
        let day = view.anchor;
        let category = view.category.as_deref();
        // A narrow pane drops the Today/Tomorrow prefix: the date carries the
        // header, and the prefix is what pushes it past the edge.
        let label = if self.sidebar_width < SIDEBAR_LABEL_MIN {
            calendar_view::day_date(day)
        } else {
            calendar_view::day_label(day, today)
        };
        let day_text = day.to_string();

        let mut body: Vec<AnyElement> = Vec::new();
        let due_tasks: Vec<usize> = match &self.tasks {
            TaskList::Loaded(tasks) => tasks
                .iter()
                .enumerate()
                .filter(|(_, task)| {
                    task.status == TaskStatus::Todo.as_str()
                        && task.due.as_deref() == Some(day_text.as_str())
                })
                .map(|(index, _)| index)
                .collect(),
            _ => Vec::new(),
        };
        let task_count = due_tasks.len();
        match &self.tasks {
            TaskList::Loading => body.push(
                div()
                    .id("calendar-tasks-loading")
                    .test_support()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(muted)
                    .child("Loading tasks…")
                    .into_any_element(),
            ),
            // A failed task load keeps the events and offers the same retry the
            // calendar's own failure does, so the Day list never strands a
            // half-loaded day.
            TaskList::Error(error) => body.push(sidebar_error(
                "calendar-task-error",
                error.clone(),
                cx,
                |this, window, cx| this.load_tasks(window, cx),
            )),
            TaskList::Loaded(tasks) => {
                for index in due_tasks {
                    body.push(
                        calendar_task_row(
                            index,
                            &tasks[index],
                            self.sidebar_width >= SIDEBAR_METADATA_MIN,
                            &self.inbox,
                            cx,
                        )
                        .into_any_element(),
                    );
                }
            }
        }
        let mut event_count = 0;
        match &self.calendar_data {
            CalendarLoad::Loading => {
                body.push(empty_state("Loading calendar…", muted).into_any_element());
            }
            CalendarLoad::Error(error) => {
                body.push(sidebar_error(
                    "calendar-sidebar-error",
                    error.clone(),
                    cx,
                    |this, window, cx| this.load_calendar(window, cx),
                ));
            }
            CalendarLoad::Loaded(data) => {
                let all_day: Vec<_> = data
                    .events_on(day)
                    .filter(|item| item.has_category(category))
                    .filter(|item| item.time.is_none())
                    .collect();
                let timed: Vec<_> = data
                    .events_on(day)
                    .filter(|item| item.has_category(category))
                    .filter(|item| item.time.is_some())
                    .collect();
                event_count = all_day.len() + timed.len();
                // Tasks are part of "this day is empty", so wait for their load:
                // a "Nothing on this day" under "Loading tasks…" would be a lie.
                if event_count == 0 && task_count == 0 && matches!(self.tasks, TaskList::Loaded(_))
                {
                    // A missing calendar folder is the pane's empty state, so it
                    // takes the shared label + hint; a quiet day is just a line.
                    if data.missing {
                        body.push(
                            empty_state_hint(
                                "No events yet",
                                "The calendar folder appears with the first one.",
                                cx,
                            )
                            .into_any_element(),
                        );
                    } else {
                        body.push(
                            div()
                                .id("calendar-day-empty")
                                .test_support()
                                .aria_label("Nothing on this day")
                                .p_3()
                                .text_sm()
                                .text_color(muted)
                                .child("Nothing on this day")
                                .into_any_element(),
                        );
                    }
                }
                for (index, item) in all_day.into_iter().chain(timed).enumerate() {
                    body.push(calendar_event_row(index, item, day, cx).into_any_element());
                }
            }
        }
        let mut counts = Vec::new();
        if task_count > 0 {
            counts.push(count_label(task_count, "open task"));
        }
        if event_count > 0 {
            counts.push(count_label(event_count, "event"));
        }
        let count = counts.join(" - ");
        let header_label = if count.is_empty() {
            label.clone()
        } else {
            format!("{label} - {count}")
        };
        let day_header = div()
            .id("calendar-day-header")
            .test_support()
            .aria_label(header_label)
            .flex()
            .items_center()
            .flex_wrap()
            .justify_between()
            .gap_2()
            .px_3()
            .py_1()
            .text_xs()
            .text_color(muted)
            // The day is the section heading; the counts stay regular beside it.
            .child(div().child(label))
            // At the narrowest sidebar the count drops to its own line; it
            // starts at the label's edge instead of stranded against the right.
            .when(!count.is_empty(), |header| {
                header.child(div().min_w_0().truncate().text_color(muted).child(count))
            });

        div()
            .id("calendar-sidebar")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(day_header)
            .child(
                div()
                    .id("calendar-day-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(body),
            )
            .into_any_element()
    }
}

/// The Tasks pane with no rows to render. By due offers the way back to the
/// closed tasks it hides.
fn empty_tasks(tasks: &[TaskRecord], by_project: bool, cx: &mut Context<Shell>) -> AnyElement {
    let mut body = div().flex_1().min_h_0().flex().flex_col();
    if by_project {
        body = body.child(empty_state_hint(
            "No tasks",
            "Capture a task or write - [ ] in a note.",
            cx,
        ));
    } else {
        body = body.child(empty_state_hint(
            "No open tasks",
            "Capture a task or write - [ ] in a note.",
            cx,
        ));
        if tasks
            .iter()
            .any(|task| task.status != TaskStatus::Todo.as_str())
        {
            body = body.child(
                div().px_3().child(
                    Button::new("task-show-all")
                        .label("Show all tasks")
                        .small()
                        .ghost()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.set_task_grouping(TaskGrouping::Project, cx);
                        })),
                ),
            );
        }
    }
    body.into_any_element()
}

/// A sidebar pane option in the rail: icon only, with a tooltip that gives the
/// pane's name and what it holds.
fn pane_tool(
    id: &'static str,
    pane: SidebarPane,
    active: bool,
    cx: &mut Context<Shell>,
) -> AnyElement {
    rail_cell(
        id,
        pane.label(),
        pane.icon(),
        format!("{} - {}", pane.label(), pane.info()),
        active,
        cx,
        move |this, window, cx| this.select_pane(pane, window, cx),
    )
}

/// One square cell of the vertical rail: an icon button that fills the rail's
/// width, tooltipped, with the selected fill marking the pane in front.
fn rail_cell(
    id: &'static str,
    label: &'static str,
    icon: Icon,
    tooltip: String,
    active: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let color = if active {
        theme.sidebar_foreground
    } else {
        theme.muted_foreground
    };
    div()
        .id(id)
        .test_support()
        .aria_label(label)
        .aria_selected(active)
        .w_full()
        .h(rems(scale::BAR))
        .child(
            Button::new(format!("{id}-button"))
                .ghost()
                .selected(active)
                .accessibility_label(label)
                .tooltip(tooltip)
                .w_full()
                .h(rems(scale::BAR))
                .px_0()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    on_click(this, window, cx);
                }))
                .child(icon.size(rems(scale::ICON)).text_color(color)),
        )
        .into_any_element()
}
