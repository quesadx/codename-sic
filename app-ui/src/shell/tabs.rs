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
                NoteBody::Loaded { editor, .. } => {
                    match_offset(&editor.read(cx).text().to_string(), &query)
                }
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
        editor.update(cx, |state, cx| state.set_selected_range(offset..offset, cx));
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
        let index = match mode {
            OpenMode::Replace => match self.active {
                Some(index) if self.tabs.get(index).is_some_and(|tab| tab.is_dirty(cx)) => {
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.message = None;
                    }
                    self.pending_replace = Some(PendingReplace {
                        tab: index,
                        target: path,
                    });
                    cx.notify();
                    return false;
                }
                Some(index) => {
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.path = path;
                    }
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
        self.start_load(index, window, cx);
        true
    }

    /// Close a tab, asking first when it holds unsaved changes.
    pub(super) fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        // The strip's last index is the calendar or project view tab.
        if index == self.tabs.len() {
            if self.calendar.is_some() {
                self.close_calendar(window, cx);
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
        // A fixed px width overflows when the buttons scale with rem.
        let width = window.rem_size() * 32.;
        let shell = cx.entity().downgrade();
        let cancel = shell.clone();
        let discard = shell.clone();
        let save = shell.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let cancel = cancel.clone();
            let discard = discard.clone();
            let save = save.clone();
            let closed = shell.clone();
            let question = question.clone();
            dialog
                .w(width)
                .entrance(DialogEntrance::None)
                .title("Close note?")
                .close_button(false)
                .child(
                    div()
                        .id("close-prompt")
                        .test_support()
                        .aria_label(question.clone())
                        .child(question),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new("close-cancel")
                                .label("Cancel")
                                .ghost()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = cancel.update(cx, |shell, cx| {
                                        shell.cancel_close_prompt(window, cx);
                                    });
                                }),
                        )
                        .child(
                            Button::new("close-discard")
                                .label("Discard")
                                .danger()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = discard.update(cx, |shell, cx| {
                                        shell.discard_close_prompt(window, cx);
                                    });
                                }),
                        )
                        .child(Button::new("close-save").label("Save").primary().on_click(
                            move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = save.update(cx, |shell, cx| {
                                    shell.save_close_prompt(window, cx);
                                });
                            },
                        )),
                )
                .on_close(move |_, _, cx| {
                    let _ = closed.update(cx, |shell, cx| {
                        shell.close_prompt = None;
                        cx.notify();
                    });
                })
        });
        cx.notify();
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
        window: &mut Window,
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
            editor.update(cx, |state, cx| state.set_value(text.clone(), window, cx));
            *saved = editor.read(cx).text().clone();
            *loaded_hash = hash;
            tab.words = WordCount::new(editor.read(cx).text());
            tab.pending_change = false;
            tab.edits_applied = false;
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
        self.start_load(pending.tab, window, cx);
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
        self.start_load(pending.tab, window, cx);
    }

    pub(super) fn cancel_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_replace = None;
        self.pending_caret = None;
        self.sync_selection();
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// The tab that stands for the open calendar or project surface.
    fn view_tab_label(&self) -> Option<(String, bool)> {
        if self.calendar.is_some() {
            return Some(("Calendar".to_owned(), true));
        }
        let path = self.project_open.as_deref()?;
        let title = self
            .open_project_record()
            .map(|record| record.project.title.clone())
            .or_else(|| {
                Path::new(path)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| path.to_owned());
        Some((title, false))
    }

    /// Bring the open project dashboard back to the content surface.
    pub(super) fn show_project_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project_open.is_none() || self.calendar_editor.is_some() {
            return;
        }
        self.pane = SidebarPane::Projects;
        self.showing_view = true;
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
                        .ml(rems(0.375))
                        .mr(-rems(0.5))
                        .size(rems(0.375))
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
                    .mr(rems(0.375))
                    .group_hover(group, |this| this.opacity(1.))
                    .child(
                        Button::new(format!("tab-close:{}", tab.path))
                            .ghost()
                            .xsmall()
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
        if let Some((label, is_calendar)) = &view {
            let target_is_calendar = *is_calendar;
            let view_index = self.tabs.len();
            let mut item = Tab::new()
                .label(label.clone())
                .group("tab-hover:view")
                .aria_label(label.clone())
                .selected(selected == Some(view_index))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if target_is_calendar {
                        this.show_calendar(window, cx);
                    } else {
                        this.show_project_view(window, cx);
                    }
                }));
            let close_label = format!("Close {label}");
            item = item.suffix(
                div()
                    .opacity(0.)
                    .mr(rems(0.375))
                    .group_hover("tab-hover:view", |this| this.opacity(1.))
                    .child(
                        Button::new("tab-close:view")
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Close))
                            .accessibility_label(close_label)
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                if target_is_calendar {
                                    this.close_calendar(window, cx);
                                } else {
                                    this.close_project(window, cx);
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
                let mode = if tab.preview { PREVIEW_MODE } else { RAW_MODE };
                div()
                    .id("note-mode")
                    .role(Role::Button)
                    .test_support()
                    .aria_label(mode)
                    .flex()
                    .items_center()
                    .h(px(32.))
                    .px_3()
                    .border_l_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(muted)
                    .cursor_pointer()
                    .hover(move |button| button.bg(hover).text_color(foreground))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.toggle_preview(&TogglePreview, window, cx);
                    }))
                    .child(mode)
                    .into_any_element()
            });
        let mut bar = TabBar::new("note-tabs")
            .w_full()
            .menu(true)
            .max_width(rems(15.).to_pixels(window.rem_size()))
            .track_scroll(&self.tab_scroll)
            // The kit's Tab is a fixed 32px at every zoom; match it so the tab
            // fills the strip instead of floating between two bands of bar.
            // shortcut: tabs stay 32px while their text zooms; upgrade when
            // gpui-kit sizes tabs in rem.
            .h(px(32.))
            .bg(theme.sidebar)
            .children(tabs);
        if let Some(selected) = selected {
            bar = bar.selected_index(selected);
        }
        // The new-tab control stays at the end of the strip, where a browser and
        // Zed put it, so starting a note never depends on the palette.
        let new_tab = Button::new("new-tab")
            .ghost()
            .xsmall()
            .icon(Icon::new(IconName::Plus))
            .accessibility_label("New note")
            .tooltip("New note")
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.new_note_prompt(&NewNote, window, cx);
            }));
        let mut suffix = div().flex().items_center().child(new_tab);
        if let Some(mode) = mode {
            suffix = suffix.child(mode);
        }
        bar = bar.suffix(suffix);
        let preview = self.active_tab().is_some_and(|tab| tab.preview);
        // Save and Preview act on a note, so they are meaningless while the
        // calendar/project view tab is the selected one.
        let view_selected = selected == Some(self.tabs.len()) && view.is_some();
        // shortcut: one menu for the strip, acting on the active tab; the kit
        // TabBar only accepts Tab children, upgrade when per-tab menus matter.
        div()
            .id("tab-strip")
            .test_support()
            .w_full()
            .flex()
            .items_center()
            .child(bar)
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

    pub(super) fn pending_replace_prompt(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(pending) = &self.pending_replace else {
            return div().into_any_element();
        };
        let theme = cx.theme();
        let question = format!(
            "Save changes to {} before opening {}?",
            self.tabs
                .get(pending.tab)
                .map_or("the active note", |tab| tab.path.as_str()),
            pending.target
        );
        div()
            .id("replace-prompt")
            .test_support()
            .aria_label(question.clone())
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(theme.foreground)
            .child(div().flex_1().min_w_0().child(question))
            .child(
                Button::new("replace-save")
                    .label("Save")
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.save_dirty_prompt(window, cx);
                    })),
            )
            .child(
                Button::new("replace-discard")
                    .label("Discard")
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.discard_dirty_prompt(window, cx);
                    })),
            )
            .child(
                Button::new("replace-cancel")
                    .label("Cancel")
                    .xsmall()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.cancel_dirty_prompt(window, cx);
                    })),
            )
            .into_any_element()
    }
}
