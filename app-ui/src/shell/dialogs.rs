//! The shared unsaved-changes dialog and the one footer anatomy for app dialogs.

use super::*;

/// The flow behind an unsaved-changes prompt.
#[derive(Clone, Copy)]
pub(super) enum UnsavedPrompt {
    Close,
    Quit,
    Replace,
}

#[derive(Clone, Copy)]
enum UnsavedChoice {
    Cancel,
    Discard,
    Save,
}

impl UnsavedPrompt {
    /// Test-support ids: `close-prompt`, `close-cancel`, `close-discard`, `close-save`.
    fn prefix(self) -> &'static str {
        match self {
            Self::Close => "close",
            Self::Quit => "quit",
            Self::Replace => "replace",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Close => "Close note?",
            Self::Quit => "Quit ksic?",
            Self::Replace => "Open note?",
        }
    }
}

/// One footer for every app dialog: the destructive result alone at the leading
/// edge, `Cancel` and the primary result together at the trailing edge.
pub(super) fn dialog_footer(
    destructive: Option<AnyElement>,
    cancel: impl IntoElement,
    primary: impl IntoElement,
) -> DialogFooter {
    let mut footer = DialogFooter::new();
    if let Some(destructive) = destructive {
        footer = footer.child(destructive);
    }
    footer.child(div().flex_1()).child(cancel).child(primary)
}

