//! The shell render root that assembles the regions.

use super::motion::{SETTLE_REMS, enter, width_enter};
use super::*;
use gpui_kit::{KeyUpEvent, Rems};

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.refresh_word_counts(cx);
        self.reveal_caret(window, cx);
        self.settle_drawing(window, cx);
        // Today, Upcoming and Overdue follow the clock: the first frame after midnight
        // lists the new day, while Home's own lists already recompute per render.
        let title = self.title_text();
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title;
        }
        let day = today();
        if self.tasks_day.as_deref() != Some(day.as_str()) {
            self.rebuild_task_view();
        }
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(background)
            // One UI size: chrome, rows, body and reading text all inherit 14px;
            // metadata alone steps down to `text_xs`.
            .text_sm()
            .text_color(foreground)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.palette.is_some() || !this.focus.is_focused(window) {
                    return;
                }
                // The date picker is modal: it takes every key.
                if this.date_picker.is_some() {
                    this.date_picker_key(&event.keystroke.key, window, cx);
                    return;
                }
                if this.open_menu.is_some() {
                    this.menu_key(&event.keystroke.key, window, cx);
                    return;
                }
                if event.keystroke.key == "f10" {
                    this.open_menu_by_key(cx);
                    return;
                }
                if this.menu_bar_open && event.keystroke.key == "escape" {
                    this.toggle_menu_bar(cx);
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
                if this.tasks_surface() {
                    let shift = event.keystroke.modifiers.shift;
                    this.tasks_key(&event.keystroke.key, shift, window, cx);
                    return;
                }
                // Home has no keys of its own; they must not move the hidden tree.
                if this.home_selected() {
                    return;
                }
                if this.drawing_selected() {
                    let modifiers = event.keystroke.modifiers;
                    this.drawing_key(
                        &event.keystroke.key,
                        modifiers.shift,
                        modifiers.control || modifiers.platform,
                        window,
                        cx,
                    );
                    return;
                }
                if this.garden_selected() {
                    this.garden_key(
                        &event.keystroke.key,
                        event.keystroke.modifiers.shift,
                        window,
                        cx,
                    );
                    return;
                }
                if this.calendar_surface() {
                    this.calendar_key(&event.keystroke.key, window, cx);
                    // `n` opens the form and focuses its title; the same key must
                    // not also type into that title.
                    if event.keystroke.key == "n" {
                        cx.stop_propagation();
                    }
                    return;
                }
                if this.projects_surface() {
                    this.projects_key(&event.keystroke.key, window, cx);
                    return;
                }
                if this.hub_surface() {
                    match event.keystroke.key.as_str() {
                        "escape" => this.close_project(window, cx),
                        "enter" => this.open_project_task(window, cx),
                        "space" => {
                            if this.project_task_indices().contains(&this.task_selected) {
                                let index = this.task_selected;
                                this.toggle_task(index, window, cx);
                            }
                        }
                        key if key.eq_ignore_ascii_case("d") => {
                            if this.project_task_indices().contains(&this.task_selected) {
                                let index = this.task_selected;
                                if event.keystroke.modifiers.shift {
                                    this.clear_task_due(index, window, cx);
                                } else {
                                    this.open_due_prompt(index, window, cx);
                                }
                            }
                        }
                        key => this.move_project_task_selection(key, cx),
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
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, _| {
                this.drawing_key_up(&event.keystroke.key);
            }))
            .on_action(cx.listener(|this, _: &OpenNotes, window, cx| {
                this.open_palette(PaletteMode::Notes, window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenCommands, window, cx| {
                this.open_palette(PaletteMode::Commands, window, cx)
            }))
            .on_action(cx.listener(Self::open_search))
            .on_action(cx.listener(Self::reload_notes))
            .on_action(cx.listener(Self::paste_image))
            .on_action(
                cx.listener(|this, _: &OpenDailyNote, window, cx| this.open_daily_note(window, cx)),
            )
            .on_action(cx.listener(Self::show_notes_action))
            .on_action(cx.listener(Self::zoom_in))
            .on_action(cx.listener(Self::zoom_out))
            .on_action(cx.listener(Self::zoom_reset))
            .on_action(cx.listener(Self::editor_font_in))
            .on_action(cx.listener(Self::editor_font_out))
            .on_action(cx.listener(Self::editor_font_reset))
            .on_action(cx.listener(Self::new_note_prompt))
            .on_action(cx.listener(Self::save_note))
            .on_action(cx.listener(Self::open_find))
            .on_action(cx.listener(Self::open_link))
            .on_action(cx.listener(Self::open_in_new_tab))
            .on_action(cx.listener(Self::close_active_tab))
            .on_action(cx.listener(Self::next_tab))
            .on_action(cx.listener(Self::previous_tab))
            .on_action(cx.listener(Self::toggle_preview))
            .on_action(cx.listener(Self::toggle_source))
            .on_action(cx.listener(Self::toggle_tasks))
            .on_action(cx.listener(Self::toggle_agenda))
            .on_action(cx.listener(Self::toggle_projects))
            .on_action(cx.listener(Self::toggle_calendar))
            .on_action(cx.listener(Self::quick_capture))
            .on_action(cx.listener(|this, _: &Quit, window, cx| this.quit(window, cx)))
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .child(self.top_bar(window, cx))
            .child({
                let body = div().flex_1().min_h_0().flex();
                // Without a vault the window is the empty state alone; a
                // vault-open error keeps the sidebar so its message stays. The
                // rail outlives the sidebar, so its toggle can bring it back.
                let chrome = self.vault.is_some() || self.error.is_some();
                if !chrome {
                    body.child(self.content(window, cx))
                } else {
                    let panel = self.sidebar_panel(cx);
                    let right = self.right_panel(window, cx);
                    if self.layout.sidebar_side == SidebarSide::Left {
                        // The rail sits on the window edge; the sidebar keeps the
                        // resizable edge the View menu can move to the right.
                        body.child(self.rail(cx))
                            .when_some(panel, |body, panel| body.child(panel))
                            .child(self.content(window, cx))
                            .when_some(right, |body, right| body.child(right))
                    } else {
                        body.when_some(right, |body, right| body.child(right))
                            .child(self.content(window, cx))
                            .when_some(panel, |body, panel| body.child(panel))
                            .child(self.rail(cx))
                    }
                }
            })
            .when(self.layout.status_bar, |root| {
                root.child(self.status_bar(window, cx))
            })
            .when_some(self.notice_toast(cx), |root, toast| root.child(toast))
            .when_some(self.open_menu, |root, menu| {
                root.child(self.top_menu_panel(menu, cx))
            })
            .children(self.link_complete_overlay(window, cx))
            .children(self.math_menu_view())
            .child(self.palette(cx))
            .children(self.date_picker_overlay(cx))
    }
}

impl Shell {
    /// One pane that takes or gives its width on the app's one motion figure.
    /// `pinned_end` keeps the inner content on its right edge while the outer
    /// width moves; `seam` draws the border keeping the content out of the pane.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn panel_surface<E: IntoElement + 'static>(
        &self,
        id: &'static str,
        content: E,
        width: Rems,
        pinned_end: bool,
        seam: bool,
        motion: Option<u64>,
        closing: bool,
        cx: &App,
    ) -> AnyElement {
        let border = cx.theme().border;
        let panel = div()
            .id(id)
            .test_support()
            .flex()
            .flex_shrink_0()
            .overflow_hidden()
            .when(pinned_end, |panel| panel.justify_end())
            .when(
                seam && self.layout.sidebar_side == SidebarSide::Left,
                |panel| panel.border_l_1().border_color(border),
            )
            .when(
                seam && self.layout.sidebar_side == SidebarSide::Right,
                |panel| panel.border_r_1().border_color(border),
            )
            .child(content);
        match motion {
            Some(seq) => width_enter(panel, (id, seq), width, closing).into_any_element(),
            None => panel.w(width).into_any_element(),
        }
    }

    /// The sidebar panel, animating its width while it enters or leaves.
    fn sidebar_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.layout.sidebar && self.sidebar_motion.is_none() {
            return None;
        }
        let closing = !self.layout.sidebar;
        let content = self.sidebar(cx);
        Some(self.panel_surface(
            "sidebar-panel",
            content,
            rems(self.sidebar_width),
            self.layout.sidebar_side == SidebarSide::Right,
            false,
            self.sidebar_motion,
            closing,
            cx,
        ))
    }

    /// The Notes pane's action result as a bottom-right toast. It sits above
    /// the status bar, square on the popover fill, and a confirmation drains a
    /// short bar over the time it has left; a refusal has no bar and stays
    /// until the next action.
    fn notice_toast(&self, cx: &App) -> Option<AnyElement> {
        let notice = self.notes_notice.as_ref()?;
        let theme = cx.theme();
        let (color, role) = match notice.tone {
            NoticeTone::Info => (theme.muted_foreground, Role::Status),
            NoticeTone::Danger => (theme.danger_foreground, Role::Alert),
        };
        let base = if self.layout.status_bar {
            rems(scale::ROW + scale::X3)
        } else {
            rems(scale::X3)
        };
        let mut toast = div()
            .id("notice-toast")
            .role(role)
            .test_support()
            .aria_label(notice.message.clone())
            .absolute()
            .right(rems(scale::X3))
            .bottom(base)
            .w(rems(scale::TOAST))
            .flex()
            .flex_col()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.border)
            .text_xs()
            .text_color(color)
            .child(div().px_3().py_2().child(notice.message.clone()));
        if notice.tone == NoticeTone::Info {
            toast = toast.child(div().h(px(scale::MARK)).bg(color).with_animation(
                ("notice-time", self.notice_seq),
                Animation::new(NOTICE_DURATION),
                |bar, delta| bar.w(relative(1.0 - delta)),
            ));
        }
        Some(
            toast
                .with_animation(
                    ("notice-enter", self.notice_seq),
                    enter(),
                    move |toast, delta| {
                        toast
                            .opacity(delta)
                            .bottom(base + rems(SETTLE_REMS * (1.0 - delta)))
                    },
                )
                .into_any_element(),
        )
    }
}
