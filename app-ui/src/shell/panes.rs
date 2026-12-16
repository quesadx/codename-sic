//! The shared pane index and the view switches.

use super::*;

/// Open the shared index and reconcile it with the vault.
///
/// The index is the same one search uses; a rescan stats each note and parses only
/// what changed, instead of rebuilding both FTS tables for every pane open.
/// shortcut: the first pane open on a cold index pays the full rebuild; seed the
/// index at startup if that becomes visible.
pub(super) fn pane_index(vault: &Vault, index_path: Option<&Path>) -> Result<Index, String> {
    match index_path {
        Some(path) => {
            let mut index = Index::open(path).map_err(|error| error.user_message())?;
            index.rescan(vault).map_err(|error| error.user_message())?;
            Ok(index)
        }
        None => {
            let mut index = Index::open_in_memory().map_err(|error| error.user_message())?;
            index.rebuild(vault).map_err(|error| error.user_message())?;
            Ok(index)
        }
    }
}

impl Shell {
    /// The Notes pane. A selected view tab stays selected; focus goes to the tree, not the
    /// editor hidden behind it.
    pub(super) fn show_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.view_selected() {
            window.focus(&self.focus, cx);
        } else {
            self.focus_editor(window, cx);
        }
        cx.notify();
    }

    /// Open or return to the Calendar tab and refresh it. The sidebar goes back to the
    /// notes tree: the Day panel lives inside the tab (D-0045).
    pub(super) fn show_calendar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.show_calendar_view(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Show the calendar in the content pane without moving the sidebar pane.
    pub(super) fn show_calendar_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_calendar_tab(window, cx);
    }

    pub(super) fn show_notes_action(
        &mut self,
        _: &ShowNotes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_none() {
            self.show_notes(window, cx);
        }
    }
}