impl Shell {
    /// Open the shared unsaved-changes dialog.
    ///
    /// Enter takes the primary (Save), Escape and the backdrop take Cancel, and the
    /// closing focus returns to the note.
    pub(super) fn open_unsaved_prompt(
        &mut self,
        prompt: UnsavedPrompt,
        question: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let width = window.rem_size() * scale::DIALOG;
        let top = rems(scale::PANEL_TOP).to_pixels(window.rem_size());
        let popover = cx.theme().popover;
        let prefix = prompt.prefix();
        let title = prompt.title();
        let shell = cx.entity().downgrade();
        let cancel = shell.clone();
        let discard = shell.clone();
        let save = shell.clone();
        let confirm = shell.clone();
        let closed = shell.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let cancel = cancel.clone();
            let discard = discard.clone();
            let save = save.clone();
            let confirm = confirm.clone();
            let closed = closed.clone();
            let question = question.clone();
            dialog
                .w(width)
                .margin_top(top)
                .bg(popover)
                .entrance(DialogEntrance::None)
                .title(title)
                .close_button(false)
                .on_ok(move |_, window, cx| {
                    let _ = confirm.update(cx, |shell, cx| {
                        shell.resolve_unsaved(prompt, UnsavedChoice::Save, window, cx);
                    });
                    true
                })
                .child(
                    div()
                        .id(format!("{prefix}-prompt"))
                        .test_support()
                        .aria_label(question.clone())
                        // The dialog layer sits outside the shell root, so it does
                        // not inherit the 14px UI size.
                        .text_sm()
                        .child(question),
                )
                .footer(dialog_footer(
                    Some(
                        Button::new(format!("{prefix}-discard"))
                            .label("Discard")
                            .danger()
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = discard.update(cx, |shell, cx| {
                                    shell.resolve_unsaved(
                                        prompt,
                                        UnsavedChoice::Discard,
                                        window,
                                        cx,
                                    );
                                });
                            })
                            .into_any_element(),
                    ),
                    Button::new(format!("{prefix}-cancel"))
                        .label("Cancel")
                        .ghost()
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let _ = cancel.update(cx, |shell, cx| {
                                shell.resolve_unsaved(prompt, UnsavedChoice::Cancel, window, cx);
                            });
                        }),
                    Button::new(format!("{prefix}-save"))
                        .label("Save")
                        .primary()
                        .on_click(move |_, window, cx| {
                            window.close_dialog(cx);
                            let _ = save.update(cx, |shell, cx| {
                                shell.resolve_unsaved(prompt, UnsavedChoice::Save, window, cx);
                            });
                        }),
                ))
                .on_close(move |_, window, cx| {
                    // Escape and the backdrop cancel. A Save/Discard button takes the
                    // flow state before closing, so this must not cancel it twice.
                    let _ = closed.update(cx, |shell, cx| {
                        shell.dismiss_unsaved(prompt, window, cx);
                    });
                })
        });
        cx.notify();
    }

    /// A closed dialog cancels only while its flow still owns state; a confirm or
    /// discard has already taken it.
    fn dismiss_unsaved(
        &mut self,
        prompt: UnsavedPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = match prompt {
            UnsavedPrompt::Close => self.close_prompt.is_some(),
            UnsavedPrompt::Quit => self.quit_prompt_open,
            UnsavedPrompt::Replace => self.pending_replace.is_some(),
        };
        if open {
            self.resolve_unsaved(prompt, UnsavedChoice::Cancel, window, cx);
        }
    }

    fn resolve_unsaved(
        &mut self,
        prompt: UnsavedPrompt,
        choice: UnsavedChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (prompt, choice) {
            (UnsavedPrompt::Close, UnsavedChoice::Cancel) => {
                self.cancel_close_prompt(window, cx);
            }
            (UnsavedPrompt::Close, UnsavedChoice::Discard) => {
                self.discard_close_prompt(window, cx);
            }
            (UnsavedPrompt::Close, UnsavedChoice::Save) => {
                self.save_close_prompt(window, cx);
            }
            (UnsavedPrompt::Quit, UnsavedChoice::Cancel) => {
                self.cancel_quit_prompt(window, cx);
            }
            (UnsavedPrompt::Quit, UnsavedChoice::Discard) => {
                self.quit_prompt_open = false;
                cx.quit();
            }
            (UnsavedPrompt::Quit, UnsavedChoice::Save) => {
                self.save_quit_prompt(window, cx);
            }
            (UnsavedPrompt::Replace, UnsavedChoice::Cancel) => {
                self.cancel_dirty_prompt(window, cx);
            }
            (UnsavedPrompt::Replace, UnsavedChoice::Discard) => {
                self.discard_dirty_prompt(window, cx);
            }
            (UnsavedPrompt::Replace, UnsavedChoice::Save) => {
                self.save_dirty_prompt(window, cx);
            }
        }
    }

    /// Ask before dropping a project from the registry. Remove is the only result, so
    /// it sits alone at the leading edge; Enter and Escape both keep the project.
    pub(super) fn open_remove_project_prompt(
        &mut self,
        folder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let width = window.rem_size() * scale::DIALOG;
        let top = rems(scale::PANEL_TOP).to_pixels(window.rem_size());
        let popover = cx.theme().popover;
        let title = format!("Remove {} from projects?", self.project_title(folder));
        let body = "The folder and its files stay; only its entry is forgotten.";
        let folder = folder.to_owned();
        let shell = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let shell = shell.clone();
            let folder = folder.clone();
            dialog
                .w(width)
                .margin_top(top)
                .bg(popover)
                .entrance(DialogEntrance::None)
                .title(title.clone())
                .close_button(false)
                .child(
                    div()
                        .id("remove-project-prompt")
                        .test_support()
                        .aria_label(body)
                        .text_sm()
                        .child(body),
                )
                .footer(dialog_footer(
                    Some(
                        Button::new("remove-project-confirm")
                            .label("Remove")
                            .danger()
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = shell.update(cx, |shell, cx| {
                                    shell.remove_project(&folder, window, cx);
                                });
                            })
                            .into_any_element(),
                    ),
                    Button::new("remove-project-cancel")
                        .label("Cancel")
                        .ghost()
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                    div(),
                ))
        });
        cx.notify();
    }

    /// Ask before trashing a whole series from one of its rows. Delete is the only
    /// result, so it sits alone at the leading edge; Enter and Escape keep the series.
    pub(super) fn open_delete_series_prompt(
        &mut self,
        name: &str,
        uid: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let width = window.rem_size() * scale::DIALOG;
        let top = rems(scale::PANEL_TOP).to_pixels(window.rem_size());
        let popover = cx.theme().popover;
        let body = "Every occurrence goes to the vault trash. To drop one day, use Skip this one.";
        let (name, uid) = (name.to_owned(), uid.to_owned());
        let shell = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let shell = shell.clone();
            let (name, uid) = (name.clone(), uid.clone());
            dialog
                .w(width)
                .margin_top(top)
                .bg(popover)
                .entrance(DialogEntrance::None)
                .title("Delete this repeating event?")
                .close_button(false)
                .child(
                    div()
                        .id("delete-series-prompt")
                        .test_support()
                        .aria_label(body)
                        .text_sm()
                        .child(body),
                )
                .footer(dialog_footer(
                    Some(
                        Button::new("delete-series-confirm")
                            .label("Delete")
                            .danger()
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = shell.update(cx, |shell, cx| {
                                    shell.delete_calendar_item(&name, &uid, window, cx);
                                });
                            })
                            .into_any_element(),
                    ),
                    Button::new("delete-series-cancel")
                        .label("Cancel")
                        .ghost()
                        .on_click(|_, window, cx| window.close_dialog(cx)),
                    div(),
                ))
        });
        cx.notify();
    }
}
