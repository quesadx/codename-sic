//! Tabs: the `Tab` enum's accessors and selection rules, note lifecycle, save
//! prompts and the tab strip.

use super::*;

impl Tab {
    /// The workspace entry that reopens this tab.
    pub(super) fn entry(&self) -> Option<TabEntry> {
        Some(match self {
            Self::Note(note) => TabEntry::Note(note.path.clone()),
            Self::Home => TabEntry::View(ViewEntry::Home),
            Self::Calendar(_) => TabEntry::View(ViewEntry::Calendar),
            Self::Garden(_) => TabEntry::View(ViewEntry::Garden),
            Self::Tasks(_) => TabEntry::View(ViewEntry::Tasks),
            Self::Drawing(drawing) => TabEntry::View(ViewEntry::Drawing {
                path: drawing.path.clone(),
            }),
            Self::Projects => TabEntry::View(ViewEntry::Projects),
            Self::Project(page) => TabEntry::View(ViewEntry::Project {
                folder: page.folder.clone(),
            }),
        })
    }

    pub(super) fn as_note(&self) -> Option<&NoteView> {
        match self {
            Self::Note(note) => Some(note),
            _ => None,
        }
    }

    pub(super) fn as_note_mut(&mut self) -> Option<&mut NoteView> {
        match self {
            Self::Note(note) => Some(note),
            _ => None,
        }
    }
}

/// Which tabs a lookup may name: a view kind is a singleton, a project page is one
/// per marker, a note one per path.
impl Shell {
    pub(super) fn note(&self, index: usize) -> Option<&NoteView> {
        self.tabs.get(index)?.as_note()
    }

    pub(super) fn note_mut(&mut self, index: usize) -> Option<&mut NoteView> {
        self.tabs.get_mut(index)?.as_note_mut()
    }

    pub(super) fn notes(&self) -> impl Iterator<Item = &NoteView> {
        self.tabs.iter().filter_map(Tab::as_note)
    }

    pub(super) fn notes_mut(&mut self) -> impl Iterator<Item = &mut NoteView> {
        self.tabs.iter_mut().filter_map(Tab::as_note_mut)
    }

