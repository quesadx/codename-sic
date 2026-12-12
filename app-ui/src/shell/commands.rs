//! Small command entry points shared by the palette and menus.

use super::*;

impl Shell {
    /// ctrl-n: open the one-line capture prompt.
    pub(super) fn quick_capture(
        &mut self,
        _: &QuickCapture,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.vault.is_none() || self.calendar_editor.is_some() {
            return;
        }
        self.open_capture_prompt(window, cx);
    }

    /// Open capture with the same target rule as ctrl-n: the note you are in, else
    /// the vault inbox.
    pub(super) fn open_capture_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let route = self.capture_route();
        self.open_palette(PaletteMode::Capture, window, cx);
        if let Some(palette) = &mut self.palette {
            palette.target = Some(route.target);
            palette.hint = route.hint;
        }
    }

    /// Open the vault's inbox note, creating it on first use. The parent folder must
    /// already exist, as for every note create.
    pub(super) fn open_inbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(window, cx);
        let inbox = self.inbox.clone();
        let Some(view) = self.vault.as_ref() else {
            return;
        };
        match view.vault.create_note(&inbox, "") {
            Ok(_) => self.reload_tree(),
            Err(VaultError::AlreadyExists(_)) => {}
            Err(error) => {
                self.show_notice(
                    Notice::danger(format!("Could not create {inbox}: {error}")),
                    cx,
                );
                return;
            }
        }
        self.expand_to(&inbox);
        self.open_note(inbox, OpenMode::Replace, window, cx);
    }

    pub(super) fn new_note_prompt(
        &mut self,
        _: &NewNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_entry_prompt(PaletteMode::NewNote, None, None, window, cx);
    }
}
