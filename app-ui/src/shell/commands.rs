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
        let inbox = self.inbox.clone();
        self.open_or_create_note(inbox, "", window, cx);
    }

    /// Today's note in the daily folder: created with a heading the first time, then only
    /// opened, so a second press never touches what was written.
    pub(super) fn open_daily_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let today = jiff::ZonedDateTime::now().date();
        let path = format!("{}/{today}.md", self.daily_folder);
        // `create_note` needs its folder; make each level of the setting, as needed.
        if let Some(view) = &self.vault {
            let mut folder = String::new();
            for part in self.daily_folder.split('/') {
                folder = if folder.is_empty() {
                    part.to_owned()
                } else {
                    format!("{folder}/{part}")
                };
                if let Err(error) = view.vault.create_folder(&folder)
                    && !matches!(error, VaultError::AlreadyExists(_))
                {
                    self.show_notice(
                        Notice::danger(format!("Could not create {folder}: {error}")),
                        cx,
                    );
                    return;
                }
            }
        }
        self.open_or_create_note(path, &format!("# {today}\n"), window, cx);
    }

    fn open_or_create_note(
        &mut self,
        path: String,
        initial: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_palette(window, cx);
        let Some(view) = self.vault.as_ref() else {
            return;
        };
        match view.vault.create_note(&path, initial) {
            Ok(_) => self.reload_tree(),
            Err(VaultError::AlreadyExists(_)) => {}
            Err(error) => {
                self.show_notice(
                    Notice::danger(format!("Could not create {path}: {error}")),
                    cx,
                );
                return;
            }
        }
        self.expand_to(&path);
        self.open_note(path, OpenMode::Replace, window, cx);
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
