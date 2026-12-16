//! Sidebar pane toolbar, list bodies and the wikilink actions.

use super::*;

impl Shell {
    /// Query the persistent index for notes linking to the active note.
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
                        .map_err(|error| error.user_message())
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
        cx.notify();
    }

    /// Re-query backlinks when the right panel shows them for a note. Before the index
    /// is ready this starts the build, whose callback loads the then-active note's
    /// links; returning early instead left a cold-start note on the empty state.
    pub(super) fn refresh_links_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel == PanelTab::Backlinks {
            self.load_panel_backlinks(window, cx);
        }
    }

    /// Request an index refresh when the panel is visible, e.g. after a save.
    pub(super) fn reindex_links_if_visible(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.panel_visible() {
            self.rescan_index(window, cx);
        }
        // A plant's leaves and roots read the same index, so a save or rename
        // while the Garden is the open surface refreshes it in place.
        if self.garden_selected() {
            self.load_garden(window, cx);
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
    ///
    /// A `#tag` click searches for the tag instead of creating `tag.md`, `#^block` moves
    /// to that block in the open note, and `Note#Heading` opens the note at the heading.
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
        if let Some(rest) = target.strip_prefix('#') {
            if let Some(block) = rest.strip_prefix('^') {
                self.caret_at(&format!("^{block}"), window, cx);
            } else {
                self.open_search_for(&format!("#{rest}"), window, cx);
            }
            return;
        }
        let (name, anchor) = match target.split_once('#') {
            Some((name, anchor)) if !anchor.trim().is_empty() => (name.trim(), Some(anchor.trim())),
            _ => (target.trim(), None),
        };
        // `[[#Heading]]` points into the note you are in.
        if name.is_empty() {
            match anchor {
                Some(anchor) => self.caret_at(anchor, window, cx),
                None => self.set_active_message("Link has no note target.".to_owned(), cx),
            }
            return;
        }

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
        if let Some(anchor) = anchor {
            self.pending_caret = Some((path.clone(), anchor.to_owned()));
        }
        let mode = if created { OpenMode::NewTab } else { mode };
        self.open_note(path, mode, window, cx);
    }

    /// Put the caret on `needle` in the note already in front.
    fn caret_at(&mut self, needle: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self
            .selected
            .and_then(|index| self.tabs.get(index))
            .and_then(Tab::as_note)
            .map(|note| note.path.clone())
        else {
            return;
        };
        self.pending_caret = Some((path, needle.to_owned()));
        self.apply_pending_caret(window, cx);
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
        if self.calendar_view().is_some() {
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
        if self.tasks_surface() {
            let path = match &self.tasks {
                TaskList::Loaded(tasks) => {
                    tasks.get(self.task_selected).map(|task| task.path.clone())
                }
                _ => None,
            };
            if let Some(path) = path {
                self.open_note(path, OpenMode::NewTab, window, cx);
            }
            return;
        }
        if self.hub_surface() {
            let path = match &self.tasks {
                TaskList::Loaded(tasks)
                    if self.project_task_indices().contains(&self.task_selected) =>
                {
                    tasks.get(self.task_selected).map(|task| task.path.clone())
                }
                _ => None,
            };
            if let Some(path) = path {
                self.open_note(path, OpenMode::NewTab, window, cx);
            }
            return;
        }
        let path = self
            .vault
            .as_ref()
            .and_then(|vault| vault.selected_path().map(str::to_owned));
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

    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
            self.notes_body(cx)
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
            .child(
                resize_handle("sidebar-resize", Axis::Horizontal)
                    .inside(match self.layout.sidebar_side {
                        SidebarSide::Left => HandleEdge::Trailing,
                        SidebarSide::Right => HandleEdge::Leading,
                    })
                    .role(Role::Splitter)
                    .aria_label("Resize sidebar")
                    .track_focus(&self.sidebar_split)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                        // The arrow points where the edge moves, so on the right
                        // side Left widens the sidebar.
                        let toward_right = match event.keystroke.key.as_str() {
                            "right" => true,
                            "left" => false,
                            _ => return,
                        };
                        let widen = toward_right == (this.layout.sidebar_side == SidebarSide::Left);
                        let step = if widen { 1.0 } else { -1.0 };
                        this.set_sidebar_width(this.sidebar_width + step, cx);
                        cx.stop_propagation();
                    }))
                    .on_double_click(cx.listener(|this, _, _, cx| {
                        this.set_sidebar_width(SIDEBAR_WIDTH, cx);
                    }))
                    .on_drag(SidebarResize, |drag, _, _, cx| cx.new(|_| drag.clone())),
            )
    }

    /// The vertical rail down the window edge: the six view cells, then,
    /// pinned to the bottom behind hairlines, the sidebar toggle and the
    /// create actions. It sits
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

        let (toggle_label, toggle_hint, toggle_icon) = match (self.layout.sidebar, on_left) {
            (true, true) => (
                "Hide sidebar",
                "Close the notes tree",
                IconName::PanelLeftClose,
            ),
            (true, false) => (
                "Hide sidebar",
                "Close the notes tree",
                IconName::PanelRightClose,
            ),
            (false, true) => (
                "Show sidebar",
                "Open the notes tree",
                IconName::PanelLeftOpen,
            ),
            (false, false) => (
                "Show sidebar",
                "Open the notes tree",
                IconName::PanelRightOpen,
            ),
        };

        // Six navigation cells (D-0045): Notes reveals the tree, the rest open a view
        // tab. A selected view lights its own cell. The bottom group holds the sidebar
        // toggle and the create actions (D-0049).
        let cells = vec![
            rail_cell(
                "tab-home",
                "Home",
                Icon::default().path("icons/house.svg"),
                "Home - Today, the inbox and what you were doing".to_owned(),
                Some(self.home_selected()),
                cx,
                |this, window, cx| this.show_home(window, cx),
            ),
            rail_cell(
                "tab-notes",
                "Notes",
                Icon::default().path("icons/file-text.svg"),
                "Notes - The notes tree".to_owned(),
                Some(self.layout.sidebar),
                cx,
                |this, window, cx| {
                    if !this.layout.sidebar {
                        this.toggle_sidebar(cx);
                    }
                    this.show_notes(window, cx);
                },
            ),
            rail_cell(
                "tab-tasks",
                "Tasks",
                Icon::default().path("icons/circle-check.svg"),
                "Tasks - Every task in the vault".to_owned(),
                Some(self.tasks_selected()),
                cx,
                |this, window, cx| this.show_tasks(window, cx),
            ),
            rail_cell(
                "tab-calendar",
                "Calendar",
                Icon::default().path("icons/calendar.svg"),
                "Calendar - Events and due tasks by day".to_owned(),
                Some(self.calendar_selected()),
                cx,
                |this, window, cx| this.show_calendar(window, cx),
            ),
            rail_cell(
                "tab-projects",
                "Projects",
                Icon::default().path("icons/folder.svg"),
                "Projects - Folders with a repository or a registry entry".to_owned(),
                // A project hub is a Projects view too, so it lights the same cell.
                Some(self.projects_selected() || self.selected_project().is_some()),
                cx,
                |this, window, cx| this.show_projects(window, cx),
            ),
            rail_cell(
                "tab-garden",
                "Garden",
                Icon::default().path("icons/sprout.svg"),
                "Garden - Notes as plants and their links".to_owned(),
                Some(self.garden_selected()),
                cx,
                |this, window, cx| this.show_garden(window, cx),
            ),
        ];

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
                format!("{toggle_label} - {toggle_hint}"),
                None,
                cx,
                |this, _, cx| this.toggle_sidebar(cx),
            ))
            .child(div().h(px(scale::HAIRLINE_PX)).bg(border))
            .child(rail_cell(
                "rail-new-note",
                "New note",
                Icon::new(IconName::Plus),
                "New note - Create a note".to_owned(),
                None,
                cx,
                |this, window, cx| {
                    this.open_entry_prompt(PaletteMode::NewNote, None, None, window, cx);
                },
            ))
            .child(rail_cell(
                "rail-new-folder",
                "New folder",
                Icon::default().path("icons/folder-plus.svg"),
                "New folder - Create a folder".to_owned(),
                None,
                cx,
                |this, window, cx| {
                    this.open_entry_prompt(PaletteMode::NewFolder, None, None, window, cx);
                },
            ))
            .child(rail_cell(
                "rail-new-drawing",
                "New drawing",
                Icon::default().path("icons/pen-line.svg"),
                "New drawing - Create a drawing".to_owned(),
                None,
                cx,
                |this, window, cx| {
                    this.open_entry_prompt(PaletteMode::NewDrawing, None, None, window, cx);
                },
            ))
            .into_any_element()
    }
}

/// One square cell of the vertical rail: an icon button that fills the rail's
/// width, tooltipped. `selected` is `Some` for a view cell (the fill marks the
/// view in front) and `None` for an action, which is never selected.
fn rail_cell(
    id: &'static str,
    label: &'static str,
    icon: Icon,
    tooltip: String,
    selected: Option<bool>,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let active = selected == Some(true);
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
        .when_some(selected, |cell, selected| cell.aria_selected(selected))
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