    /// Note tabs with their strip index.
    pub(super) fn note_entries(&self) -> impl DoubleEndedIterator<Item = (usize, &NoteView)> {
        self.tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| Some((index, tab.as_note()?)))
    }

    /// The note tab for `path`.
    pub(super) fn tab_index(&self, path: &str) -> Option<usize> {
        self.note_entries()
            .find(|(_, note)| note.path == path)
            .map(|(index, _)| index)
    }

    /// A view or project page, not a note, is on the content surface.
    pub(super) fn view_selected(&self) -> bool {
        self.selected
            .and_then(|index| self.tabs.get(index))
            .is_some_and(|tab| tab.as_note().is_none())
    }

    pub(super) fn home_index(&self) -> Option<usize> {
        self.tabs.iter().position(|tab| matches!(tab, Tab::Home))
    }

    pub(super) fn home_selected(&self) -> bool {
        self.selected
            .is_some_and(|index| self.home_index() == Some(index))
    }

    /// Find or open the Home tab and select it.
    pub(super) fn open_home_tab(&mut self) {
        let index = self.home_index().unwrap_or_else(|| {
            self.tabs.push(Tab::Home);
            self.tabs.len() - 1
        });
        self.select_tab(index);
    }

    pub(super) fn calendar_index(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| matches!(tab, Tab::Calendar(_)))
    }

    /// The Calendar tab's state, selected or not.
    pub(super) fn calendar_view(&self) -> Option<&CalendarView> {
        self.tabs.iter().find_map(|tab| match tab {
            Tab::Calendar(view) => Some(view),
            _ => None,
        })
    }

    pub(super) fn calendar_view_mut(&mut self) -> Option<&mut CalendarView> {
        self.tabs.iter_mut().find_map(|tab| match tab {
            Tab::Calendar(view) => Some(view),
            _ => None,
        })
    }

    /// The Calendar is the tab on the content surface.
    pub(super) fn calendar_selected(&self) -> bool {
        self.selected
            .is_some_and(|index| self.calendar_index() == Some(index))
    }

    /// The Calendar tab is on the content surface and the sidebar is not asking for a
    /// lens of its own, so the calendar keys, status and rail cell apply.
    pub(super) fn calendar_surface(&self) -> bool {
        self.calendar_selected()
    }

    pub(super) fn garden_index(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| matches!(tab, Tab::Garden(_)))
    }

    pub(super) fn garden_view(&self) -> Option<&GardenView> {
        self.tabs.iter().find_map(|tab| match tab {
            Tab::Garden(view) => Some(view),
            _ => None,
        })
    }

    pub(super) fn garden_view_mut(&mut self) -> Option<&mut GardenView> {
        self.tabs.iter_mut().find_map(|tab| match tab {
            Tab::Garden(view) => Some(view),
            _ => None,
        })
    }

    pub(super) fn garden_selected(&self) -> bool {
        self.selected
            .is_some_and(|index| self.garden_index() == Some(index))
    }

    pub(super) fn tasks_index(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| matches!(tab, Tab::Tasks(_)))
    }

    /// The Tasks tab's state, selected or not.
    pub(super) fn tasks_view(&self) -> Option<&TasksView> {
        self.tabs.iter().find_map(|tab| match tab {
            Tab::Tasks(view) => Some(view),
            _ => None,
        })
    }

    pub(super) fn tasks_view_mut(&mut self) -> Option<&mut TasksView> {
        self.tabs.iter_mut().find_map(|tab| match tab {
            Tab::Tasks(view) => Some(view),
            _ => None,
        })
    }

    /// The Tasks tab is on the content surface.
    pub(super) fn tasks_selected(&self) -> bool {
        self.selected
            .is_some_and(|index| self.tasks_index() == Some(index))
    }

    /// The Tasks tab is on the content surface and the sidebar is not asking for a
    /// lens of its own, so the Tasks keys, status and rail cell apply. Like the
    /// calendar, a lens picked while a view is open takes the keys and the status.
    pub(super) fn tasks_surface(&self) -> bool {
        self.tasks_selected()
    }

    pub(super) fn project_index(&self, folder: &str) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| matches!(tab, Tab::Project(page) if page.folder == folder))
    }

    pub(super) fn projects_index(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| matches!(tab, Tab::Projects))
    }

    pub(super) fn projects_selected(&self) -> bool {
        self.selected
            .and_then(|index| self.tabs.get(index))
            .is_some_and(|tab| matches!(tab, Tab::Projects))
    }

    /// The Projects list is on the content surface and no lens is asking for the
    /// keys, like the Tasks view.
    pub(super) fn projects_surface(&self) -> bool {
        self.projects_selected()
    }

    /// A project hub is on the content surface and owns the keys.
    pub(super) fn hub_surface(&self) -> bool {
        self.selected_project().is_some()
    }

    /// The folder of the project hub on the content surface.
    pub(super) fn selected_project(&self) -> Option<&str> {
        match self.tabs.get(self.selected?)? {
            Tab::Project(page) => Some(&page.folder),
            _ => None,
        }
    }

    /// The folder of the project the hub code acts on: the selected page, else the
    /// last page opened. Pane keys, capture and the sidebar keep reading a page that
    /// a note tab is hiding.
    pub(super) fn project_folder(&self) -> Option<&str> {
        self.selected_project().or_else(|| {
            self.tabs.iter().rev().find_map(|tab| match tab {
                Tab::Project(page) => Some(page.folder.as_str()),
                _ => None,
            })
        })
    }

    /// Select a tab without loading anything; the caller owns pane, loads and focus.
    pub(super) fn select_tab(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.selected = Some(index);
        if matches!(self.tabs[index], Tab::Note(_)) {
            self.active = Some(index);
        }
        self.tab_scroll.scroll_to_item(index);
        self.save_workspace();
    }

    /// Find or open the Calendar tab and select it, loading its data on first open.
    pub(super) fn open_calendar_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = match self.calendar_index() {
            Some(index) => index,
            None => {
                self.tabs.push(Tab::Calendar(CalendarView::new(
                    jiff::ZonedDateTime::now().date(),
                )));
                self.load_calendar(window, cx);
                self.tabs.len() - 1
            }
        };
        self.select_tab(index);
    }

    /// Find or open the Garden tab and select it.
    pub(super) fn open_garden_tab(&mut self) {
        let index = match self.garden_index() {
            Some(index) => index,
            None => {
                self.tabs.push(Tab::Garden(GardenView::default()));
                self.tabs.len() - 1
            }
        };
        self.select_tab(index);
    }

    /// Find or open the Tasks tab and select it.
    pub(super) fn open_tasks_tab(&mut self) {
        let index = match self.tasks_index() {
            Some(index) => index,
            None => {
                self.tabs.push(Tab::Tasks(TasksView::default()));
                self.tabs.len() - 1
            }
        };
        self.select_tab(index);
    }

    /// Find or open the hub tab for a project folder and select it.
    pub(super) fn open_project_tab(&mut self, folder: &str) {
        let index = match self.project_index(folder) {
            Some(index) => index,
            None => {
                self.tabs.push(Tab::Project(ProjectTab {
                    folder: folder.to_owned(),
                }));
                self.tabs.len() - 1
            }
        };
        self.select_tab(index);
    }

    /// Find or open the Projects list tab and select it.
    pub(super) fn open_projects_tab(&mut self) {
        let index = match self.projects_index() {
            Some(index) => index,
            None => {
                self.tabs.push(Tab::Projects);
                self.tabs.len() - 1
            }
        };
        self.select_tab(index);
    }

    /// Enter the selected tab's surface when it is a view: pane, loads and focus,
    /// the same path a click on its tab takes. A note needs nothing.
    pub(super) fn enter_selected_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_selected()
            && let Some(index) = self.selected
        {
            // A restored Calendar has never read its events, and one reached by
            // closing its neighbour may be stale; entering it reads them again.
            if self.calendar_selected() {
                self.load_calendar(window, cx);
            }
            self.activate_tab(index, window, cx);
        }
    }

    /// Take a tab out of the strip and keep both pointers on the tabs they named.
    /// `selected` and `active` only ever become `None` here; the caller picks what
    /// replaces them.
    fn take_tab(&mut self, index: usize) -> Option<Tab> {
        if index >= self.tabs.len() {
            return None;
        }
        let tab = self.tabs.remove(index);
        let shift = |pointer: &mut Option<usize>| {
            *pointer = match *pointer {
                Some(at) if at == index => None,
                Some(at) if at > index => Some(at - 1),
                other => other,
            };
        };
        shift(&mut self.selected);
        shift(&mut self.active);
        Some(tab)
    }

    /// The note nearest `index`: the first to its right, else the last to its left.
    fn nearest_note(&self, index: usize) -> Option<usize> {
        self.tabs
            .iter()
            .enumerate()
            .skip(index)
            .find(|(_, tab)| tab.as_note().is_some())
            .map(|(at, _)| at)
            .or_else(|| {
                self.tabs[..index.min(self.tabs.len())]
                    .iter()
                    .rposition(|tab| tab.as_note().is_some())
            })
    }

    /// Read a tab's file without blocking the UI thread; a stale result is ignored.
    pub(super) fn start_load(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.note(index).map(|tab| tab.path.clone()) else {
            return;
        };
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        self.load_seq = self.load_seq.wrapping_add(1);
        let load_id = self.load_seq;
        let Some(tab) = self.note_mut(index) else {
            return;
        };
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
                let Some(tab) = shell.note_mut(index) else {
                    return;
                };
                if tab.load_id != load_id || tab.path != path {
                    return;
                }
                tab.set_loaded(result, window, cx);
                if shell.selected == Some(index) {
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
                NoteBody::Loaded { editor, .. } => match_offset(editor.read(cx).text(), &query)
                    .map(|offset| {
                        // A task needle's anchor is not part of the text the caret marks.
                        offset
                            + query
                                .strip_prefix(TASK_CARET_ANCHOR)
                                .map_or(0, |_| TASK_CARET_ANCHOR.len())
                    }),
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

    /// Select a tab of any kind. A note takes the Notes pane; a view takes its own
    /// pane and reloads, like entering it from the rail.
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
        match self.tabs.get(index) {
            None => {}
            Some(Tab::Note(_)) => self.activate_note_tab(index, window, cx),
            Some(Tab::Home) => self.show_home(window, cx),
            Some(Tab::Calendar(_)) => self.show_calendar(window, cx),
            Some(Tab::Garden(_)) => self.show_garden(window, cx),
            Some(Tab::Tasks(_)) => self.show_tasks(window, cx),
            Some(Tab::Drawing(_)) => self.show_drawing(index, window, cx),
            Some(Tab::Projects) => self.show_projects(window, cx),
            Some(Tab::Project(page)) => {
                let folder = page.folder.clone();
                self.show_project_view(&folder, window, cx);
            }
        }
    }

    fn activate_note_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.note(index).map(|tab| tab.path.clone()) else {
            return;
        };
        self.pending_replace = None;
        self.select_tab(index);
        let stale_caret = self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending != &path);
        if stale_caret {
            self.pending_caret = None;
        }
        self.sync_selection();
        self.focus_active_note(window, cx);
        // The right panel follows the note you are in.
        self.load_panel_backlinks(window, cx);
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
        // The surface returns to the note you are in; a view tab stays in the strip.
        self.selected = self.active;
        let mut replace_now = false;
        let index = match mode {
            OpenMode::Replace => match self.active {
                Some(index) if self.note(index).is_some_and(|tab| tab.is_dirty(cx)) => {
                    let from = self
                        .note(index)
                        .map(|tab| tab.path.clone())
                        .unwrap_or_default();
                    if let Some(tab) = self.note_mut(index) {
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
                    if let Some(tab) = self.note_mut(index) {
                        tab.path = path;
                    }
                    replace_now = true;
                    index
                }
                None => {
                    self.tabs.push(Tab::Note(NoteView::loading(path, cx)));
                    self.tabs.len() - 1
                }
            },
            OpenMode::NewTab => {
                self.tabs.push(Tab::Note(NoteView::loading(path, cx)));
                self.tabs.len() - 1
            }
        };
        self.select_tab(index);
        self.sync_selection();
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
        let Some(path) = self.note(index).map(|tab| tab.path.clone()) else {
            return;
        };
        self.load_seq = self.load_seq.wrapping_add(1);
        let load_id = self.load_seq;
        if let Some(tab) = self.note_mut(index) {
            // A read still in flight for this tab must not land after this one.
            tab.load_id = load_id;
        }
        let result = vault.read_note(&path);
        if let Some(tab) = self.note_mut(index) {
            // A replace swaps the note under the same tab; start at the top
            // instead of the previous note's offset.
            tab.scroll.set_offset(point(px(0.), px(0.)));
            tab.set_loaded(result, window, cx);
        }
        if self.selected == Some(index) {
            self.focus_active_note(window, cx);
        }
        self.apply_pending_caret(window, cx);
        self.refresh_links_if_visible(window, cx);
        cx.notify();
    }

    /// ctrl-w: close the selected tab.
    pub(super) fn close_active_tab(
        &mut self,
        _: &CloseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.selected {
            self.close_tab(index, window, cx);
        }
    }

    /// ctrl-tab / ctrl-shift-tab: select the next or previous tab in strip order.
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
        let Some(active) = self.selected else {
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
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        if matches!(tab, Tab::Drawing(_)) {
            self.close_drawing(index, window, cx);
            return;
        }
        let Tab::Note(tab) = tab else {
            self.close_view_tab(index, window, cx);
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

    /// Remove a note tab, activating its right neighbour note, else the left. With
    /// no note left, a selected tab gives way to the nearest view.
    fn remove_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.note(index) else {
            return;
        };
        let path = tab.path.clone();
        let closed_selected = self.selected == Some(index);
        let closed_active = self.active == Some(index);
        self.pending_replace = None;
        if self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending == &path)
        {
            self.pending_caret = None;
        }
        self.take_tab(index);
        if closed_active {
            self.active = self.nearest_note(index);
        }
        if closed_selected {
            self.selected = self
                .active
                .or_else(|| (index < self.tabs.len()).then_some(index))
                .or_else(|| index.checked_sub(1));
        }
        if let Some(selected) = self.selected {
            self.tab_scroll.scroll_to_item(selected);
        }
        self.sync_selection();
        self.save_workspace();
        if closed_selected && self.view_selected() {
            self.enter_selected_view(window, cx);
        } else if closed_active || closed_selected {
            // Closing the note you are in refocuses the shell or its successor,
            // even while a view hides it.
            self.focus_active_note(window, cx);
        }
        cx.notify();
    }

    /// Close a view or project page tab. When it was selected the surface returns
    /// to the note you are in, else to the nearest tab.
    pub(super) fn close_view_tab(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        let Some(closed_selected) = self.drop_view_tab(index) else {
            return;
        };
        if !closed_selected {
            cx.notify();
            return;
        }
        if self.view_selected() {
            self.enter_selected_view(window, cx);
        } else {
            self.show_notes(window, cx);
        }
    }

    /// Take a view tab out of the strip and move the surface off it when it was
    /// selected, touching neither pane nor focus. Returns whether it was selected,
    /// or `None` when `index` is not a view tab.
    pub(super) fn drop_view_tab(&mut self, index: usize) -> Option<bool> {
        if index >= self.tabs.len() || self.note(index).is_some() {
            return None;
        }
        let closed_selected = self.selected == Some(index);
        self.take_tab(index);
        if closed_selected {
            self.selected = self
                .active
                .or_else(|| (index < self.tabs.len()).then_some(index))
                .or_else(|| index.checked_sub(1));
        }
        self.save_workspace();
        Some(closed_selected)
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
        let Some(tab) = self.notes_mut().find(|tab| tab.path == path) else {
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
        self.note_entries()
            .find(|(_, tab)| tab.path == path && tab.is_dirty(cx))
            .map(|(index, _)| index)
    }

    pub(super) fn save_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_replace.take() else {
            return;
        };
        self.select_tab(pending.tab);
        if !self.try_save_active(cx) {
            // The target never opened, so a search caret for it is stale.
            self.pending_caret = None;
            self.focus_active_note(window, cx);
            cx.notify();
            return;
        }
        if let Some(tab) = self.note_mut(pending.tab) {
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
        self.select_tab(pending.tab);
        if let Some(tab) = self.note_mut(pending.tab) {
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

    /// A view tab's title and the stable key its element ids hang on.
    fn view_tab_identity(&self, tab: &Tab) -> Option<(String, String)> {
        match tab {
            Tab::Note(_) => None,
            Tab::Home => Some(("Home".to_owned(), "view:home".to_owned())),
            Tab::Calendar(_) => Some(("Calendar".to_owned(), "view:calendar".to_owned())),
            Tab::Garden(_) => Some(("Garden".to_owned(), "view:garden".to_owned())),
            Tab::Tasks(_) => Some(("Tasks".to_owned(), "view:tasks".to_owned())),
            Tab::Projects => Some(("Projects".to_owned(), "view:projects".to_owned())),
            Tab::Drawing(drawing) => Some((
                display_name(drawing.path.rsplit('/').next().unwrap_or(&drawing.path)).to_owned(),
                format!("drawing:{}", drawing.path),
            )),
            Tab::Project(page) => Some((
                self.project_title(&page.folder),
                format!("view:project:{}", page.folder),
            )),
        }
    }

    /// The window title: what is open, a mark when it has unsaved text, the vault, the app.
    pub(super) fn title_text(&self) -> String {
        let open = match self.selected.and_then(|index| self.tabs.get(index)) {
            Some(Tab::Note(note)) => {
                let mark = if note.dirty { "* " } else { "" };
                Some(format!("{mark}{}", display_name(&note.path)))
            }
            Some(tab) => self.view_tab_identity(tab).map(|(label, _)| label),
            None => None,
        };
        let vault = self.vault.as_ref().map(|view| view.name.clone());
        let mut parts: Vec<String> = open.into_iter().chain(vault).collect();
        parts.push("ksic".to_owned());
        parts.join(" - ")
    }

    /// A project page's title: the loaded project's, else its folder name.
    pub(super) fn project_title(&self, folder: &str) -> String {
        if let ProjectState::Loaded(projects) = &self.projects
            && let Some(project) = projects.by_folder(folder)
        {
            return project.title.clone();
        }
        folder.rsplit('/').next().unwrap_or(folder).to_owned()
    }

    /// Bring a project page back to the content surface.
    pub(super) fn show_project_view(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.project_index(folder).is_none() || self.calendar_editor.is_some() {
            return;
        }
        self.open_project_tab(folder);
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
        let paths: Vec<&str> = self.notes().map(|tab| tab.path.as_str()).collect();
        let labels = tab_labels(&paths);
        let selected = self.selected;
        let mut note_ordinal = 0;
        let mut tabs: Vec<TabItem> = Vec::with_capacity(self.tabs.len());
        for (index, tab) in self.tabs.iter().enumerate() {
            let Tab::Note(tab) = tab else {
                let Some((label, key)) = self.view_tab_identity(&self.tabs[index]) else {
                    continue;
                };
                let group = format!("tab-hover:{key}");
                let close_label = format!("Close {label}");
                let item = TabItem::new()
                    .min_h(rems(scale::BAR))
                    .label(label.clone())
                    .group(group.clone())
                    .aria_label(label)
                    .selected(selected == Some(index))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.activate_tab(index, window, cx);
                    }))
                    .on_mouse_down(
                        gpui_kit::MouseButton::Right,
                        cx.listener(move |this, _: &gpui_kit::MouseDownEvent, window, cx| {
                            if this.selected != Some(index) {
                                this.activate_tab(index, window, cx);
                            }
                        }),
                    )
                    .suffix(
                        div()
                            .opacity(0.)
                            .mr(rems(scale::MARK))
                            .group_hover(group, |this| this.opacity(1.))
                            .child(
                                Button::new(format!("tab-close:{key}"))
                                    .ghost()
                                    .small()
                                    .icon(Icon::new(IconName::Close))
                                    .tooltip("Close tab")
                                    .accessibility_label(close_label)
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.close_tab(index, window, cx);
                                        },
                                    )),
                            ),
                    );
                tabs.push(item);
                continue;
            };
            // `refresh_word_counts` settles `dirty` at frame start; calling
            // `is_dirty` here would repeat its rope compare for every dirty tab.
            let dirty = tab.dirty;
            let label = labels[note_ordinal].clone();
            note_ordinal += 1;
            let group = format!("tab-hover:{}", tab.path);
            // The tree, Home and search hide the Markdown suffix; a tab says the same.
            let mut item = TabItem::new()
                .min_h(rems(scale::BAR))
                .label(display_name(&label).to_owned())
                .group(group.clone())
                .aria_label(format!(
                    "{}{}",
                    tab.path,
                    if dirty { " (unsaved)" } else { "" }
                ))
                .selected(Some(index) == selected)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.activate_tab(index, window, cx);
                }))
                // The strip's one menu acts on the selected tab, so a right-click
                // selects the tab under the pointer first.
                .on_mouse_down(
                    gpui_kit::MouseButton::Right,
                    cx.listener(move |this, _: &gpui_kit::MouseDownEvent, window, cx| {
                        if this.selected != Some(index) {
                            this.activate_tab(index, window, cx);
                        }
                    }),
                );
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
                            .tooltip("Close tab")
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
        let mode = self
            .active_tab()
            .filter(|_| !self.view_selected())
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
                    // Same height as the bar and the right panel's header, so the
                    // divider never overshoots and the two headers line up.
                    .h(rems(scale::BAR))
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
            // Same rem height as the right panel's header so the two line up
            // at every zoom. The kit pins a Tab to 32px, so each tab carries a
            // `min_h` of the same height to fill the strip.
            // shortcut: min_h stretches the tab box, its inner label stays kit-sized;
            // upgrade when gpui-kit sizes tabs in rem.
            .h(rems(scale::BAR))
            .bg(theme.sidebar)
            .children(tabs);
        if let Some(selected) = selected {
            bar = bar.selected_index(selected);
        }
        if let Some(mode) = mode {
            bar = bar.suffix(div().flex().items_center().child(mode));
        }
        let preview = self.active_tab().is_some_and(|tab| tab.preview);
        // Save and Preview act on a note, so they are meaningless while a view tab
        // is the selected one.
        let view_selected = self.view_selected();
        // One menu for the strip: the kit TabBar only accepts Tab children. A right-click
        // selects its tab first and the rows read the selection when they run.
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
                    if selected.is_none() {
                        return menu;
                    }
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
                                if let Some(selected) = this.selected {
                                    this.close_tab(selected, window, cx);
                                }
                            });
                        }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Reading view")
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
