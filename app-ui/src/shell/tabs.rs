//! Tabs: the `Tab` enum's accessors and selection rules, note lifecycle, save
//! prompts and the tab strip.

use super::split::SplitExitAction;
use super::strip::Slot;
use super::*;

impl Tab {
    /// The workspace entry that reopens this tab.
    pub(super) fn entry(&self) -> Option<TabEntry> {
        Some(match self {
            Self::Note(note) => TabEntry::Note(note.path.clone()),
            Self::Home => TabEntry::View(ViewEntry::Home),
            Self::Calendar(_) => TabEntry::View(ViewEntry::Calendar),
            Self::Garden(_) => TabEntry::View(ViewEntry::Garden),
            Self::Drawing(drawing) => TabEntry::View(ViewEntry::Drawing {
                path: drawing.path.clone(),
            }),
            Self::File(path) => TabEntry::View(ViewEntry::File { path: path.clone() }),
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

/// Which tabs a lookup may name: a view kind is a singleton, a note one per path.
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

    /// A view, not a note, is on the focused content surface.
    pub(super) fn view_selected(&self) -> bool {
        self.focused_tab()
            .is_some_and(|tab| tab.as_note().is_none())
    }

    /// The main pane shows a view tab rather than a note.
    pub(super) fn main_view_selected(&self) -> bool {
        self.selected
            .and_then(|index| self.tabs.get(index))
            .is_some_and(|tab| tab.as_note().is_none())
    }

    pub(super) fn home_index(&self) -> Option<usize> {
        self.tabs.iter().position(|tab| matches!(tab, Tab::Home))
    }

    pub(super) fn home_selected(&self) -> bool {
        self.focused_tab()
            .is_some_and(|tab| matches!(tab, Tab::Home))
    }

    /// Find or open the Home tab and select it.
    pub(super) fn open_home_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = match self.home_index() {
            Some(index) if self.is_split_tab(index) => {
                self.focus_split(window, cx);
                return;
            }
            Some(index) => index,
            None => {
                self.tabs.push(Tab::Home);
                self.tabs.len() - 1
            }
        };
        self.select_tab(index, cx);
        cx.notify();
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

    /// The Calendar is the tab on the focused content surface.
    pub(super) fn calendar_selected(&self) -> bool {
        self.focused_tab()
            .is_some_and(|tab| matches!(tab, Tab::Calendar(_)))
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

    /// A vault file (note, drawing, other file) is on the focused content surface, so the
    /// rail's Notes cell is lit; sidebar visibility is the toggle's job, not Notes'.
    pub(super) fn notes_selected(&self) -> bool {
        self.focused_tab()
            .is_some_and(|tab| matches!(tab, Tab::Note(_) | Tab::Drawing(_) | Tab::File(_)))
    }

    pub(super) fn garden_selected(&self) -> bool {
        self.focused_tab()
            .is_some_and(|tab| matches!(tab, Tab::Garden(_)))
    }

    pub(super) fn select_tab(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.tabs.len() || self.is_split_tab(index) {
            return;
        }
        self.selected = Some(index);
        self.split_focused = false;
        if matches!(self.tabs[index], Tab::Note(_)) {
            self.active = Some(index);
        }
        self.tab_scroll.scroll_to_item(index);
        self.save_workspace(cx);
    }

    /// Find or open the Calendar tab and select it, loading its data on first open.
    pub(super) fn open_calendar_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = match self.calendar_index() {
            Some(index) => {
                // A restored tab behind another one never read its events; read them
                // now, but only then, so switching back to a loaded Calendar stays free.
                if matches!(self.calendar_data, CalendarLoad::Loading) {
                    self.load_calendar(window, cx);
                }
                if self.is_split_tab(index) {
                    self.focus_split(window, cx);
                    return;
                }
                index
            }
            None => {
                self.tabs.push(Tab::Calendar(CalendarView::new(
                    jiff::ZonedDateTime::now().date(),
                )));
                self.load_calendar(window, cx);
                self.tabs.len() - 1
            }
        };
        self.select_tab(index, cx);
    }

    /// Find or open the Garden tab and select it.
    pub(super) fn open_garden_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = match self.garden_index() {
            Some(index) if self.is_split_tab(index) => {
                self.focus_split(window, cx);
                return;
            }
            Some(index) => index,
            None => {
                self.tabs.push(Tab::Garden(GardenView::default()));
                self.tabs.len() - 1
            }
        };
        self.select_tab(index, cx);
    }

    /// Enter the main pane's selected tab surface when it is a view: pane, loads
    /// and focus, the same path a click on its tab takes. A note needs nothing.
    pub(super) fn enter_selected_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.main_view_selected()
            && let Some(index) = self.selected
        {
            // A restored Calendar has never read its events, and one reached by
            // closing its neighbour may be stale; entering it reads them again.
            if matches!(self.tabs.get(index), Some(Tab::Calendar(_))) {
                self.load_calendar(window, cx);
            }
            self.split_focused = false;
            let was_split = false;
            self.activate_main_tab(index, was_split, window, cx);
        }
    }

    /// Take a tab out of the strip and keep both pointers on the tabs they named.
    /// `selected` and `active` only ever become `None` here; the caller picks what
    /// replaces them.
    pub(super) fn take_tab(&mut self, index: usize) -> Option<Tab> {
        if index >= self.tabs.len() {
            return None;
        }
        let tab = self.tabs.remove(index);
        if let Tab::File(path) = &tab {
            self.pdf.close(path);
        }
        let shift = |pointer: &mut Option<usize>| {
            *pointer = match *pointer {
                Some(at) if at == index => None,
                Some(at) if at > index => Some(at - 1),
                other => other,
            };
        };
        shift(&mut self.selected);
        shift(&mut self.active);
        match self.split.as_mut() {
            Some(split) if split.tab == index => {
                self.split = None;
                self.split_focused = false;
                self.split_exit = None;
                self.split_enter = None;
            }
            Some(split) if split.tab > index => split.tab -= 1,
            _ => {}
        }
        Some(tab)
    }

    /// The note nearest `index`: the first to its right, else the last to its left.
    pub(super) fn nearest_note(&self, index: usize) -> Option<usize> {
        let split = self.split.map(|split| split.tab);
        self.tabs
            .iter()
            .enumerate()
            .skip(index)
            .find(|(at, tab)| tab.as_note().is_some() && Some(*at) != split)
            .map(|(at, _)| at)
            .or_else(|| {
                self.tabs[..index.min(self.tabs.len())]
                    .iter()
                    .enumerate()
                    .rposition(|(at, tab)| tab.as_note().is_some() && Some(at) != split)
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
            let Some(tab) = self.main_active_tab() else {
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
        }) = self.main_active_tab()
        else {
            return false;
        };
        editor.update(cx, |state, cx| state.set_cursor(offset, cx));
        self.pending_caret = None;
        self.focus_active_note(window, cx);
        true
    }

    /// Select a tab of any kind. A note takes the Notes pane; a view takes its own
    /// pane and reloads, like entering it from the rail. A tab in the split pane
    /// focuses that pane instead of touching the main strip.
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
        if self.is_split_tab(index) {
            self.focus_split(window, cx);
            return;
        }
        self.activate_main_tab(index, false, window, cx);
    }

    fn activate_main_tab(
        &mut self,
        index: usize,
        _from_split: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        self.split_focused = false;
        match self.tabs.get(index) {
            None => {}
            Some(Tab::Note(_)) => self.activate_note_tab(index, window, cx),
            Some(Tab::Home) => self.show_home(window, cx),
            Some(Tab::Calendar(_)) => {
                self.select_tab(index, cx);
                if matches!(self.calendar_data, CalendarLoad::Loading) {
                    self.load_calendar(window, cx);
                }
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Some(Tab::Garden(_)) => {
                self.select_tab(index, cx);
                self.ensure_garden(window, cx);
                window.focus(&self.focus, cx);
                cx.notify();
            }
            Some(Tab::Drawing(_)) => self.show_drawing(index, window, cx),
            Some(Tab::File(_)) => self.show_file_tab(index, window, cx),
        }
    }

    /// The unsupported file path of the focused tab, if it is one.
    pub(super) fn selected_file(&self) -> Option<&str> {
        match self.focused_tab()? {
            Tab::File(path) => Some(path.as_str()),
            _ => None,
        }
    }

    /// Bring a file tab to the content surface; it has no load of its own.
    pub(super) fn show_file_tab(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_split_tab(index) {
            self.focus_split(window, cx);
            return;
        }
        self.select_tab(index, cx);
        if let Some(path) = self.selected_file().map(str::to_owned)
            && pdf::is_pdf(&path)
        {
            self.open_pdf(&path, window, cx);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Open a non-note file from the tree in its own tab, or select its tab.
    pub(super) fn open_file(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return false;
        }
        let listed = self.vault.as_ref().is_some_and(|view| {
            view.files
                .binary_search_by(|file| file.as_str().cmp(path))
                .is_ok()
        });
        if !listed {
            return false;
        }
        let index = self
            .tabs
            .iter()
            .position(|tab| matches!(tab, Tab::File(open) if open == path))
            .unwrap_or_else(|| {
                self.tabs.push(Tab::File(path.to_owned()));
                self.tabs.len() - 1
            });
        self.activate_tab(index, window, cx);
        true
    }

    fn activate_note_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.note(index).map(|tab| tab.path.clone()) else {
            return;
        };
        self.pending_replace = None;
        self.select_tab(index, cx);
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
        self.select_tab(index, cx);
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

    /// ctrl-w: close the focused pane's tab.
    pub(super) fn close_active_tab(
        &mut self,
        _: &CloseTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.focused_tab_index() {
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
        let len = self.tabs.len();
        let mut next = active;
        for _ in 0..len {
            next = if forward {
                (next + 1) % len
            } else {
                (next + len - 1) % len
            };
            if !self.is_split_tab(next) {
                self.activate_tab(next, window, cx);
                return;
            }
        }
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
    /// no note left, a selected tab gives way to the nearest view. A split pane's
    /// tab closes on the pane's figure first.
    pub(super) fn remove_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.note(index).is_none() {
            return;
        }
        if self.is_split_tab(index) {
            self.begin_split_exit(SplitExitAction::Close, window, cx);
            return;
        }
        self.remove_tab_now(index, window, cx);
    }

    /// Remove a note tab now, without the split pane's figure.
    pub(super) fn remove_tab_now(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.note(index) else {
            return;
        };
        let path = tab.path.clone();
        let closed_selected = self.selected == Some(index);
        let closed_active = self.active == Some(index);
        let was_split = self.is_split_tab(index);
        self.pending_replace = None;
        if self
            .pending_caret
            .as_ref()
            .is_some_and(|(pending, _)| pending == &path)
        {
            self.pending_caret = None;
        }
        self.take_tab(index);
        if was_split {
            self.split_focused = false;
            self.sync_selection();
            self.save_workspace(cx);
            self.focus_active_note(window, cx);
            cx.notify();
            return;
        }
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
        self.save_workspace(cx);
        if closed_selected && self.main_view_selected() {
            self.enter_selected_view(window, cx);
        } else if closed_active || closed_selected {
            // Closing the note you are in refocuses the shell or its successor,
            // even while a view hides it.
            self.focus_active_note(window, cx);
        }
        cx.notify();
    }

    /// Close a view tab. When it was selected the surface returns
    /// to the note you are in, else to the nearest tab. A split pane's view closes
    /// on the pane's figure first.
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
        if self.is_split_tab(index) {
            self.begin_split_exit(SplitExitAction::Close, window, cx);
            return;
        }
        self.close_view_tab_now(index, window, cx);
    }

    /// Close a view tab now, without the split pane's figure.
    pub(super) fn close_view_tab_now(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_split = self.is_split_tab(index);
        let Some(closed_selected) = self.drop_view_tab(index, cx) else {
            return;
        };
        if was_split {
            self.split_focused = false;
            self.sync_selection();
            self.focus_active_note(window, cx);
            cx.notify();
            return;
        }
        if !closed_selected {
            cx.notify();
            return;
        }
        if self.main_view_selected() {
            self.enter_selected_view(window, cx);
        } else {
            self.show_notes(window, cx);
        }
    }

    /// Take a view tab out of the strip and move the surface off it when it was
    /// selected, touching neither pane nor focus. Returns whether it was selected,
    /// or `None` when `index` is not a view tab.
    pub(super) fn drop_view_tab(&mut self, index: usize, cx: &mut Context<Self>) -> Option<bool> {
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
        self.save_workspace(cx);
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
            *saved = SavedText::of(&current);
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
        self.select_tab(pending.tab, cx);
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
        self.save_workspace(cx);
        self.load_replace(pending.tab, window, cx);
        self.reindex_links_if_visible(window, cx);
    }

    pub(super) fn discard_dirty_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_replace.take() else {
            return;
        };
        self.select_tab(pending.tab, cx);
        if let Some(tab) = self.note_mut(pending.tab) {
            tab.path = pending.target;
        }
        self.sync_selection();
        self.save_workspace(cx);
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
    pub(super) fn view_tab_identity(&self, tab: &Tab) -> Option<(String, String)> {
        match tab {
            Tab::Note(_) => None,
            Tab::Home => Some(("Home".to_owned(), "view:home".to_owned())),
            Tab::Calendar(_) => Some(("Calendar".to_owned(), "view:calendar".to_owned())),
            Tab::Garden(_) => Some(("Garden".to_owned(), "view:garden".to_owned())),
            Tab::Drawing(drawing) => Some((
                display_name(
                    drawing.path.rsplit('/').next().unwrap_or(&drawing.path),
                    self.layout.show_extensions,
                )
                .to_owned(),
                format!("drawing:{}", drawing.path),
            )),
            Tab::File(path) => Some((
                path.rsplit('/').next().unwrap_or(path).to_owned(),
                format!("file:{path}"),
            )),
        }
    }

    /// The window title: what is focused, a mark when it has unsaved text, the vault, the app.
    pub(super) fn title_text(&self) -> String {
        let open = match self
            .focused_tab_index()
            .and_then(|index| self.tabs.get(index))
        {
            Some(Tab::Note(note)) => {
                let mark = if note.dirty { "* " } else { "" };
                Some(format!(
                    "{mark}{}",
                    display_name(&note.path, self.layout.show_extensions)
                ))
            }
            Some(tab) => self.view_tab_identity(tab).map(|(label, _)| label),
            None => None,
        };
        let vault = self.vault.as_ref().map(|view| view.name.clone());
        let mut parts: Vec<String> = open.into_iter().chain(vault).collect();
        parts.push("ksic".to_owned());
        parts.join(" - ")
    }

    pub(super) fn tab_strip(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let accent = crate::theme::accent(theme);
        let sidebar = theme.sidebar;
        let tab_active = theme.tokens.tab_active;
        let selected = self.selected;
        let shell = cx.entity().downgrade();
        let now = cx.background_executor().now();
        let rem = f32::from(window.rem_size());
        // The plan holds every child in order, collapsing slots included, so a
        // child's index is its position in the plan.
        let mut strip_indices: Vec<Option<usize>> =
            Vec::with_capacity(self.strip_motion.plan.len());
        let mut tabs: Vec<TabItem> = Vec::with_capacity(self.strip_motion.plan.len());
        for slot in &self.strip_motion.plan {
            let (index, label, enter) = match slot {
                Slot::Ghost {
                    label,
                    width,
                    tween,
                } => {
                    // Inert: a collapsing slot takes no click, drag or key.
                    tabs.push(
                        TabItem::new()
                            .min_h(rems(scale::BAR))
                            .label(label.clone())
                            .w(px(*width * rem * (1. - tween.eased(now))))
                            .flex_shrink_0()
                            .overflow_hidden(),
                    );
                    strip_indices.push(None);
                    continue;
                }
                Slot::Tab {
                    index,
                    label,
                    enter,
                    ..
                } => (*index, label.clone(), *enter),
            };
            let Some(tab) = self.tabs.get(index) else {
                continue;
            };
            let item = match tab {
                Tab::Note(tab) => {
                    // `settle_strip` already applied the display name.
                    let dirty = tab.dirty;
                    let group = format!("tab-hover:{}", tab.path);
                    let mut item = TabItem::new()
                        .min_h(rems(scale::BAR))
                        .label(label.clone())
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
                                    .on_click(cx.listener(
                                        move |this, _: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.close_tab(index, window, cx);
                                        },
                                    )),
                            ),
                    );
                    attach_tab_drag(
                        closing,
                        TabDrag {
                            index,
                            from_split: false,
                            label: label.into(),
                            dirty,
                        },
                        shell.clone(),
                    )
                }
                _ => {
                    let Some((view_label, key)) = self.view_tab_identity(tab) else {
                        continue;
                    };
                    let group = format!("tab-hover:{key}");
                    let close_label = format!("Close {view_label}");
                    let item = TabItem::new()
                        .min_h(rems(scale::BAR))
                        .label(view_label.clone())
                        .group(group.clone())
                        .aria_label(view_label.clone())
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
                    attach_tab_drag(
                        item,
                        TabDrag {
                            index,
                            from_split: false,
                            label: view_label.into(),
                            dirty: false,
                        },
                        shell.clone(),
                    )
                }
            };
            let item = match enter {
                Some(enter) => {
                    let eased = enter.tween.eased(now);
                    match enter.grow {
                        // Grows from nothing; its label is clipped until it is full width.
                        Some(width) => item
                            .w(px(width * rem * eased))
                            .flex_shrink_0()
                            .overflow_hidden(),
                        None => item.opacity(eased),
                    }
                }
                None => item,
            };
            strip_indices.push(Some(index));
            tabs.push(item);
        }
        let selected_strip =
            selected.and_then(|index| strip_indices.iter().position(|&at| at == Some(index)));
        let mode = self
            .main_active_tab()
            .filter(|_| !self.main_view_selected())
            .map(|note| self.note_mode_cell(note, "note-mode", window, cx));
        // An empty bar would open a menu with nothing in it.
        let has_tabs = strip_indices.iter().any(Option::is_some);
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
            .bg(sidebar)
            .children(tabs);
        if let Some(selected) = selected_strip {
            bar = bar.selected_index(selected);
        }
        if let Some(mode) = mode {
            bar = bar.suffix(div().flex().items_center().child(mode));
        }
        let preview = self.main_active_tab().is_some_and(|tab| tab.preview);
        // Save and Preview act on a note, so they are meaningless while a view tab
        // is the selected one.
        let view_selected = self.main_view_selected();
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
                selected_strip == Some(0) && self.tab_scroll.offset().x == px(0.),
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
                            .bg(tab_active),
                    )
                },
            )
            .context_menu({
                let shell = cx.entity().downgrade();
                let has_split = self.split.is_some();
                move |menu, _, _| {
                    if selected.is_none() {
                        return menu;
                    }
                    let save = shell.clone();
                    let close = shell.clone();
                    let preview_shell = shell.clone();
                    let split_left = shell.clone();
                    let split_right = shell.clone();
                    let new_window = shell.clone();
                    let menu = menu
                        .item(PopupMenuItem::new("Save").disabled(view_selected).on_click(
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
                        .separator();
                    let menu = if has_split {
                        menu.item(PopupMenuItem::new("Move to split pane").on_click(
                            move |_, window, cx| {
                                let _ = new_window.update(cx, |this, cx| {
                                    let Some(index) = this.selected else {
                                        return;
                                    };
                                    if let Some(split) = this.split {
                                        this.split_tab(index, split.side, window, cx);
                                    }
                                });
                            },
                        ))
                    } else {
                        menu.item(PopupMenuItem::new("Split left").on_click(
                            move |_, window, cx| {
                                let _ = split_left.update(cx, |this, cx| {
                                    if let Some(index) = this.selected {
                                        this.split_tab(index, SplitSide::Left, window, cx);
                                    }
                                });
                            },
                        ))
                        .item(
                            PopupMenuItem::new("Split right").on_click(move |_, window, cx| {
                                let _ = split_right.update(cx, |this, cx| {
                                    if let Some(index) = this.selected {
                                        this.split_tab(index, SplitSide::Right, window, cx);
                                    }
                                });
                            }),
                        )
                    };
                    let new_window = shell.clone();
                    menu.item(PopupMenuItem::new("Open in new window").on_click(
                        move |_, window, cx| {
                            let _ = new_window.update(cx, |this, cx| {
                                if let Some(index) = this.selected {
                                    this.tear_off_tab_by_index(index, false, window, cx);
                                }
                            });
                        },
                    ))
                }
            })
            .into_any_element()
    }

    /// The split pane's one-tab strip: its title, close button, drag handle and
    /// note mode cell, aligned with the main strip.
    pub(super) fn split_tab_strip(
        &self,
        index: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let accent = crate::theme::accent(theme);
        let sidebar = theme.sidebar;
        let Some(tab) = self.tabs.get(index) else {
            return div().h(rems(scale::BAR)).into_any_element();
        };
        let (label, key, aria, dirty) = match tab {
            Tab::Note(note) => (
                display_name(
                    note.path.rsplit('/').next().unwrap_or(&note.path),
                    self.layout.show_extensions,
                )
                .to_owned(),
                format!("split:{}", note.path),
                format!(
                    "{}{}",
                    note.path,
                    if note.dirty { " (unsaved)" } else { "" }
                ),
                note.dirty,
            ),
            Tab::Drawing(drawing) => (
                display_name(
                    drawing.path.rsplit('/').next().unwrap_or(&drawing.path),
                    self.layout.show_extensions,
                )
                .to_owned(),
                format!("split:drawing:{}", drawing.path),
                drawing.path.clone(),
                false,
            ),
            Tab::File(path) => (
                path.rsplit('/').next().unwrap_or(path).to_owned(),
                format!("split:file:{path}"),
                path.clone(),
                false,
            ),
            Tab::Home => (
                "Home".to_owned(),
                "split:home".to_owned(),
                "Home".to_owned(),
                false,
            ),
            Tab::Calendar(_) => (
                "Calendar".to_owned(),
                "split:calendar".to_owned(),
                "Calendar".to_owned(),
                false,
            ),
            Tab::Garden(_) => (
                "Garden".to_owned(),
                "split:garden".to_owned(),
                "Garden".to_owned(),
                false,
            ),
        };
        let group = format!("split-tab-hover:{key}");
        let mut item = TabItem::new()
            .min_h(rems(scale::BAR))
            .label(label.clone())
            .group(group.clone())
            .aria_label(aria.clone())
            .selected(true)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.focus_split(window, cx);
            }))
            .on_mouse_down(
                gpui_kit::MouseButton::Right,
                cx.listener(move |this, _: &gpui_kit::MouseDownEvent, window, cx| {
                    this.focus_split(window, cx);
                }),
            );
        if dirty {
            item = item.prefix(
                div()
                    .id("split-tab-dirty")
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
        let item = item.suffix(
            div()
                .opacity(0.)
                .mr(rems(scale::MARK))
                .group_hover(group, |this| this.opacity(1.))
                .child(
                    Button::new("split-tab-close")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::Close))
                        .tooltip("Close tab")
                        .accessibility_label(format!("Close {label}"))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.close_tab(index, window, cx);
                        })),
                ),
        );
        let item = attach_tab_drag(
            item,
            TabDrag {
                index,
                from_split: true,
                label: label.into(),
                dirty,
            },
            cx.entity().downgrade(),
        );
        let mode = match tab {
            Tab::Note(note) => Some(self.note_mode_cell(note, "split-note-mode", window, cx)),
            _ => None,
        };
        let mut bar = TabBar::new("split-tabs")
            .w_full()
            .max_width(rems(scale::TAB_MAX).to_pixels(window.rem_size()))
            .h(rems(scale::BAR))
            .bg(sidebar)
            .selected_index(0)
            .child(item);
        if let Some(mode) = mode {
            bar = bar.suffix(div().flex().items_center().child(mode));
        }
        let shell = cx.entity().downgrade();
        div()
            .id("split-tab-strip")
            .test_support()
            .relative()
            .w_full()
            .flex()
            .items_center()
            .child(bar)
            .context_menu(move |menu, _, _| {
                let move_shell = shell.clone();
                let window_shell = shell.clone();
                menu.item(
                    PopupMenuItem::new("Move to main pane").on_click(move |_, window, cx| {
                        let _ = move_shell.update(cx, |this, cx| {
                            this.unsplit(window, cx);
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new("Open in new window").on_click(move |_, window, cx| {
                        let _ = window_shell.update(cx, |this, cx| {
                            if let Some(split) = this.split {
                                this.tear_off_tab_by_index(split.tab, true, window, cx);
                            }
                        });
                    }),
                )
            })
            .into_any_element()
    }

    fn note_mode_cell(
        &self,
        note: &NoteView,
        id: &'static str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let hover = theme.list_hover;
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let border = theme.border;
        let mode = if note.preview {
            PREVIEW_MODE
        } else if note.live {
            LIVE_MODE
        } else {
            SOURCE_MODE
        };
        let rem = window.rem_size();
        let _ = rem;
        div()
            .id(id)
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
    }
}
