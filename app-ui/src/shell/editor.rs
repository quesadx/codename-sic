//! Note selection, saving, reload/overwrite and editor focus.

use super::*;

impl Shell {
    pub(super) fn select(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return false;
        }
        let Some(path) = self
            .vault
            .as_ref()
            .and_then(|vault| vault.notes.get(index).cloned())
        else {
            return false;
        };
        if let Some(vault) = &mut self.vault {
            vault.selected = Some(index);
        }
        self.open_note(path, OpenMode::Replace, window, cx)
    }

    /// Open a note by vault-relative path through the toolbar's selection path.
    ///
    /// Returns false when the note is no longer in the remembered list.
    pub(super) fn open_vault_note(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self.vault.as_ref().and_then(|vault| {
            // `notes` is sorted, so this is a binary search.
            vault
                .notes
                .binary_search_by(|note| note.as_str().cmp(path))
                .ok()
        }) else {
            return false;
        };
        self.pane = SidebarPane::Notes;
        self.select(index, window, cx)
    }

    pub(super) fn refuse_editor_switch(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.calendar_editor.as_mut() {
            editor.message = Some("Save or cancel the event first.".to_owned());
        }
        cx.notify();
    }

    /// Whether the app may exit without losing an unsaved buffer or event draft.
    ///
    /// Dirty tabs open the quit dialog; the event form keeps its inline refusal.
    /// Both the Quit action and the window close button use this rule.
    pub(crate) fn can_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            self.palette = None;
            cx.notify();
            return false;
        }
        if self.tabs.iter().any(|tab| tab.is_dirty(cx)) {
            self.open_quit_prompt(window, cx);
            return false;
        }
        true
    }

    /// Ask before quitting with dirty tabs; Save writes them all first.
    fn open_quit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.quit_prompt_open {
            return;
        }
        let dirty: Vec<String> = self
            .tabs
            .iter()
            .filter(|tab| tab.is_dirty(cx))
            .map(|tab| tab.path.clone())
            .collect();
        let Some(first) = dirty.first().cloned() else {
            return;
        };
        self.quit_prompt_open = true;
        // The dialog owns the next key; do not strand the palette under it.
        self.palette = None;
        self.open_menu = None;
        let question = if dirty.len() == 1 {
            format!("Save changes to {first} before quitting?")
        } else {
            let mut names = dirty.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            if dirty.len() > 3 {
                names.push_str(", …");
            }
            format!(
                "{} notes have unsaved changes: {names}. Save them all before quitting?",
                dirty.len()
            )
        };
        let shell = cx.entity().downgrade();
        let cancel = shell.clone();
        let discard = shell.clone();
        let save = shell.clone();
        // A fixed px width overflows when the buttons scale with rem.
        let width = window.rem_size() * 32.;
        window.open_dialog(cx, move |dialog, _, _| {
            let cancel = cancel.clone();
            let discard = discard.clone();
            let save = save.clone();
            let closed = shell.clone();
            let question = question.clone();
            dialog
                .w(width)
                .entrance(DialogEntrance::None)
                .title("Quit sic?")
                .close_button(false)
                .child(
                    div()
                        .id("quit-prompt")
                        .test_support()
                        .aria_label(question.clone())
                        .child(question),
                )
                .footer(
                    DialogFooter::new()
                        .child(Button::new("quit-cancel").label("Cancel").ghost().on_click(
                            move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = cancel.update(cx, |shell, cx| {
                                    shell.cancel_quit_prompt(window, cx);
                                });
                            },
                        ))
                        .child(
                            Button::new("quit-discard")
                                .label("Discard")
                                .danger()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = discard.update(cx, |shell, _| {
                                        shell.quit_prompt_open = false;
                                    });
                                    cx.quit();
                                }),
                        )
                        .child(Button::new("quit-save").label("Save").primary().on_click(
                            move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = save.update(cx, |shell, cx| {
                                    shell.save_quit_prompt(window, cx);
                                });
                            },
                        )),
                )
                .on_close(move |_, _, cx| {
                    let _ = closed.update(cx, |shell, cx| {
                        shell.quit_prompt_open = false;
                        cx.notify();
                    });
                })
        });
        cx.notify();
    }

    pub(super) fn cancel_quit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quit_prompt_open = false;
        self.focus_active_note(window, cx);
        cx.notify();
    }

    pub(super) fn save_quit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quit_prompt_open = false;
        if self.save_all_dirty(window, cx) {
            cx.quit();
        }
        cx.notify();
    }

    /// Write every dirty tab; a failed save activates that tab and stops.
    fn save_all_dirty(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let dirty: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| tab.is_dirty(cx))
            .map(|(index, _)| index)
            .collect();
        for index in dirty {
            if !self.try_save_tab(index, cx) {
                // The conflict banner lives on the tab, so bring it into view.
                self.activate_tab(index, window, cx);
                return false;
            }
        }
        true
    }

    pub(super) fn quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_quit(window, cx) {
            cx.quit();
        }
    }

    /// Whether the active raw editor owns keyboard focus.
    pub(super) fn editor_focused(&self, window: &Window, cx: &App) -> bool {
        self.active_tab().is_some_and(|note| {
            !note.preview
                && match &note.body {
                    NoteBody::Loaded { editor, .. } => {
                        editor.read(cx).focus_handle(cx).is_focused(window)
                    }
                    _ => false,
                }
        })
    }

    /// Hand keyboard focus to the active tab's editor when its buffer is visible.
    pub(super) fn focus_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.is_dashboard_open() {
            return;
        }
        if let Some(note) = self.active_tab()
            && !note.preview
            && let NoteBody::Loaded { editor, .. } = &note.body
        {
            editor.update(cx, |state, cx| state.focus(window, cx));
        }
    }

    /// Focus the visible buffer, or the shell while it is loading, failed, or in
    /// preview, a dashboard or an empty pane.
    pub(super) fn focus_active_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.calendar_editor.is_some() {
            return;
        }
        let editor_visible = !self.is_dashboard_open()
            && self
                .active_tab()
                .is_some_and(|tab| !tab.preview && matches!(&tab.body, NoteBody::Loaded { .. }));
        if editor_visible {
            self.focus_editor(window, cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    /// f5: swap the active tab between the raw editor and a preview of its buffer.
    ///
    /// Focus leaves the hidden editor for the shell in preview mode, so typing
    /// cannot silently change a buffer nobody can see.
    pub(super) fn toggle_preview(
        &mut self,
        _: &TogglePreview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.is_dashboard_open() {
            return;
        }
        let Some(index) = self.active else {
            return;
        };
        let Some(tab) = self.tabs.get_mut(index) else {
            return;
        };
        let entering = !tab.preview;
        if entering && let NoteBody::Loaded { editor, .. } = &tab.body {
            let text = editor.read(cx).value().to_string();
            let lines = preview_line_count(&text);
            if lines > PREVIEW_MAX_LINES {
                tab.message = Some(preview_limit_message(lines));
                cx.notify();
                return;
            }
            tab.preview = true;
            tab.message = None;
            tab.sync_preview(&text, cx);
            window.focus(&self.focus, cx);
        } else if entering {
            tab.preview = true;
            tab.message = None;
            window.focus(&self.focus, cx);
        } else {
            tab.preview = false;
            tab.message = None;
            self.focus_editor(window, cx);
        }
        cx.notify();
    }

    /// ctrl-s: re-read the file, then write only if nobody changed it under us.
    // shortcut: the guard read and the save run on the UI thread; move them to the
    // background executor when notes grow large.
    pub(super) fn save_note(&mut self, _: &SaveNote, window: &mut Window, cx: &mut Context<Self>) {
        // The event form is modal; saving the note behind it would write a file
        // the user cannot see instead of the event they are editing.
        if self.palette.is_some() || self.calendar_editor.is_some() {
            return;
        }
        if self.active.is_none() {
            return;
        }
        self.try_save_active(cx);
        cx.notify();
        self.refresh_tasks_if_visible(window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    /// Save one tab, re-reading the file first; returns whether the buffer is now safe.
    pub(super) fn try_save_tab(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return false;
        };
        let Some(note) = self.tabs.get_mut(index) else {
            return false;
        };
        // A detected conflict stays until the user reloads or overwrites.
        if note.conflict {
            return false;
        }
        let (loaded_hash, editor, text) = match &note.body {
            NoteBody::Loaded { hash, editor, .. } => {
                (*hash, editor.clone(), editor.read(cx).value().to_string())
            }
            _ => return false,
        };
        match vault.read_note(&note.path) {
            Ok(disk) if disk.hash == loaded_hash => {}
            _ => {
                note.conflict = true;
                note.message = None;
                cx.notify();
                return false;
            }
        }
        match vault.write_note(&note.path, &text) {
            Ok(hash) => {
                let saved = editor.read(cx).text().clone();
                note.body = NoteBody::Loaded {
                    saved,
                    hash,
                    editor,
                };
                note.dirty = false;
                note.message = None;
                true
            }
            Err(error) => {
                note.message = Some(error.to_string());
                false
            }
        }
    }

    pub(super) fn try_save_active(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.active else {
            return false;
        };
        self.try_save_tab(index, cx)
    }

    /// Take the on-disk version, dropping the buffer.
    pub(super) fn reload_note(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(index) = self.active else {
            return;
        };
        let Some(path) = self.tabs.get(index).map(|tab| tab.path.clone()) else {
            return;
        };
        match vault.read_note(&path) {
            Ok(content) => {
                if let Some(note) = self.tabs.get_mut(index) {
                    note.set_loaded(Ok(content), window, cx);
                }
                // Reload replaces the editor entity, taking the focused buffer with
                // it; hand focus to the new buffer so typing keeps working.
                self.focus_active_note(window, cx);
            }
            Err(error) => {
                if let Some(note) = self.tabs.get_mut(index) {
                    note.message = Some(error.to_string());
                }
            }
        }
        cx.notify();
        self.refresh_tasks_if_visible(window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    /// Explicitly write the buffer over a newer on-disk version.
    pub(super) fn overwrite_note(
        &mut self,
        _: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(index) = self.active else {
            return;
        };
        let Some(note) = self.tabs.get_mut(index) else {
            return;
        };
        let (editor, text) = match &note.body {
            NoteBody::Loaded { editor, .. } => {
                (editor.clone(), editor.read(cx).value().to_string())
            }
            _ => return,
        };
        match vault.write_note(&note.path, &text) {
            Ok(hash) => {
                let saved = editor.read(cx).text().clone();
                note.body = NoteBody::Loaded {
                    saved,
                    hash,
                    editor,
                };
                note.dirty = false;
                note.conflict = false;
                note.message = None;
                note.sync_preview(&text, cx);
            }
            Err(error) => note.message = Some(error.to_string()),
        }
        cx.notify();
        self.refresh_tasks_if_visible(window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    pub(super) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self
            .vault
            .as_ref()
            .map(|vault| vault.vault.root().to_path_buf())
        else {
            return;
        };
        match open_vault(&root) {
            Ok(opened) => {
                self.vault = Some(VaultView {
                    vault: opened.vault,
                    name: opened.name,
                    notes: opened.notes,
                    folders: opened.folders,
                    selected: None,
                });
                self.error = None;
                // Open tabs keep their buffers; the active note may be gone on disk.
                self.rebuild_tree();
                self.sync_selection();
                if self.calendar.is_some() {
                    self.load_calendar(window, cx);
                }
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
        self.refresh_tasks_if_visible(window, cx);
        self.rescan_index(window, cx);
    }

    pub(super) fn reload_notes(
        &mut self,
        _: &ReloadNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_none() {
            self.reload(window, cx);
        }
    }

    /// Move the Notes highlight through the visible tree; Enter opens it.
    pub(super) fn move_selection(&mut self, key: &str, cx: &mut Context<Self>) {
        // Rows, not vault order: folders put their notes before the root's own.
        let Some(vault) = &self.vault else {
            return;
        };
        let visible: Vec<usize> = self.tree.visible_notes().collect();
        let Some(&last) = visible.last() else {
            return;
        };
        let current = vault
            .selected
            .and_then(|selected| visible.iter().position(|&index| index == selected));
        let next = match key {
            "up" => current.map_or(last, |position| visible[position.saturating_sub(1)]),
            "down" => current.map_or(visible[0], |position| {
                visible[(position + 1).min(visible.len() - 1)]
            }),
            "home" => visible[0],
            "end" => last,
            _ => return,
        };
        let path = vault.notes[next].clone();
        let Some(vault) = &mut self.vault else {
            return;
        };
        vault.selected = Some(next);
        self.expand_to(&path);
        cx.notify();
    }
}
