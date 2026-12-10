//! The shell render root that assembles the regions.

use super::*;

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_word_counts(cx);
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(background)
            .text_color(foreground)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.palette.is_some() || !this.focus.is_focused(window) {
                    return;
                }
                if this.open_menu.is_some() {
                    if event.keystroke.key == "escape" {
                        this.open_menu = None;
                        cx.notify();
                    }
                    return;
                }
                // The event form is modal: only Escape closes it; everything else is
                // for its inputs (or ignored when the shell holds focus).
                if this.calendar_editor.is_some() {
                    if event.keystroke.key == "escape" {
                        this.close_calendar_editor(window, cx);
                    }
                    return;
                }
                if this.is_dashboard_open() && this.pane == SidebarPane::Calendar {
                    this.calendar_key(&event.keystroke.key, window, cx);
                    return;
                }
                // The agenda shows the calendar grid beside the task list. The
                // list owns its navigation and activation keys; the grid's
                // horizontal and page navigation stays live beside it.
                if this.is_dashboard_open()
                    && this.pane == SidebarPane::Agenda
                    && matches!(
                        event.keystroke.key.as_str(),
                        "left" | "right" | "pageup" | "pagedown"
                    )
                {
                    this.calendar_key(&event.keystroke.key, window, cx);
                    return;
                }
                if this.pane == SidebarPane::Projects {
                    if this.showing_view && this.project_open.is_some() {
                        match event.keystroke.key.as_str() {
                            "escape" => this.close_project(window, cx),
                            "e" => this.open_project_note(window, cx),
                            "enter" => this.open_project_task(window, cx),
                            "space" => {
                                if this
                                    .project_task_indices()
                                    .contains(&this.project_task_selected)
                                {
                                    let index = this.project_task_selected;
                                    this.toggle_task(index, window, cx);
                                }
                            }
                            key if key.eq_ignore_ascii_case("d") => {
                                if this
                                    .project_task_indices()
                                    .contains(&this.project_task_selected)
                                {
                                    let index = this.project_task_selected;
                                    if event.keystroke.modifiers.shift {
                                        this.clear_task_due(index, window, cx);
                                    } else {
                                        this.open_due_prompt(index, window, cx);
                                    }
                                }
                            }
                            "r" => this.load_repos(window, cx),
                            key => this.move_project_task_selection(key, cx),
                        }
                    } else {
                        match event.keystroke.key.as_str() {
                            "escape" => this.show_notes(window, cx),
                            "enter" => {
                                let index = this.project_selected;
                                this.open_project(index, window, cx);
                            }
                            key => this.move_project_selection(key, cx),
                        }
                    }
                    return;
                }
                if this.pane == SidebarPane::Links {
                    match event.keystroke.key.as_str() {
                        "escape" => this.show_notes(window, cx),
                        "enter" => this.open_backlink(this.backlink_selected, window, cx),
                        key => this.move_backlink_selection(key, cx),
                    }
                    return;
                }
                if matches!(this.pane, SidebarPane::Tasks | SidebarPane::Agenda) {
                    if event.keystroke.key == "escape" {
                        this.show_notes(window, cx);
                    } else if event.keystroke.key == "space" {
                        this.toggle_task(this.task_selected, window, cx);
                    } else if event.keystroke.key == "enter" {
                        this.open_task(this.task_selected, window, cx);
                    } else if event.keystroke.key.eq_ignore_ascii_case("d") {
                        if event.keystroke.modifiers.shift {
                            this.clear_task_due(this.task_selected, window, cx);
                        } else {
                            this.open_due_prompt(this.task_selected, window, cx);
                        }
                    } else {
                        this.move_task_selection(&event.keystroke.key, cx);
                    }
                    return;
                }
                // Enter opens the selected note; while typing, the editor's own
                // bindings handle Enter as a newline.
                if event.keystroke.key == "enter" {
                    match this.vault.as_ref().and_then(|vault| vault.selected) {
                        Some(index) => {
                            this.select(index, window, cx);
                        }
                        None => this.focus_editor(window, cx),
                    }
                    return;
                }
                this.move_selection(&event.keystroke.key, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenNotes, window, cx| {
                this.open_palette(PaletteMode::Notes, window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenCommands, window, cx| {
                this.open_palette(PaletteMode::Commands, window, cx)
            }))
            .on_action(cx.listener(Self::open_search))
            .on_action(cx.listener(Self::reload_notes))
            .on_action(cx.listener(Self::show_notes_action))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::zoom_reset))
            .on_action(cx.listener(Self::new_note_prompt))
            .on_action(cx.listener(Self::save_note))
            .on_action(cx.listener(Self::open_link))
            .on_action(cx.listener(Self::open_in_new_tab))
            .on_action(cx.listener(Self::toggle_preview))
            .on_action(cx.listener(Self::toggle_tasks))
            .on_action(cx.listener(Self::toggle_agenda))
            .on_action(cx.listener(Self::toggle_projects))
            .on_action(cx.listener(Self::toggle_calendar))
            .on_action(cx.listener(Self::quick_capture))
            .on_action(cx.listener(|this, _: &Quit, window, cx| this.quit(window, cx)))
            .child(self.top_bar(cx))
            .child({
                let body = div().flex_1().min_h_0().flex();
                // A first run with nothing to browse gives the window to the empty
                // state; a vault-open error keeps the sidebar so its message stays.
                let show_sidebar =
                    self.layout.sidebar && (self.vault.is_some() || self.error.is_some());
                if !show_sidebar {
                    body.child(self.content(window, cx))
                } else if self.layout.sidebar_side == SidebarSide::Left {
                    // The rail sits on the window edge; the sidebar keeps the
                    // resizable edge the View menu can move to the right.
                    body.child(self.rail(cx))
                        .child(self.sidebar(cx))
                        .child(self.content(window, cx))
                } else {
                    body.child(self.content(window, cx))
                        .child(self.sidebar(cx))
                        .child(self.rail(cx))
                }
            })
            .when(self.layout.status_bar, |root| {
                root.child(self.status_bar(cx))
            })
            .when_some(self.notice_toast(cx), |root, toast| root.child(toast))
            .when_some(self.open_menu, |root, menu| {
                root.child(self.top_menu_panel(menu, cx))
            })
            .child(self.palette(cx))
    }
}

