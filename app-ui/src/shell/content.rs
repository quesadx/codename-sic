//! The content pane: note editor, preview and view-tab dispatch, with one
//! optional split pane beside the main pane.

use super::*;

impl Shell {
    pub(super) fn content(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let background = theme.background;

        if self.vault.is_none() {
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
            return div()
                .id("content-pane")
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .bg(background)
                .child(centered_hint_message(
                    "content",
                    "No vault open".to_owned(),
                    "Choose a folder of Markdown notes from the Settings menu.".to_owned(),
                    cx,
                    actions,
                ))
                .into_any_element();
        }

        let split = self.split;
        let main = div()
            .id("pane-main")
            .test_support()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex_col()
            .when(split.is_some(), |pane| {
                pane.capture_any_mouse_down(cx.listener(Self::focus_main_on_press))
            })
            .child(self.pane_surface(self.selected, PaneId::Main, window, cx));

        let panes: Vec<AnyElement> = match split {
            None => vec![main.into_any_element()],
            Some(split) => {
                let split_pane = div()
                    .id("pane-split")
                    .test_support()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex_col()
                    .capture_any_mouse_down(cx.listener(Self::focus_split_on_press))
                    .child(self.pane_surface(Some(split.tab), PaneId::Split, window, cx))
                    .into_any_element();
                let seam = div()
                    .flex_shrink_0()
                    .w(px(scale::HAIRLINE_PX))
                    .h_full()
                    .bg(border)
                    .into_any_element();
                match split.side {
                    SplitSide::Left => vec![split_pane, seam, main.into_any_element()],
                    SplitSide::Right => vec![main.into_any_element(), seam, split_pane],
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
            .child(
                div()
                    .id("content-panes")
                    .test_support()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .on_drag_move(cx.listener(Self::tab_drag_move))
                    .on_drop({
                        let shell = cx.entity().downgrade();
                        move |drag: &TabDrag, window, cx| {
                            let _ = shell.update(cx, |this, cx| {
                                this.tab_dropped(drag, window, cx);
                            });
                        }
                    })
                    .children(panes)
                    .children(self.tab_drop_overlay(cx)),
            )
            .into_any_element()
    }

    /// One pane: its tab strip and its tab body.
    fn pane_surface(
        &self,
        index: Option<usize>,
        pane: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        let strip = match pane {
            PaneId::Main => self.tab_strip(window, cx),
            PaneId::Split => match index {
                Some(index) => self.split_tab_strip(index, window, cx),
                None => div().h(rems(scale::BAR)).into_any_element(),
            },
        };
        let body = match index.and_then(|index| self.tabs.get(index).map(|tab| (index, tab))) {
            None => self.empty_content(cx),
            Some((index, tab)) => match tab {
                Tab::Home => self.home_content(window, cx),
                Tab::Calendar(_) => self.calendar_content(window, cx),
                Tab::Garden(_) => self.garden_content(window, cx),
                Tab::Drawing(_) => self.drawing_content(index, window, cx),
                Tab::File(path) => {
                    if pdf::is_pdf(path) {
                        self.pdf_content_for(path, window, cx)
                    } else {
                        centered_message(
                            "file-unsupported",
                            "This file type is not supported yet.".to_owned(),
                            foreground,
                        )
                        .into_any_element()
                    }
                }
                Tab::Note(note) => self.note_content(note, window, cx),
            },
        };
        div()
            .id(match pane {
                PaneId::Main => "main-surface",
                PaneId::Split => "split-surface",
            })
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex_col()
            .bg(background)
            .child(strip)
            .child(body)
            .into_any_element()
    }

    fn empty_content(&self, cx: &mut Context<Self>) -> AnyElement {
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

    fn note_content(
        &self,
        note: &NoteView,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let hover = theme.list_hover;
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
                        .when(!self.layout.readable_width, |column| column.px_3().py_6())
                        .child(
                            TextView::new(&note.preview_state)
                                .style(preview_style(
                                    rems(self.editor_text_rems()).to_pixels(window.rem_size()),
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
                .map(|area| motion::smooth_wheel(area, &note.scroll, self.layout.smooth_scroll))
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
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.reload_note(window, cx);
                            }))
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
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.overwrite_note(window, cx);
                            }))
                            .child("Overwrite"),
                    ),
            );
        }
        let form = self.math_form.as_ref().is_some_and(
            |form| matches!(&note.body, NoteBody::Loaded { editor, .. } if *editor == form.editor),
        ) && self.math_form_visible();
        let form = form.then(|| self.math_form_view(window, cx));
        pane.child(body).children(form).into_any_element()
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
