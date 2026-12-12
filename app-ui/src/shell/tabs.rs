//! Note tabs: lifecycle, save prompts and the tab strip.

use super::*;

impl Shell {
    /// Read a tab's file without blocking the UI thread; a stale result is ignored.
    pub(super) fn start_load(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        self.load_seq = self.load_seq.wrapping_add(1);
        let load_id = self.load_seq;
        let tab = &mut self.tabs[index];
        tab.load_id = load_id;
        tab.body = NoteBody::Loading;
        tab.conflict = false;
        tab.message = None;
        cx.spawn_in(window, async move |this, cx| {
            let read_path = path.clone();
            let result = cx
                .background_spawn(async move { vault.read_note(&read_path) })
                .await;
            let _ = this.update_in(cx, |shell, window, cx| {
                let Some(tab) = shell.tabs.get_mut(index) else {
                    return;
                };
                if tab.load_id != load_id || tab.path != path {
                    return;
                }
                tab.set_loaded(result, window, cx);
                if shell.active == Some(index) {
                    shell.focus_active_note(window, cx);
                }
                shell.apply_pending_caret(window, cx);
                shell.refresh_links_if_visible(window, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Put a pending search caret in the active tab once its note is loaded.
    pub(super) fn apply_pending_caret(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((path, query)) = self.pending_caret.clone() else {
            return false;
        };
        let offset = {
            let Some(tab) = self.active_tab() else {
                self.pending_caret = None;
                return false;
            };
            if tab.path != path {
                return false;
            }
            match &tab.body {
                // Match the visible buffer, not `saved`: a dirty tab may have
                // moved the hit, and a saved offset can be past its end.
                NoteBody::Loaded { editor, .. } => match_offset(editor.read(cx).text(), &query),
                // The caret waits for this note's background read to finish.
                NoteBody::Loading => return false,
                NoteBody::Error(_) => None,
            }
        };
        let Some(offset) = offset else {
            self.pending_caret = None;
            return false;
        };
        let Some(NoteView {
            body: NoteBody::Loaded { editor, .. },
            ..
        }) = self.active_tab()
        else {
            return false;
        };
        editor.update(cx, |state, cx| state.set_cursor(offset, cx));
        self.pending_caret = None;
        self.focus_active_note(window, cx);
        true
    }

    /// Activate a tab and leave the calendar or project dashboard.
    pub(super) fn activate_tab(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.tabs.get(index).is_none() {
            return;
        }
        self.active = Some(index);
        self.pending_replace = None;
        self.save_workspace();
        let stale_caret = self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending != &self.tabs[index].path);
        if stale_caret {
            self.pending_caret = None;
        }
        self.tab_scroll.scroll_to_item(index);
        self.showing_view = false;
        self.pane = SidebarPane::Notes;
        self.sync_selection();
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// Open a note in the active tab or a new one, never duplicating a path.
    ///
    /// Returns false when a dirty active tab needs the replace prompt first, or when
    /// the calendar event editor owns the window.
    pub(super) fn open_note(
        &mut self,
        path: String,
        mode: OpenMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return false;
        }
        // A prompt for a previous target is stale; a caret for another note would
        // land in whatever opens next.
        self.pending_replace = None;
        if self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending != &path)
        {
            self.pending_caret = None;
        }
        if let Some(index) = self.tab_index(&path) {
            self.activate_tab(index, window, cx);
            return true;
        }
        self.showing_view = false;
        self.pane = SidebarPane::Notes;
        let mut replace_now = false;
        let index = match mode {
            OpenMode::Replace => match self.active {
                Some(index) if self.tabs.get(index).is_some_and(|tab| tab.is_dirty(cx)) => {
                    let from = self.tabs[index].path.clone();
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.message = None;
                    }
                    let question = format!("Save changes to {from} before opening {path}?");
                    self.pending_replace = Some(PendingReplace {
                        tab: index,
                        target: path,
                    });
                    self.open_unsaved_prompt(UnsavedPrompt::Replace, question, window, cx);
                    return false;
                }
                Some(index) => {
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.path = path;
                    }
                    replace_now = true;
                    index
                }
                None => {
                    self.tabs.push(NoteView::loading(path, cx));
                    self.tabs.len() - 1
                }
            },
            OpenMode::NewTab => {
                self.tabs.push(NoteView::loading(path, cx));
                self.tabs.len() - 1
            }
        };
        self.active = Some(index);
        self.tab_scroll.scroll_to_item(index);
        self.sync_selection();
        self.save_workspace();
        if replace_now {
            self.load_replace(index, window, cx);
        } else {
            self.start_load(index, window, cx);
        }
        true
    }

    /// Read a replaced note on the UI thread so the old body swaps straight to the
    /// new one; a frame never shows `Loading note…` or an empty status bar.
    // shortcut: the replace read blocks the UI thread like save/reload; a local
    // read is ~20 µs, upgrade if vaults move to slow mounts.
    fn load_replace(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        self.load_seq = self.load_seq.wrapping_add(1);
        let load_id = self.load_seq;
        if let Some(tab) = self.tabs.get_mut(index) {
            // A read still in flight for this tab must not land after this one.
            tab.load_id = load_id;
        }
        let result = vault.read_note(&path);
        if let Some(tab) = self.tabs.get_mut(index) {
            // A replace swaps the note under the same tab; start at the top
            // instead of the previous note's offset.
            tab.scroll.set_offset(point(px(0.), px(0.)));
            tab.set_loaded(result, window, cx);
        }
        if self.active == Some(index) {
            self.focus_active_note(window, cx);
        }
        self.apply_pending_caret(window, cx);
        self.refresh_links_if_visible(window, cx);
        cx.notify();
    }

    /// ctrl-w: close the selected tab, or the calendar/project view tab.
    pub(super) fn close_active_tab(
        &mut self,
        _: &CloseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_dashboard_open() {
            if self.calendar.is_some() {
                self.close_calendar(window, cx);
            } else if self.garden.is_some() {
                self.close_garden(window, cx);
            } else if self.project_open.is_some() {
                self.close_project(window, cx);
            }
            return;
        }
        if let Some(index) = self.active {
            self.close_tab(index, window, cx);
        }
    }

    /// ctrl-tab / ctrl-shift-tab: activate the next or previous note tab.
    pub(super) fn next_tab(&mut self, _: &NextTab, window: &mut Window, cx: &mut Context<Self>) {
        self.cycle_tab(true, window, cx);
    }

    pub(super) fn previous_tab(
        &mut self,
        _: &PreviousTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.cycle_tab(false, window, cx);
    }

    fn cycle_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.tabs.len() < 2 {
            return;
        }
        let Some(active) = self.active else {
            return;
        };
        let next = if forward {
            (active + 1) % self.tabs.len()
        } else {
            (active + self.tabs.len() - 1) % self.tabs.len()
        };
        self.activate_tab(next, window, cx);
    }

    /// Close a tab, asking first when it holds unsaved changes.
    pub(super) fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        // The strip's last index is the calendar, garden or project view tab.
        if index == self.tabs.len() {
            if self.calendar.is_some() {
                self.close_calendar(window, cx);
            } else if self.garden.is_some() {
                self.close_garden(window, cx);
            } else if self.project_open.is_some() {
                self.close_project(window, cx);
            }
            return;
        }
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let path = tab.path.clone();
        if tab.is_dirty(cx) {
            self.open_close_prompt(path, window, cx);
            return;
        }
        self.remove_tab(index, window, cx);
    }

