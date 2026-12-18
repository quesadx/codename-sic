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
    pub(crate) fn can_close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.can_quit_with(window, cx, true)
    }

    pub(crate) fn can_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.can_quit_with(window, cx, false)
    }

    fn can_quit_with(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        closes_window: bool,
    ) -> bool {
        self.quit_closes_window = closes_window;
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            self.palette = None;
            cx.notify();
            return false;
        }
        if closes_window {
            if !self.flush_all_drawings(window, cx) {
                return false;
            }
            let dirty = self.dirty_note_paths(cx);
            if !dirty.is_empty() {
                self.open_quit_prompt(dirty, window, cx);
                return false;
            }
            return true;
        }

        // Quit guards every open ksic window, not only the one that asked.
        let self_id = cx.entity_id();
        let others: Vec<(AnyWindowHandle, Entity<Shell>)> = Self::live_windows(cx)
            .into_iter()
            .filter(|(_, shell)| shell.entity_id() != self_id)
            .collect();
        for (_, shell) in &others {
            if shell.read(&*cx).calendar_editor.is_some() {
                self.show_notice(
                    Notice::info(
                        "Finish or cancel the event in the other window first.".to_owned(),
                    ),
                    cx,
                );
                cx.notify();
                return false;
            }
        }
        if !self.flush_all_drawings(window, cx) {
            return false;
        }
        for (_, shell) in &others {
            let saved = shell.update(cx, |shell, cx| shell.flush_drawings_quiet(cx));
            if !saved {
                self.show_notice(
                    Notice::danger(
                        "Another window has a drawing that could not be saved.".to_owned(),
                    ),
                    cx,
                );
                cx.notify();
                return false;
            }
        }
        let mut dirty = self.dirty_note_paths(cx);
        for (_, shell) in &others {
            let mut paths = shell.update(cx, |shell, cx| shell.dirty_note_paths(cx));
            dirty.append(&mut paths);
        }
        if !dirty.is_empty() {
            self.open_quit_prompt(dirty, window, cx);
            return false;
        }
        true
    }

    fn dirty_note_paths(&self, cx: &App) -> Vec<String> {
        self.notes()
            .filter(|tab| tab.is_dirty(cx))
            .map(|tab| tab.path.clone())
            .collect()
    }

    /// Ask before quitting or closing with dirty tabs; Save writes them all first.
    fn open_quit_prompt(
        &mut self,
        dirty: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.quit_prompt_open {
            return;
        }
        let Some(first) = dirty.first().cloned() else {
            return;
        };
        self.quit_prompt_open = true;
        // The dialog owns the next key; do not strand the palette under it.
        self.palette = None;
        self.open_menu = None;
        let leaving = if self.quit_closes_window {
            "closing"
        } else {
            "quitting"
        };
        let question = if dirty.len() == 1 {
            format!("Save changes to {first} before {leaving}?")
        } else {
            let mut names = dirty.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            if dirty.len() > 3 {
                names.push_str(", …");
            }
            format!(
                "{} notes have unsaved changes: {names}. Save them all before {leaving}?",
                dirty.len()
            )
        };
        let prompt = if self.quit_closes_window {
            UnsavedPrompt::CloseWindow
        } else {
            UnsavedPrompt::Quit
        };
        self.open_unsaved_prompt(prompt, question, window, cx);
        cx.notify();
    }

    pub(super) fn cancel_quit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quit_prompt_open = false;
        self.quit_closes_window = false;
        self.focus_active_note(window, cx);
        cx.notify();
    }

    pub(super) fn save_quit_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.quit_prompt_open = false;
        let closes_window = self.quit_closes_window;
        self.quit_closes_window = false;
        let saved = if closes_window {
            self.save_all_dirty(window, cx)
        } else {
            self.save_all_dirty_all(window, cx)
        };
        if saved {
            if closes_window {
                window.remove_window();
            } else {
                cx.quit();
            }
        }
        cx.notify();
    }

    /// Write every dirty tab in this window; a failed save activates that tab and stops.
    fn save_all_dirty(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let dirty: Vec<usize> = self
            .note_entries()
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

    /// Write every dirty tab in this and every other open window.
    fn save_all_dirty_all(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.save_all_dirty(window, cx) {
            return false;
        }
        let self_id = cx.entity_id();
        let others: Vec<Entity<Shell>> = Self::live_windows(cx)
            .into_iter()
            .filter(|(_, shell)| shell.entity_id() != self_id)
            .map(|(_, shell)| shell)
            .collect();
        for shell in others {
            let saved = shell.update(cx, |shell, cx| {
                let dirty: Vec<usize> = shell
                    .note_entries()
                    .filter(|(_, tab)| tab.is_dirty(cx))
                    .map(|(index, _)| index)
                    .collect();
                dirty.into_iter().all(|index| shell.try_save_tab(index, cx))
            });
            if !saved {
                self.show_notice(
                    Notice::danger(
                        "Another window has unsaved changes that could not be saved.".to_owned(),
                    ),
                    cx,
                );
                cx.notify();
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

    /// Whether the active note editor owns keyboard focus.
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
        if self.palette.is_some()
            || self.calendar_editor.is_some()
            || self.view_selected()
            || self.math_form_visible()
        {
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
    /// preview, a view tab or an empty pane.
    pub(super) fn focus_active_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.math_form_visible() {
            return;
        }
        let editor_visible = !self.view_selected()
            && self
                .active_tab()
                .is_some_and(|tab| !tab.preview && matches!(&tab.body, NoteBody::Loaded { .. }));
        if editor_visible {
            self.focus_editor(window, cx);
        } else {
            window.focus(&self.focus, cx);
        }
    }

    /// f5: swap the active tab between the Live editor and the reading view.
    ///
    /// Focus leaves the hidden editor for the shell in reading mode, so typing
    /// cannot silently change a buffer nobody can see. Returning restores the
    /// tab's editing mode, Live or Source.
    pub(super) fn toggle_preview(
        &mut self,
        _: &TogglePreview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.view_selected() {
            return;
        }
        let Some(index) = self.focused_active_index() else {
            return;
        };
        let Some(tab) = self.note_mut(index) else {
            return;
        };
        let entering = !tab.preview;
        if entering && let NoteBody::Loaded { editor, .. } = &tab.body {
            let text = editor.read(cx).text().to_owned();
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

    /// Switch the active tab between Live and Source on the same buffer.
    ///
    /// Source clears the Markdown style without touching the text, caret or
    /// undo history, so toggling back is lossless.
    pub(super) fn toggle_source(
        &mut self,
        _: &ToggleSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.view_selected() {
            return;
        }
        let Some(note) = self.active_tab_mut() else {
            return;
        };
        if note.preview {
            return;
        }
        let NoteBody::Loaded { editor, .. } = &note.body else {
            return;
        };
        note.live = !note.live;
        // Heading line heights change with the style; bring the caret back
        // into view on the next frame.
        note.reveal_caret = true;
        let live = note.live;
        let editor = editor.clone();
        let style = crate::theme::syntax_style(cx);
        editor.update(cx, |editor, cx| {
            if live {
                editor.set_markdown_style(style, cx);
            } else {
                editor.clear_markdown_style(cx);
            }
        });
        self.focus_editor(window, cx);
        cx.notify();
    }

    /// Scroll the active editor so its caret stays visible after an edit.
    ///
    /// Zorite lays the caret out during its paint, so the offset is applied on
    /// the next frame, once `caret_screen_bounds` is fresh.
    pub(super) fn reveal_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.active_tab_mut() else {
            return;
        };
        if note.preview || !note.reveal_caret {
            return;
        }
        note.reveal_caret = false;
        let NoteBody::Loaded { editor, .. } = &note.body else {
            return;
        };
        let editor = editor.clone();
        let scroll = note.scroll.clone();
        let entity = cx.entity().entity_id();
        window.on_next_frame(move |_window, cx| {
            let Some(caret) = editor.read(cx).caret_screen_bounds() else {
                return;
            };
            let margin = px(scale::SCROLL_MARGIN_PX);
            let viewport = scroll.bounds();
            let top_limit = viewport.top() + margin;
            let bottom_limit = viewport.bottom() - margin;
            let delta = if caret.top() < top_limit {
                top_limit - caret.top()
            } else if caret.bottom() > bottom_limit {
                bottom_limit - caret.bottom()
            } else {
                px(0.)
            };
            if delta != px(0.) {
                let offset = scroll.offset();
                let max = scroll.max_offset();
                // GPUI scrolls down with a negative Y offset.
                let y = (offset.y + delta).min(px(0.)).max(-max.y);
                scroll.set_offset(point(offset.x, y));
                // A scroll-only change leaves the editor's paint cached; its
                // own invalidation makes the scrolled rows paint this frame.
                editor.update(cx, |_, cx| cx.notify());
                cx.notify(entity);
            }
        });
    }

    /// ctrl-s: re-read the file, then write only if nobody changed it under us.
    ///
    /// The guard read and the atomic write run in the background; the landing marks
    /// the tab saved as of the text snapshotted here, so keys typed meanwhile stay dirty.
    pub(super) fn save_note(&mut self, _: &SaveNote, window: &mut Window, cx: &mut Context<Self>) {
        // The event form is modal; saving the note behind it would write a file
        // the user cannot see instead of the event they are editing.
        if self.palette.is_some() || self.calendar_editor.is_some() {
            return;
        }
        if self.drawing_selected() {
            self.save_selected_drawing(cx);
            return;
        }
        if self.focused_active_index().is_none() {
            return;
        }
        self.start_save_active(window, cx);
    }

    fn start_save_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.focused_active_index() else {
            return;
        };
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(note) = self.note_mut(index) else {
            return;
        };
        // A detected conflict stays until the user reloads or overwrites; a save key
        // says so instead of doing nothing.
        if note.conflict {
            self.show_notice(
                Notice::info(
                    "This note changed on disk. Reload it or overwrite the file first.".to_owned(),
                ),
                cx,
            );
            return;
        }
        if note.saving {
            return;
        }
        let (loaded_hash, text) = match &note.body {
            NoteBody::Loaded { hash, editor, .. } => (*hash, editor.read(cx).text().to_owned()),
            _ => return,
        };
        note.saving = true;
        let path = note.path.clone();
        let work_path = path.clone();
        let snapshot = text.clone();
        self.spawn_guarded(
            window,
            cx,
            move || match vault.read_note(&work_path) {
                Ok(disk) if disk.hash == loaded_hash => vault
                    .write_note(&work_path, &text)
                    .map_err(|error| SaveError::Write(error.to_string())),
                _ => Err(SaveError::Conflict),
            },
            |_| true,
            move |shell, result, window, cx| {
                // The tab may have closed or been renamed while the write ran.
                if let Some(note) = shell.notes_mut().find(|note| note.path == path) {
                    note.saving = false;
                    match result {
                        Ok(hash) => note.finish_save(snapshot, hash, cx),
                        Err(SaveError::Conflict) => {
                            note.conflict = true;
                            note.message = None;
                        }
                        Err(SaveError::Write(message)) => note.message = Some(message),
                    }
                }
                cx.notify();
                shell.reindex_links_if_visible(window, cx);
            },
        );
        cx.notify();
    }

    /// Save one tab, re-reading the file first; returns whether the buffer is now safe.
    pub(super) fn try_save_tab(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return false;
        };
        let Some(note) = self.note_mut(index) else {
            return false;
        };
        // A detected conflict stays until the user reloads or overwrites. A running
        // background save would make this guard read see its own write as a conflict.
        if note.conflict || note.saving {
            return false;
        }
        let (loaded_hash, editor, text) = match &note.body {
            NoteBody::Loaded { hash, editor, .. } => {
                (*hash, editor.clone(), editor.read(cx).text().to_owned())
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
                let saved = SavedText {
                    len: text.len(),
                    hash,
                };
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
        let Some(index) = self.focused_active_index() else {
            return false;
        };
        self.try_save_tab(index, cx)
    }

    /// Take the on-disk version, dropping the buffer.
    pub(super) fn reload_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(index) = self.focused_active_index() else {
            return;
        };
        let Some(path) = self.note(index).map(|tab| tab.path.clone()) else {
            return;
        };
        match vault.read_note(&path) {
            Ok(content) => {
                if let Some(note) = self.note_mut(index) {
                    note.set_loaded(Ok(content), window, cx);
                }
                // Reload replaces the editor entity, taking the focused buffer with
                // it; hand focus to the new buffer so typing keeps working.
                self.focus_active_note(window, cx);
            }
            Err(error) => {
                if let Some(note) = self.note_mut(index) {
                    note.message = Some(error.to_string());
                }
            }
        }
        cx.notify();
        self.reindex_links_if_visible(window, cx);
    }

    /// Retry a note whose read failed; a second failure shows its error again.
    pub(super) fn retry_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(index) = self.focused_active_index() else {
            return;
        };
        let Some(path) = self.note(index).map(|tab| tab.path.clone()) else {
            return;
        };
        let result = vault.read_note(&path);
        if let Some(note) = self.note_mut(index) {
            note.set_loaded(result, window, cx);
        }
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// Explicitly write the buffer over a newer on-disk version.
    pub(super) fn overwrite_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(index) = self.focused_active_index() else {
            return;
        };
        let Some(note) = self.note_mut(index) else {
            return;
        };
        let (editor, text) = match &note.body {
            NoteBody::Loaded { editor, .. } => (editor.clone(), editor.read(cx).text().to_owned()),
            _ => return,
        };
        match vault.write_note(&note.path, &text) {
            Ok(hash) => {
                let saved = SavedText {
                    len: text.len(),
                    hash,
                };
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
        self.reindex_links_if_visible(window, cx);
    }

    pub(super) fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reload_view(window, cx);
        self.rescan_index(window, cx);
    }

    /// Apply a watcher batch. The watcher already updated the index, so this only
    /// refreshes views, and only reloads the tree when the file listing moved: our
    /// own saves also fire the watcher and must not reset the tree selection.
    // shortcut: a changed task inside an existing note refreshes Tasks only while it is
    // visible, and the calendar reloads only with a listing change, upgrade when
    // calendar files change under the app without a note moving.
    pub(super) fn external_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.vault.is_none() {
            return;
        }
        // The index just caught up with the disk, so every Garden is out of date.
        Self::garden_changed(cx);
        // A clean buffer follows the disk; a dirty one keeps its text and meets the
        // conflict banner on save.
        self.refresh_open_notes(window, cx);
        self.refresh_open_drawings(window, cx);
        let Some(view) = &self.vault else {
            return;
        };
        let moved = open_vault(view.vault.root()).is_ok_and(|opened| {
            opened.notes != view.notes
                || opened.drawings != view.drawings
                || opened.files != view.files
                || opened.folders != view.folders
        });
        if moved {
            self.reload_view(window, cx);
        }
    }

    /// Re-read open notes whose file changed under the app, leaving dirty ones alone.
    fn refresh_open_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let mut stale = Vec::new();
        for tab in self.notes() {
            let NoteBody::Loaded { hash, .. } = &tab.body else {
                continue;
            };
            if tab.is_dirty(cx) {
                continue;
            }
            match vault.read_note(&tab.path) {
                Ok(content) if content.hash != *hash => stale.push((tab.path.clone(), content)),
                _ => {}
            }
        }
        for (path, content) in stale {
            self.apply_tab_text(&path, content, window, cx);
        }
    }

    fn reload_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                    drawings: opened.drawings,
                    files: opened.files,
                    folders: opened.folders,
                    selected: None,
                });
                self.error = None;
                // Open tabs keep their buffers; the active note may be gone on disk.
                self.rebuild_tree();
                self.sync_selection();
                if self.calendar_view().is_some() {
                    self.load_calendar(window, cx);
                }
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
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
        self.expand_to(&path, cx);
        cx.notify();
    }
}
