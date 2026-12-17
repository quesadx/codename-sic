//! The content pane: note editor, preview and view-tab dispatch.

use super::*;

impl Shell {
    pub(super) fn content(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_vault = self.vault.is_some();
        let tabs = if has_vault {
            Some(self.tab_strip(window, cx))
        } else {
            None
        };
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let background = theme.background;
        let hover = theme.list_hover;

        let body = if self.home_selected() {
            self.home_content(window, cx)
        } else if self.calendar_selected() {
            self.calendar_content(window, cx)
        } else if self.garden_selected() {
            self.garden_content(window, cx)
        } else if self.drawing_selected() {
            self.drawing_content(window, cx)
        } else if self.pdf_selected() {
            self.pdf_content(window, cx)
        } else if self.selected_file().is_some() {
            centered_message(
                "file-unsupported",
                "This file type is not supported yet.".to_owned(),
                foreground,
            )
            .into_any_element()
        } else {
            match (&self.vault, self.active_tab()) {
                // The first run lives in its own window; a shell without a vault
                // is only an error or test path, but it must keep a way in.
                (None, _) => {
                    let actions = vec![
                        Button::new("content-choose-vault")
                            .label("Open folder…")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.choose_vault(window, cx);
                            }))
                            .into_any_element(),
                    ];
                    centered_hint_message(
                        "content",
                        "No vault open".to_owned(),
                        "Choose a folder of Markdown notes from the Settings menu.".to_owned(),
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
                            view_error("note-error", error.clone(), cx, |this, window, cx| {
                                this.retry_note(window, cx);
                            })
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
                                            .max_w(rems(scale::NOTE_MEASURE))
                                            .px(rems(scale::NOTE_PAD))
                                            .py_6()
                                    })
                                    // Reading is scanned line by line, not edited,
                                    // so it takes its own leading.
                                    .line_height(relative(scale::READING_LEADING))
                                    .when(!self.layout.readable_width, |column| {
                                        column.px_3().py_6()
                                    })
                                    .child(
                                        TextView::new(&note.preview_state)
                                            .style(preview_style(
                                                rems(self.editor_text_rems())
                                                    .to_pixels(window.rem_size()),
                                            ))
                                            // shortcut: Reading scrolls in the kit's list, which
                                            // clamps each wheel step itself, so it does not glide;
                                            // upgrade when the kit takes a smooth-scroll option.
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
                            .map(|area| {
                                motion::smooth_wheel(area, &note.scroll, self.layout.smooth_scroll)
                            })
                            .child(
                                div()
                                    .id("note-editor-column")
                                    .test_support()
                                    .w_full()
                                    .when(self.layout.readable_width, |column| {
                                        column
                                            .max_w(rems(scale::NOTE_MEASURE))
                                            .mx_auto()
                                            .px(rems(scale::NOTE_PAD))
                                    })
                                    .when(!self.layout.readable_width, |column| column.px_3())
                                    // The same top inset as Reading and Home, so a mode
                                    // or tab switch does not move the first line.
                                    .py_6()
                                    // Zorite inherits the ambient text style; headings
                                    // scale from this size.
                                    .text_size(rems(self.editor_text_rems()))
                                    .child(editor.clone()),
                            )
                            .into_any_element(),
                    };
                    // Relative, so the math form can cover the note it writes into.
                    let mut pane = div().relative().flex().flex_col().flex_1().min_h_0();
                    if let NoteBody::Loaded { editor, .. } = &note.body
                        && !note.preview
                    {
                        pane = pane.children(self.find_bar(editor, cx));
                    }
                    if let Some(message) = message {
                        let message = sentence(&message);
                        pane = pane.child(
                            div()
                                .id("note-message")
                                .role(Role::Alert)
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
                                .role(Role::Alert)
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
                                        .role(Role::Button)
                                        .flex()
                                        .items_center()
                                        .h(rems(scale::ROW))
                                        .px_2()
                                        .cursor_pointer()
                                        .hover(move |button| button.bg(hover))
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.reload_note(window, cx);
                                            },
                                        ))
                                        .child("Reload"),
                                )
                                .child(
                                    div()
                                        .id("note-overwrite")
                                        .test_support()
                                        .aria_label("Overwrite")
                                        .role(Role::Button)
                                        .flex()
                                        .items_center()
                                        .h(rems(scale::ROW))
                                        .px_2()
                                        .cursor_pointer()
                                        .hover(move |button| button.bg(hover))
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.overwrite_note(window, cx);
                                            },
                                        ))
                                        .child("Overwrite"),
                                ),
                        );
                    }
                    let form = self
                        .math_form_visible()
                        .then(|| self.math_form_view(window, cx));
                    pane.child(body).children(form).into_any_element()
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
pub(super) fn preview_style(body: Pixels) -> TextViewStyle {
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
        .paragraph_gap(rems(scale::X4))
}
