//! The content pane: note editor, preview and dashboard dispatch.

use super::*;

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
                        muted,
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
                        muted,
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
                                    .w_full()
                                    .max_w(rems(47.5))
                                    .min_h_0()
                                    .px_8()
                                    .py_6()
                                    .child(TextView::new(&note.preview_state).scrollable(true)),
                            )
                            .into_any_element(),
                        NoteBody::Loaded { editor, .. } => div()
                            .id("note-editor")
                            .test_support()
                            .flex_1()
                            .min_h_0()
                            .min_w_0()
                            .px_3()
                            .py_2()
                            .capture_action(cx.listener(|this, _: &Undo, _, cx| {
                                this.mark_active_changed(cx);
                            }))
                            .capture_action(cx.listener(|this, _: &Redo, _, cx| {
                                this.mark_active_changed(cx);
                            }))
                            .child(
                                Editor::new(editor)
                                    .appearance(false)
                                    .bordered(false)
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(rems(0.875))
                                    .h_full(),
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
                    if self
                        .pending_replace
                        .as_ref()
                        .is_some_and(|pending| Some(pending.tab) == self.active)
                    {
                        pane = pane.child(self.pending_replace_prompt(cx));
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
