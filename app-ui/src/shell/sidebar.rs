//! Sidebar pane toolbar, list bodies and the wikilink actions.

use super::*;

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
        let Some(note_index) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.iter().position(|note| note == &path))
        else {
            return;
        };
        self.pane = SidebarPane::Notes;
        self.select(note_index, window, cx);
        cx.notify();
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
        let Some(name) = link
            .target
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
                .wikilink(&link.target)
                .map(str::to_owned)
        });
        let (path, created) = match resolved {
            Some(path) => (path, false),
            None => {
                let relative = if name.ends_with(".md") {
                    name.to_owned()
                } else {
                    format!("{name}.md")
                };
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
        }
        let mode = if created { OpenMode::NewTab } else { mode };
        self.open_note(path, mode, window, cx);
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
            SidebarPane::Tasks | SidebarPane::Agenda => match &self.tasks {
                TaskList::Loaded(tasks) => {
                    tasks.get(self.task_selected).map(|task| task.path.clone())
                }
                _ => None,
            },
            SidebarPane::Projects if self.project_open.is_some() => match &self.tasks {
                TaskList::Loaded(tasks) => tasks
                    .get(self.project_task_selected)
                    .map(|task| task.path.clone()),
                _ => None,
            },
            SidebarPane::Projects => self
                .project_at(self.project_selected)
                .map(|record| record.path.clone()),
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
        app_core::markdown::parse(&state.value())
            .wikilinks
            .into_iter()
            .find(|link| link.range.start <= caret && caret <= link.range.end)
    }

    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let background = theme.sidebar;
        let border = theme.sidebar_border;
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
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Pass a vault folder as the first argument."),
                )
                .into_any_element()
        } else if let Some(vault) = &self.vault {
            match self.pane {
                SidebarPane::Notes if vault.notes.is_empty() => empty_state_hint(
                    "No notes yet",
                    "Drop a Markdown file into the vault.",
                    muted,
                )
                .into_any_element(),
                SidebarPane::Notes => {
                    let mut rows = Vec::with_capacity(vault.notes.len());
                    for (index, path) in vault.notes.iter().enumerate() {
                        rows.push(note_row(index, path, vault.selected == Some(index), cx));
                    }
                    div()
                        .id("note-list")
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .overflow_y_scroll()
                        .children(rows)
                        .into_any_element()
                }
                SidebarPane::Tasks => self.task_body(cx),
                SidebarPane::Agenda => self.agenda_body(cx),
                SidebarPane::Projects => self.project_body(cx),
                SidebarPane::Links => self.link_body(cx),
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
            .when(self.vault.is_some(), |sidebar| {
                sidebar.child(
                    div()
                        .id("sidebar-tabs")
                        .flex()
                        .items_center()
                        .gap_1()
                        .h(rems(2.125))
                        .px_1()
                        .border_b_1()
                        .border_color(border)
                        .child(pane_tool(
                            "tab-notes",
                            SidebarPane::Notes,
                            self.pane == SidebarPane::Notes,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-tasks",
                            SidebarPane::Tasks,
                            self.pane == SidebarPane::Tasks,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-agenda",
                            SidebarPane::Agenda,
                            self.pane == SidebarPane::Agenda,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-projects",
                            SidebarPane::Projects,
                            self.pane == SidebarPane::Projects,
                            cx,
                        ))
                        .child(pane_tool(
                            "tab-links",
                            SidebarPane::Links,
                            self.pane == SidebarPane::Links,
                            cx,
                        )),
                )
            })
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .when_some(self.follow_ups_message.clone(), |sidebar, message| {
                sidebar.child(
                    div()
                        .id("follow-ups-message")
                        .test_support()
                        .aria_label(message.clone())
                        .text_xs()
                        .text_color(danger)
                        .px_3()
                        .pb_2()
                        .child(message),
                )
            })
            .when(self.vault.is_some() && self.calendar.is_none(), |sidebar| {
                sidebar.child(
                    div()
                        .id("pane-hint")
                        .test_support()
                        .aria_label(self.pane.hint())
                        .border_t_1()
                        .border_color(border)
                        .px_3()
                        .py_1()
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(self.pane.hint()),
                )
            })
            // Hugging the trailing edge keeps the whole grab band inside the
            // panel; its hairline takes the place of the right border.
            // shortcut: pointer-only resize, add arrow keys on a focused
            // splitter when keyboard resizing is required.
            .child(
                resize_handle("sidebar-resize", Axis::Horizontal)
                    .inside(HandleEdge::Trailing)
                    .role(Role::Splitter)
                    .aria_label("Resize sidebar")
                    .on_double_click(cx.listener(|this, _, _, cx| {
                        this.set_sidebar_width(SIDEBAR_WIDTH, cx);
                    }))
                    .on_drag(SidebarResize, |drag, _, _, cx| cx.new(|_| drag.clone())),
            )
    }

    pub(super) fn task_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.tasks {
            TaskList::Loading => empty_state("Loading tasks…", muted).into_any_element(),
            TaskList::Error(error) => div()
                .id("task-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            TaskList::Loaded(tasks) if tasks.is_empty() => {
                empty_state_hint("No tasks", "Write - [ ] in a note or press ctrl-n.", muted)
                    .into_any_element()
            }
            TaskList::Loaded(tasks) => {
                let mut rows = Vec::with_capacity(tasks.len());
                for (index, task) in tasks.iter().enumerate() {
                    rows.push(task_row(
                        index,
                        task,
                        self.task_selected == index,
                        &self.follow_ups,
                        cx,
                    ));
                }
                let list = div()
                    .id("task-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(rows);
                let message = self.task_message.as_ref().map(|message| {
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
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .when_some(message, |body, message| body.child(message))
                    .child(list)
                    .into_any_element()
            }
        }
    }

    pub(super) fn project_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.projects {
            ProjectState::Loading => empty_state("Loading projects…", muted).into_any_element(),
            ProjectState::Error(error) => div()
                .id("project-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            ProjectState::Loaded(list) if list.projects.is_empty() && list.errors.is_empty() => {
                empty_state_hint("No projects", "Add project frontmatter to a note.", muted)
                    .into_any_element()
            }
            ProjectState::Loaded(list) => {
                let mut rows = Vec::with_capacity(list.projects.len() + list.errors.len());
                for (index, record) in list.projects.iter().enumerate() {
                    rows.push(
                        project_row(index, record, self.project_selected == index, cx)
                            .into_any_element(),
                    );
                }
                for (index, error) in list.errors.iter().enumerate() {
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
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            }
        }
    }

    pub(super) fn link_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.backlinks {
            BacklinkLoad::Loading => empty_state("Loading links…", muted).into_any_element(),
            BacklinkLoad::Error(error) => div()
                .id("links-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            BacklinkLoad::Loaded(paths) if paths.is_empty() => {
                empty_state_hint("No backlinks", "No other note links here yet.", muted)
                    .into_any_element()
            }
            BacklinkLoad::Loaded(paths) => {
                let mut rows = Vec::with_capacity(paths.len());
                for (index, path) in paths.iter().enumerate() {
                    rows.push(backlink_row(
                        index,
                        path,
                        self.backlink_selected == index,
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

    pub(super) fn agenda_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        match &self.tasks {
            TaskList::Loading => empty_state("Loading agenda…", muted).into_any_element(),
            TaskList::Error(error) => div()
                .id("agenda-error")
                .test_support()
                .aria_label(error.clone())
                .p_3()
                .text_sm()
                .text_color(danger)
                .child(error.clone())
                .into_any_element(),
            TaskList::Loaded(tasks) => {
                let groups = agenda_groups(tasks, jiff::ZonedDateTime::now().date());
                if groups.is_empty() {
                    return empty_state_hint(
                        "No tasks",
                        "Write - [ ] in a note or press ctrl-n.",
                        muted,
                    )
                    .into_any_element();
                }
                let mut children: Vec<AnyElement> = Vec::new();
                for group in groups {
                    children.push(
                        div()
                            .id(format!("agenda-group-{}", group.id))
                            .test_support()
                            .aria_label(group.label.clone())
                            .text_xs()
                            .text_color(muted)
                            .px_3()
                            .pt_2()
                            .pb_1()
                            .child(group.label)
                            .into_any_element(),
                    );
                    for index in group.tasks {
                        children.push(
                            task_row(
                                index,
                                &tasks[index],
                                self.task_selected == index,
                                &self.follow_ups,
                                cx,
                            )
                            .into_any_element(),
                        );
                    }
                }
                div()
                    .id("agenda-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(children)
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
        match pane {
            SidebarPane::Notes => self.show_notes(window, cx),
            SidebarPane::Tasks => self.show_tasks(window, cx),
            SidebarPane::Agenda => self.show_agenda(window, cx),
            SidebarPane::Projects => self.show_projects(window, cx),
            SidebarPane::Links => self.show_links(window, cx),
        }
    }
}

/// A sidebar pane option in the toolbar row: icon only, with a tooltip that
/// gives the pane's name, what it holds, and its keybinding.
fn pane_tool(
    id: &'static str,
    pane: SidebarPane,
    active: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let foreground = theme.sidebar_foreground;
    let color = if active { foreground } else { muted };
    let label = pane.label();
    let info = pane.info();
    let tooltip = match pane.shortcut() {
        Some(shortcut) => format!("{label} · {info} · {shortcut}"),
        None => format!("{label} · {info}"),
    };
    div()
        .id(id)
        .test_support()
        .aria_label(label)
        .aria_selected(active)
        .flex_1()
        .min_w_0()
        .h(rems(1.625))
        .child(
            Button::new(format!("{id}-button"))
                .ghost()
                .selected(active)
                .accessibility_label(label)
                .tooltip(tooltip)
                .tooltip_show_delay(Duration::from_millis(350))
                .w_full()
                .h(rems(1.625))
                .px_0()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.select_pane(pane, window, cx);
                }))
                .child(Icon::new(pane.icon()).size(rems(0.875)).text_color(color)),
        )
}
