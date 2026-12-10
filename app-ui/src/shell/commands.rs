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

    /// Open capture with the same target rule as ctrl-n: project inbox, active
    /// note's project inbox, or the vault Inbox.
    pub(super) fn open_capture_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.capture_target();
        self.open_palette(PaletteMode::Capture, window, cx);
        if let Some(palette) = &mut self.palette {
            palette.target = Some(target);
        }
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
