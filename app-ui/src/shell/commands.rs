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
        if self.palette.is_some() || self.vault.is_none() {
            return;
        }
        self.open_palette(PaletteMode::Capture, window, cx);
    }

    pub(super) fn new_note_prompt(
        &mut self,
        _: &NewNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.vault.is_none() || self.calendar_editor.is_some() {
            return;
        }
        self.open_palette(PaletteMode::NewNote, window, cx);
    }
}
