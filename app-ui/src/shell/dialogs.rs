//! One anatomy for the Save / Discard / Cancel dialogs.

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
            Self::Quit => "Quit sic?",
            Self::Replace => "Open note?",
        }
    }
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
        let width = window.rem_size() * 32.;
        let top = rems(4.5).to_pixels(window.rem_size());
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
                        .child(question),
                )
                .footer(
                    DialogFooter::new()
                        .child(
                            Button::new(format!("{prefix}-cancel"))
                                .label("Cancel")
                                .ghost()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = cancel.update(cx, |shell, cx| {
                                        shell.resolve_unsaved(
                                            prompt,
                                            UnsavedChoice::Cancel,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        )
                        .child(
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
                                }),
                        )
                        .child(
                            Button::new(format!("{prefix}-save"))
                                .label("Save")
                                .primary()
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    let _ = save.update(cx, |shell, cx| {
                                        shell.resolve_unsaved(
                                            prompt,
                                            UnsavedChoice::Save,
                                            window,
                                            cx,
                                        );
                                    });
                                }),
                        ),
                )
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
}