    /// Ask before closing a dirty tab; the answer saves, discards or keeps it.
    fn open_close_prompt(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_prompt.is_some() {
            return;
        }
        self.close_prompt = Some(path.clone());
        let question = format!("Save changes to {path} before closing?");
        self.open_unsaved_prompt(UnsavedPrompt::Close, question, window, cx);
    }

    pub(super) fn cancel_close_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_prompt = None;
        self.focus_active_note(window, cx);
        cx.notify();
    }

    pub(super) fn discard_close_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.close_prompt.take() else {
            return;
        };
        if let Some(index) = self.tab_index(&path) {
            self.remove_tab(index, window, cx);
        }
    }

    pub(super) fn save_close_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.close_prompt.take() else {
            return;
        };
        let Some(index) = self.tab_index(&path) else {
            return;
        };
        if self.try_save_tab(index, cx) {
            self.remove_tab(index, window, cx);
        } else {
            // The conflict banner lives on the tab, so bring it into view.
            self.activate_tab(index, window, cx);
        }
    }

    /// Remove a tab, activating its right neighbour, else the left, else nothing.
    fn remove_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let path = tab.path.clone();
        let closed_active = self.active == Some(index);
        self.pending_replace = None;
        if self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending == &path)
        {
            self.pending_caret = None;
        }
        self.tabs.remove(index);
        if let Some(active) = self.active {
            self.active = if index < active {
                Some(active - 1)
            } else if index == active {
                (index < self.tabs.len())
                    .then_some(index)
                    .or_else(|| index.checked_sub(1))
            } else {
                Some(active)
            };
        }
        if let Some(active) = self.active {
            self.tab_scroll.scroll_to_item(active);
        }
        self.sync_selection();
        self.save_workspace();
        if closed_active {
            self.focus_active_note(window, cx);
        }
        cx.notify();
    }

    /// Sync a tab with bytes written outside its editor, without dirtying it.
    pub(super) fn apply_tab_text(
        &mut self,
        path: &str,
        content: NoteContent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = content.text;
        let hash = content.hash;
        let Some(tab) = self.tabs.iter_mut().find(|tab| tab.path == path) else {
            return;
        };
        if let NoteBody::Loaded {
            saved,
            hash: loaded_hash,
            editor,
        } = &mut tab.body
        {
            editor.update(cx, |state, cx| state.set_text(text.clone(), cx));
            let current = editor.read(cx).text().to_owned();
            *saved = current.clone();
            *loaded_hash = hash;
            tab.words = WordCount::new(&current);
            tab.dirty = false;
            // The applied bytes are the new disk truth, so any conflict is over.
            tab.conflict = false;
            // An external write can push a preview past the same limit the open
            // and toggle paths enforce.
            if tab.preview {
                let lines = preview_line_count(&text);
                if lines > PREVIEW_MAX_LINES {
                    tab.preview = false;
                    tab.message = Some(preview_limit_message(lines));
                }
            }
        }
        tab.sync_preview(&text, cx);
    }

    /// Index of a tab with unsaved text for `path`, active or not.
    pub(super) fn dirty_tab(&self, path: &str, cx: &App) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.path == path && tab.is_dirty(cx))
    }

    pub(super) fn save_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_replace.take() else {
            return;
        };
        self.active = Some(pending.tab);
        if !self.try_save_active(cx) {
            // The target never opened, so a search caret for it is stale.
            self.pending_caret = None;
            self.focus_active_note(window, cx);
            cx.notify();
            return;
        }
        if let Some(tab) = self.tabs.get_mut(pending.tab) {
            tab.path = pending.target;
        }
        self.sync_selection();
        self.save_workspace();
        self.load_replace(pending.tab, window, cx);
        self.refresh_tasks_if_visible(window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    pub(super) fn discard_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_replace.take() else {
            return;
        };
        self.active = Some(pending.tab);
        if let Some(tab) = self.tabs.get_mut(pending.tab) {
            tab.path = pending.target;
        }
        self.sync_selection();
        self.save_workspace();
        self.load_replace(pending.tab, window, cx);
    }

    pub(super) fn cancel_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_replace = None;
        self.pending_caret = None;
        self.sync_selection();
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// The tab that stands for the open calendar or project surface.
    pub(super) fn view_tab_label(&self) -> Option<(String, ViewTab)> {
        if self.calendar.is_some() {
            return Some(("Calendar".to_owned(), ViewTab::Calendar));
        }
        if self.garden.is_some() {
            return Some(("Garden".to_owned(), ViewTab::Garden));
        }
        let path = self.project_open.as_deref()?;
        let title = self
            .open_project_ref()
            .map(|project| project.title.clone())
            .unwrap_or_else(|| {
                let vault_name = self
                    .vault
                    .as_ref()
                    .and_then(|view| view.vault.root().file_name())
                    .and_then(|name| name.to_str())
                    .unwrap_or("Vault");
                project_tab_title(path, vault_name)
            });
        Some((title, ViewTab::Project))
    }

    /// Bring the open project dashboard back to the content surface.
    pub(super) fn show_project_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_open.is_none() || self.calendar_editor.is_some() {
            return;
        }
        self.pane = SidebarPane::Projects;
        self.showing_view = true;
        // The page may have been hidden while a note changed its tasks; refresh the
        // combined project/task pass like any pane entry.
        self.load_projects(window, cx);
        self.load_calendar(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn tab_strip(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let accent = crate::theme::accent(theme);
        let hover = theme.list_hover;
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let border = theme.border;
        let paths: Vec<&str> = self.tabs.iter().map(|tab| tab.path.as_str()).collect();
        let labels = tab_labels(&paths);
        let view = self.view_tab_label();
        let selected = if self.is_dashboard_open() {
            Some(self.tabs.len())
        } else {
            self.active
        };
        let mut tabs: Vec<Tab> = Vec::with_capacity(self.tabs.len() + 1);
        for (index, tab) in self.tabs.iter().enumerate() {
            // `refresh_word_counts` settles `dirty` at frame start; calling
            // `is_dirty` here would repeat its rope compare for every dirty tab.
            let dirty = tab.dirty;
            let label = labels[index].clone();
            let group = format!("tab-hover:{}", tab.path);
            let mut item = Tab::new()
                .label(label)
                .group(group.clone())
                .aria_label(format!(
                    "{}{}",
                    tab.path,
                    if dirty { " (unsaved)" } else { "" }
                ))
                .selected(Some(index) == selected)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.activate_tab(index, window, cx);
                }));
            if dirty {
                // The kit pads the label 12px inside; pull it back so the dot
                // sits beside the title instead of hanging off the tab's edge.
                item = item.prefix(
                    div()
                        .id(format!("tab-dirty:{}", tab.path))
                        .test_support()
                        .aria_label("unsaved")
                        .ml(rems(scale::MARK))
                        .mr(-rems(scale::X2))
                        .size(rems(scale::MARK))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(accent),
                );
            }
            let closing = item.suffix(
                // Mirror the dirty dot's inset so the hover background keeps
                // the same breathing room from the tab's right edge.
                div()
                    .opacity(0.)
                    .mr(rems(scale::MARK))
                    .group_hover(group, |this| this.opacity(1.))
                    .child(
                        Button::new(format!("tab-close:{}", tab.path))
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Close))
                            .accessibility_label(format!(
                                "Close {}{}",
                                tab.path,
                                if dirty { " (unsaved)" } else { "" }
                            ))
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.close_tab(index, window, cx);
                            })),
                    ),
            );
            tabs.push(closing);
        }
        if let Some((label, kind)) = &view {
            let kind = *kind;
            let view_index = self.tabs.len();
            let mut item = Tab::new()
                .label(label.clone())
                .group("tab-hover:view")
                .aria_label(label.clone())
                .selected(selected == Some(view_index))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, window, cx| match kind {
                        ViewTab::Calendar => this.show_calendar(window, cx),
                        ViewTab::Project => this.show_project_view(window, cx),
                        ViewTab::Garden => this.show_garden(window, cx),
                    }),
                );
            let close_label = format!("Close {label}");
            item = item.suffix(
                div()
                    .opacity(0.)
                    .mr(rems(scale::MARK))
                    .group_hover("tab-hover:view", |this| this.opacity(1.))
                    .child(
                        Button::new("tab-close:view")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Close))
                            .accessibility_label(close_label)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                match kind {
                                    ViewTab::Calendar => this.close_calendar(window, cx),
                                    ViewTab::Project => this.close_project(window, cx),
                                    ViewTab::Garden => this.close_garden(window, cx),
                                }
                            })),
                    ),
            );
            tabs.push(item);
        }
        let mode = self
            .active_tab()
            .filter(|_| !self.is_dashboard_open())
            .map(|tab| {
                let mode = if tab.preview {
                    PREVIEW_MODE
                } else if tab.live {
                    LIVE_MODE
                } else {
                    SOURCE_MODE
                };
                div()
                    .id("note-mode")
                    .role(Role::Button)
                    .test_support()
                    .aria_label(mode)
                    .flex()
                    .items_center()
                    .h(px(scale::BAR_PX))
                    .px_3()
                    .border_l_1()
                    .border_color(border)
                    .text_sm()
                    .text_color(muted)
                    .cursor_pointer()
                    .hover(move |button| button.bg(hover).text_color(foreground))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_preview(&TogglePreview, window, cx);
                    }))
                    .child(mode)
                    .into_any_element()
            });
        // An empty bar would open a menu with nothing in it.
        let has_tabs = !tabs.is_empty();
        let mut bar = TabBar::new("note-tabs")
            .w_full()
            .menu(has_tabs)
            .max_width(rems(scale::TAB_MAX).to_pixels(window.rem_size()))
            .track_scroll(&self.tab_scroll)
            // The kit's Tab is a fixed 32px at every zoom; match it so the tab
            // fills the strip instead of floating between two bands of bar.
            // shortcut: tabs stay 32px while their text zooms; upgrade when
            // gpui-kit sizes tabs in rem.
            .h(px(scale::BAR_PX))
            .bg(theme.sidebar)
            .children(tabs);
        if let Some(selected) = selected {
            bar = bar.selected_index(selected);
        }
        if let Some(mode) = mode {
            bar = bar.suffix(div().flex().items_center().child(mode));
        }
        let preview = self.active_tab().is_some_and(|tab| tab.preview);
        // Save and Preview act on a note, so they are meaningless while the
        // calendar/project view tab is the selected one.
        let view_selected = selected == Some(self.tabs.len()) && view.is_some();
        // shortcut: one menu for the strip, acting on the active tab; the kit
        // TabBar only accepts Tab children, upgrade when per-tab menus matter.
        div()
            .id("tab-strip")
            .test_support()
            .relative()
            .w_full()
            .flex()
            .items_center()
            .child(bar)
            // The kit keeps the selected tab's left hairline even when the tab
            // meets the pane seam, where it would double the sidebar divider.
            // Merge the first tab into the pane; scrolled strips have already
            // clipped that edge.
            .when(
                selected == Some(0) && self.tab_scroll.offset().x == px(0.),
                |strip| {
                    strip.child(
                        div()
                            .id("tab-seam")
                            .test_support()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(px(scale::HAIRLINE_PX))
                            .bg(theme.tokens.tab_active),
                    )
                },
            )
            .context_menu({
                let shell = cx.entity().downgrade();
                move |menu, _, _| {
                    let Some(index) = selected else {
                        return menu;
                    };
                    let save = shell.clone();
                    let close = shell.clone();
                    let preview_shell = shell.clone();
                    menu.item(PopupMenuItem::new("Save").disabled(view_selected).on_click(
                        move |_, window, cx| {
                            let _ = save.update(cx, |this, cx| {
                                this.save_note(&SaveNote, window, cx);
                            });
                        },
                    ))
                    .item(
                        PopupMenuItem::new("Close tab").on_click(move |_, window, cx| {
                            let _ = close.update(cx, |this, cx| {
                                this.close_tab(index, window, cx);
                            });
                        }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Preview")
                            .disabled(view_selected)
                            .checked(preview)
                            .on_click(move |_, window, cx| {
                                let _ = preview_shell.update(cx, |this, cx| {
                                    this.toggle_preview(&TogglePreview, window, cx);
                                });
                            }),
                    )
                }
            })
            .into_any_element()
    }
}
