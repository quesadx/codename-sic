//! The content pane: note editor, preview and dashboard dispatch.

use super::*;

/// Note body text at 1x: `text_sm`, inherited by Reading and set explicitly for
/// the editor. Reading headings scale from it.
const NOTE_TEXT_REMS: f32 = 0.875;
/// The readable measure shared by the editor and the reading view, in rems.
const READABLE_REMS: f32 = 42.;
/// Side padding on the readable column: 20% under the original 2rem.
const READABLE_PADDING_REMS: f32 = 1.6;

impl Shell {
    pub(super) fn content(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_vault = self.vault.is_some();
        let tabs = if has_vault {
            Some(self.tab_strip(window, cx))
        } else {
            None
        };
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let background = theme.background;
        let accent = crate::theme::accent(theme);
        let hover = theme.list_hover;

        let body = if self.is_dashboard_open() {
            if self.calendar.is_some() {
                self.calendar_content(cx)
            } else if self.garden.is_some() {
                self.garden_content(window, cx)
            } else {
                self.project_content(cx)
            }
        } else {
            match (&self.vault, self.active_tab()) {
                (None, _) => {
                    // The button only exists here, so stat the dir only here too.
                    let can_open_settings =
                        self.config_dir.as_ref().is_some_and(|dir| dir.is_dir());
                    let mut actions = vec![
                        Button::new("content-choose-vault")
                            .label("Choose vault folder…")
                            .small()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.choose_vault(window, cx);
                            }))
                            .into_any_element(),
                    ];
                    if can_open_settings {
                        actions.push(
                            Button::new("content-config-folder")
                                .label("Open config folder")
                                .small()
                                .ghost()
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    if let Some(dir) = &this.config_dir {
                                        cx.open_url(&file_url(dir));
                                    }
                                }))
                                .into_any_element(),
                        );
                    }
                    centered_hint_message(
                        "content",
                        "No vault open".to_owned(),
                        "Choose a folder to use as your vault.".to_owned(),
                        cx,
                        actions,
                    )
                    .into_any_element()
                }
                (Some(_), None) => {
                    let actions = vec![
                        Button::new("content-new-note")
                            .label("New note")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.new_note_prompt(&NewNote, window, cx);
                            }))
                            .into_any_element(),
                        Button::new("content-go-to-note")
                            .label("Go to note")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_palette(PaletteMode::Notes, window, cx);
                            }))
                            .into_any_element(),
                    ];
                    centered_hint_message(
                        "content-empty",
                        "No note open".to_owned(),
                        "Choose a note from the sidebar, or start a new one.".to_owned(),
                        cx,
                        actions,
                    )
                    .into_any_element()
                }
                (Some(_), Some(note)) => {
                    let message = note.message.clone();
                    let conflict = note.conflict;
                    let body = match &note.body {
                        NoteBody::Loading => {
                            centered_message("note-loading", "Loading note…".to_owned(), muted)
                                .into_any_element()
                        }
                        NoteBody::Error(error) => {
                            centered_message("note-error", error.clone(), danger).into_any_element()
                        }
                        NoteBody::Loaded { .. } if note.preview => div()
                            .id("note-preview")
                            .test_support()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .id("note-preview-column")
                                    .test_support()
                                    .w_full()
                                    .min_h_0()
                                    .when(self.layout.readable_width, |column| {
                                        column
                                            .max_w(rems(READABLE_REMS))
                                            .px(rems(READABLE_PADDING_REMS))
                                            .py_6()
                                    })
                                    // Reading is scanned line by line, not edited;
                                    // the editor's tighter leading stays for the buffer.
                                    .line_height(relative(1.5))
                                    .when(!self.layout.readable_width, |column| {
                                        column.px_3().py_2()
                                    })
                                    .child(
                                        TextView::new(&note.preview_state)
                                            .style(preview_style(
                                                rems(NOTE_TEXT_REMS).to_pixels(window.rem_size()),
                                            ))
                                            .scrollable(true),
                                    ),
                            )
                            .into_any_element(),
                        NoteBody::Loaded { editor, .. } => div()
                            .id("note-editor")
                            .test_support()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .overflow_y_scroll()
                            .track_scroll(&note.scroll)
                            .child(
                                div()
                                    .id("note-editor-column")
                                    .test_support()
                                    .w_full()
                                    .when(self.layout.readable_width, |column| {
                                        column
                                            .max_w(rems(READABLE_REMS))
                                            .mx_auto()
                                            .px(rems(READABLE_PADDING_REMS))
                                    })
                                    .when(!self.layout.readable_width, |column| column.px_3())
                                    .py_2()
                                    // Zorite inherits the ambient text style; headings
                                    // scale from this size.
                                    .text_size(rems(NOTE_TEXT_REMS))
                                    .child(editor.clone()),
                            )
                            .into_any_element(),
                    };
                    let mut pane = div().flex().flex_col().flex_1().min_h_0();
                    if let Some(message) = message {
                        pane = pane.child(
                            div()
                                .id("note-message")
                                .test_support()
                                .aria_label(message.clone())
                                .px_3()
                                .py_1()
                                .border_b_1()
                                .border_color(border)
                                .text_xs()
                                .text_color(danger)
                                .child(message),
                        );
                    }
                    if conflict {
                        pane = pane.child(
                            div()
                                .id("note-conflict")
                                .test_support()
                                .aria_label("File changed on disk")
                                .flex()
                                .items_center()
                                .gap_1()
                                .px_3()
                                .py_1()
                                .border_b_1()
                                .border_color(border)
                                .text_xs()
                                .text_color(danger)
                                .child("File changed on disk")
                                .child(
                                    div()
                                        .id("note-reload")
                                        .test_support()
                                        .aria_label("Reload")
                                        .px_2()
                                        .cursor_pointer()
                                        .text_color(accent)
                                        .hover(move |button| button.bg(hover))
                                        .on_click(cx.listener(Self::reload_note))
                                        .child("Reload"),
                                )
                                .child(
                                    div()
                                        .id("note-overwrite")
                                        .test_support()
                                        .aria_label("Overwrite")
                                        .px_2()
                                        .cursor_pointer()
                                        .text_color(accent)
                                        .hover(move |button| button.bg(hover))
                                        .on_click(cx.listener(Self::overwrite_note))
                                        .child("Overwrite"),
                                ),
                        );
                    }
                    pane.child(body).into_any_element()
                }
            }
        };

        div()
            .id("content-pane")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(background)
            .when_some(tabs, |this, tabs| this.child(tabs))
            .child(body)
    }
}

/// Reading shares the editor's heading scale, so toggling Live/Reading never
/// resizes a heading. Pixels come from the current rem, so zoom keeps scaling
/// them.
///
/// shortcut: the multipliers mirror zorite 0.11.13's private `line_scale`;
/// compare them when upgrading that pin.
fn preview_style(body: Pixels) -> TextViewStyle {
    let scale = |level: u8| match level {
        1 => 1.8,
        2 => 1.5,
        3 => 1.3,
        4 => 1.15,
        5 => 1.05,
        _ => 1.0,
    };
    TextViewStyle::default()
        .heading_font_size(move |level, _| px(f32::from(body) * scale(level)))
        // A full rem between blocks; the kit's 0.75rem reads as a line skip
        // against the 20px editor rhythm.
        .paragraph_gap(rems(1.))
}