impl Shell {
    /// The Notes pane's action result as a bottom-right toast. It sits above
    /// the status bar, square on the popover fill, and a confirmation drains a
    /// hairline bar over the time it has left; a refusal has no bar and stays
    /// until the next action.
    fn notice_toast(&self, cx: &App) -> Option<AnyElement> {
        let notice = self.notes_notice.as_ref()?;
        let theme = cx.theme();
        let (color, role) = match notice.tone {
            NoticeTone::Info => (theme.muted_foreground, Role::Status),
            NoticeTone::Danger => (theme.danger_foreground, Role::Alert),
        };
        let base = if self.layout.status_bar {
            rems(2.375)
        } else {
            rems(0.75)
        };
        let mut toast = div()
            .id("notice-toast")
            .role(role)
            .test_support()
            .aria_label(notice.message.clone())
            .absolute()
            .right(rems(0.75))
            .bottom(base)
            .w(rems(20.))
            .flex()
            .flex_col()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(color)
            .child(div().px_3().py_2().child(notice.message.clone()));
        if notice.tone == NoticeTone::Info {
            toast = toast.child(div().h(px(2.)).bg(color).with_animation(
                ("notice-time", self.notice_seq),
                Animation::new(NOTICE_DURATION),
                |bar, delta| bar.w(relative(1.0 - delta)),
            ));
        }
        Some(
            toast
                .with_animation(
                    ("notice-enter", self.notice_seq),
                    Animation::new(NOTICE_ENTER_DURATION).with_easing(|t| 1.0 - (1.0 - t).powi(3)),
                    move |toast, delta| {
                        toast
                            .opacity(delta)
                            .bottom(base + rems(0.25 * (1.0 - delta)))
                    },
                )
                .into_any_element(),
        )
    }
}
