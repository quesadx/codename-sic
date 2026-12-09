//! The content pane: note editor, preview and dashboard dispatch.

use super::*;

impl Shell {
    pub(super) fn content(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = if self.tabs.is_empty() {
            None
        } else {
            Some(self.tab_strip(window, cx))
        };
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let background = theme.background;
        let foreground = theme.foreground;
        let accent = crate::theme::accent(theme);
        let hover = theme.list_hover;
        let dirty = self.is_dirty(cx);

        let body = if self.calendar.is_some() {
            self.calendar_content(cx)
        } else if self.pane == SidebarPane::Projects && self.project_open.is_some() {
            self.project_content(cx)
        } else {
            match (&self.vault, self.active_tab()) {
                (None, _) => centered_hint_message(
                    "content",
                    "Open a vault to begin".to_owned(),
                    "Pass a vault folder as the first argument.".to_owned(),
                    muted,
                )
                .into_any_element(),
                (Some(_), None) => centered_hint_message(
                    "content-empty",
                    "No note open".to_owned(),
                    "ctrl-p switcher · ctrl-shift-f search".to_owned(),
                    muted,
                )
                .into_any_element(),
                (Some(_), Some(note)) => {
                    let path = note.path.clone();
                    let message = note.message.clone();
                    let conflict = note.conflict;
                    let mode = if note.preview { PREVIEW_MODE } else { RAW_MODE };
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
                            .child(
                                Textarea::new(editor)
                                    .appearance(false)
                                    .bordered(false)
                                    .font_family(theme.mono_font_family.clone())
                                    .text_size(rems(0.875))
                                    .h_full(),
                            )
                            .into_any_element(),
                    };
                    let (dir, file) = match path.rsplit_once('/') {
                        Some((dir, file)) => (Some(dir.to_owned()), file.to_owned()),
                        None => (None, path.clone()),
                    };
                    let header = div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .h(rems(2.125))
                                .bg(theme.sidebar)
                                .border_b_1()
                                .border_color(border)
                                .child(
                                    div()
                                        .h_full()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .pl_3()
                                        .pr_4()
                                        .child(
                                            div()
                                                .id("note-path")
                                                .test_support()
                                                .aria_label(path)
                                                .flex()
                                                .items_center()
                                                .max_w(rems(26.25))
                                                .truncate()
                                                .text_sm()
                                                .when_some(dir, |label, dir| {
                                                    label.child(
                                                        div()
                                                            .text_color(muted)
                                                            .child(format!("{dir}/")),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .text_color(foreground)
                                                        .child(file.clone()),
                                                ),
                                        )
                                        .when(dirty, |tab| {
                                            tab.child(
                                                div()
                                                    .id("note-dirty")
                                                    .test_support()
                                                    .aria_label("unsaved")
                                                    .size(rems(0.375))
                                                    .bg(accent),
                                            )
                                        }),
                                )
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .id("note-mode")
                                        .role(Role::Button)
                                        .test_support()
                                        .aria_label(mode)
                                        .flex()
                                        .items_center()
                                        .h_full()
                                        .px_3()
                                        .border_l_1()
                                        .border_color(border)
                                        .text_xs()
                                        .text_color(muted)
                                        .cursor_pointer()
                                        .hover(move |button| {
                                            button.bg(hover).text_color(foreground)
                                        })
                                        .on_click(cx.listener(
                                            |this, _: &ClickEvent, window, cx| {
                                                this.toggle_preview(&TogglePreview, window, cx);
                                            },
                                        ))
                                        .child(mode),
                                ),
                        )
                        .when_some(message, |this, message| {
                            this.child(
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
                            )
                        })
                        .when(
                            self.pending_replace
                                .as_ref()
                                .is_some_and(|pending| Some(pending.tab) == self.active),
                            |this| this.child(self.pending_replace_prompt(cx)),
                        )
                        .when(conflict, |this| {
                            this.child(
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
                            )
                        });
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .child(header)
                        .child(body)
                        .into_any_element()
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
