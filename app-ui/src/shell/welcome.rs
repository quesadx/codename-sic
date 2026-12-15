//! The first-run welcome guide: four short steps with live, clickable stages
//! built from the app's own primitives. Nothing here writes to the vault.
// shortcut: the stages mirror the panes with shared tokens and primitives instead
// of extracting production pane widgets; upgrade if those become shared components.

use super::*;
use gpui_kit::{HighlightStyle, StyledText};
use std::cell::Cell;

const STEP_COUNT: usize = 4;
const WELCOME_TASK: &str = "Call mom fri !high";
const WELCOME_EVENT: &str = "Exam fri 14:00-16:00";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteMode {
    Live,
    Source,
    Reading,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RailView {
    Home,
    Notes,
    Tasks,
    Calendar,
    Projects,
    Garden,
}

impl RailView {
    const ALL: [Self; 6] = [
        Self::Home,
        Self::Notes,
        Self::Tasks,
        Self::Calendar,
        Self::Projects,
        Self::Garden,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Notes => "Notes",
            Self::Tasks => "Tasks",
            Self::Calendar => "Calendar",
            Self::Projects => "Projects",
            Self::Garden => "Garden",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Home => "icons/house.svg",
            Self::Notes => "icons/file-text.svg",
            Self::Tasks => "icons/circle-check.svg",
            Self::Calendar => "icons/calendar.svg",
            Self::Projects => "icons/folder.svg",
            Self::Garden => "icons/sprout.svg",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::Home => "Today's tasks and events, the inbox, and recent work.",
            Self::Notes => "The vault tree: folders and Markdown notes.",
            Self::Tasks => "Every task in the vault, filtered by due date.",
            Self::Calendar => "Events and due tasks by day, month or week.",
            Self::Projects => "Folder hubs with notes, events and repo status.",
            Self::Garden => "Notes as plants, with links and activity.",
        }
    }

    fn preview(self) -> [(&'static str, &'static str); 2] {
        match self {
            Self::Home => [("10:00", "Exam"), ("[ ]", "Call mom")],
            Self::Notes => [("note", "Week 3"), ("note", "Reading list")],
            Self::Tasks => [("[ ]", "Call mom"), ("[x]", "Read chapter 4")],
            Self::Calendar => [("14:00", "Exam"), ("[ ]", "Call mom")],
            Self::Projects => [("repo", "Compilers"), ("folder", "Algorithms")],
            Self::Garden => [("plant", "Week 3"), ("link", "Reading list")],
        }
    }
}

struct WelcomeGuide {
    focus: FocusHandle,
    shell: WeakEntity<Shell>,
    step: usize,
    note_mode: NoteMode,
    capture: Entity<InputState>,
    capture_done: bool,
    calendar_day: jiff::civil::Date,
    rail_view: RailView,
    _events: Vec<Subscription>,
}

impl WelcomeGuide {
    fn new(shell: WeakEntity<Shell>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let capture = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Task or event")
                .default_value(WELCOME_TASK)
        });
        let events =
            vec![
                cx.subscribe_in(&capture, window, |guide, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        guide.capture_done = false;
                        cx.notify();
                    }
                }),
            ];
        Self {
            focus: cx.focus_handle(),
            shell,
            step: 0,
            note_mode: NoteMode::Live,
            capture,
            capture_done: false,
            calendar_day: jiff::ZonedDateTime::now().date(),
            rail_view: RailView::Projects,
            _events: events,
        }
    }

    fn last(&self) -> bool {
        self.step + 1 == STEP_COUNT
    }

    fn mark_seen(&self, cx: &mut Context<Self>) {
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, _| shell.mark_welcome_seen());
        }
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mark_seen(cx);
        window.close_dialog(cx);
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.last() {
            self.dismiss(window, cx);
        } else {
            self.step += 1;
            cx.notify();
        }
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        if self.step > 0 {
            self.step -= 1;
            cx.notify();
        }
    }

    /// Enter from the dialog: advance unless the capture demo has focus, and
    /// return whether the dialog should close.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.capture.focus_handle(cx).is_focused(window) {
            return false;
        }
        if self.last() {
            self.mark_seen(cx);
            true
        } else {
            self.step += 1;
            cx.notify();
            false
        }
    }

    fn set_capture(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.capture
            .update(cx, |input, cx| input.set_value(text, window, cx));
        self.capture_done = false;
        cx.notify();
    }

    fn copy(&self) -> &'static str {
        match self.step {
            0 => {
                "Your notes are plain Markdown files in this vault. Switch between Live, Source and Reading as you write; links and backlinks connect them and search finds anything."
            }
            1 => {
                "Write tasks as - [ ] lines in a note, or press ctrl-n to capture a task or event in one line. A time makes it an event; dates, priority and repeats are read from the end."
            }
            2 => {
                "Events are local .ics files in calendar/, with due tasks beside them by day. Month and week views, repeats and reminders are built in."
            }
            _ => {
                "Project folders become hubs for their notes, events and read-only repository status; Garden maps notes, links and activity. ctrl-p goes to a note, ctrl-shift-p opens the command palette and F10 opens the menus."
            }
        }
    }

    fn footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let progress = format!("Step {} of {}", self.step + 1, STEP_COUNT);
        let mut footer = div()
            .id("welcome-footer")
            .test_support()
            .flex()
            .items_center()
            .gap_2()
            .w_full();
        if !self.last() {
            footer = footer.child(
                Button::new("welcome-skip")
                    .label("Skip")
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx))),
            );
        }
        footer = footer
            .child(
                div()
                    .id("welcome-progress")
                    .test_support()
                    .aria_label(progress.clone())
                    .text_xs()
                    .text_color(muted)
                    .child(progress),
            )
            .child(div().flex_1());
        if self.step > 0 {
            footer = footer.child(
                Button::new("welcome-back")
                    .label("Back")
                    .ghost()
                    .on_click(cx.listener(|this, _, _, cx| this.back(cx))),
            );
        }
        footer
            .child(
                Button::new("welcome-next")
                    .label(if self.last() { "Done" } else { "Next" })
                    .primary()
                    .on_click(cx.listener(|this, _, window, cx| this.next(window, cx))),
            )
            .into_any_element()
    }

    fn stage_frame(&self, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        let stage = match self.step {
            0 => self.notes_stage(cx),
            1 => self.capture_stage(cx),
            2 => self.calendar_stage(cx),
            _ => self.rail_stage(cx),
        };
        div()
            .id(format!("welcome-stage-{}", self.step))
            .test_support()
            .w_full()
            .h(rems(scale::WELCOME_STAGE))
            .flex_shrink_0()
            .overflow_hidden()
            .border_1()
            .border_color(border)
            .bg(background)
            .text_color(foreground)
            .child(stage)
            .into_any_element()
    }

    fn notes_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let border = theme.border;
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let accent = crate::theme::accent(theme);
        let hover = theme.list_hover;
        let active = theme.list_active;

        let mode_button = |mode: NoteMode, label: &'static str, cx: &mut Context<Self>| {
            let id = match mode {
                NoteMode::Live => "welcome-note-live",
                NoteMode::Source => "welcome-note-source",
                NoteMode::Reading => "welcome-note-reading",
            };
            div()
                .id(id)
                .role(Role::Button)
                .test_support()
                .aria_label(label)
                .aria_selected(self.note_mode == mode)
                .flex()
                .items_center()
                .h_full()
                .px_2()
                .cursor_pointer()
                .text_sm()
                .when(self.note_mode == mode, move |cell| {
                    cell.bg(active).text_color(foreground)
                })
                .when(self.note_mode != mode, move |cell| {
                    cell.text_color(muted).hover(move |cell| cell.bg(hover))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.note_mode = mode;
                    cx.notify();
                }))
                .child(label)
                .into_any_element()
        };

        let tab_strip = div()
            .id("welcome-note-tabs")
            .test_support()
            .flex()
            .items_center()
            .h(rems(scale::BAR))
            .bg(theme.sidebar)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .h_full()
                    .flex()
                    .items_center()
                    .px_3()
                    .bg(foreground.opacity(0.06))
                    .border_r_1()
                    .border_color(border)
                    .text_sm()
                    .child("Week 3.md"),
            )
            .child(div().flex_1())
            .child(mode_button(NoteMode::Live, "Live", cx))
            .child(mode_button(NoteMode::Source, "Source", cx))
            .child(mode_button(NoteMode::Reading, "Reading", cx));

        let body = match self.note_mode {
            NoteMode::Live => div()
                .flex()
                .flex_col()
                .gap_2()
                .px_3()
                .py_2()
                .text_sm()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child("Week 3")
                        .child(div().w(px(2.)).h(rems(1.)).bg(accent)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child("Read")
                        .child(div().text_color(accent).child("Reading list"))
                        .child("before Friday."),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(muted)
                        .child("[ ]")
                        .child(
                            div()
                                .text_sm()
                                .text_color(foreground)
                                .child("Outline the parser"),
                        ),
                )
                .into_any_element(),
            NoteMode::Source => {
                let markers = HighlightStyle {
                    color: Some(muted),
                    ..Default::default()
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .text_sm()
                    .child(StyledText::new("# Week 3").with_highlights(vec![(0..1, markers)]))
                    .child(
                        StyledText::new("Read [[Reading list]] before Friday.")
                            .with_highlights(vec![(5..9, markers), (21..23, markers)]),
                    )
                    .child(
                        StyledText::new("- [ ] Outline the parser")
                            .with_highlights(vec![(0..5, markers)]),
                    )
                    .into_any_element()
            }
            NoteMode::Reading => div()
                .flex()
                .flex_col()
                .gap_2()
                .px_3()
                .py_2()
                .line_height(relative(1.6))
                .text_sm()
                .child("Week 3")
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child("Read")
                        .child(div().text_color(accent).child("Reading list"))
                        .child("before Friday."),
                )
                .child(div().text_color(muted).child("Outline the parser"))
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(tab_strip)
            .child(body)
            .into_any_element()
    }

    fn capture_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let border = theme.border;
        let hover = theme.list_hover;
        let today = jiff::ZonedDateTime::now().date();
        let text = self.capture.read(cx).value().to_string();
        let preview = super::tasks::capture_preview(&text, today)
            .unwrap_or_else(|| "Type a task or event".to_owned());
        let capture = app_core::capture::parse(&text, today);
        let empty = capture.title.trim().is_empty();
        let is_event = capture.time.is_some();

        let example_button = |id: &'static str, label: &'static str, text: &'static str| {
            Button::new(id)
                .label(label)
                .outline()
                .small()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_capture(text, window, cx);
                }))
        };

        let mut row = div()
            .id("welcome-capture-row")
            .test_support()
            .flex()
            .items_center()
            .gap_2()
            .h(rems(scale::ROW))
            .px_3()
            .child(if is_event {
                let time = capture
                    .time
                    .as_ref()
                    .map(|time| time.start.strftime("%H:%M").to_string())
                    .unwrap_or_default();
                div()
                    .text_xs()
                    .text_color(muted)
                    .child(time)
                    .into_any_element()
            } else {
                Button::new("welcome-capture-toggle")
                    .label(if self.capture_done { "[x]" } else { "[ ]" })
                    .ghost()
                    .small()
                    .accessibility_label(if self.capture_done {
                        "Mark demo task open"
                    } else {
                        "Mark demo task done"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.capture_done = !this.capture_done;
                        cx.notify();
                    }))
                    .into_any_element()
            });
        if !empty {
            row = row.child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_sm()
                    .when(self.capture_done && !is_event, move |title| {
                        title.text_color(muted)
                    })
                    .child(capture.title.clone()),
            );
        }
        let row = if empty {
            row.child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(muted)
                    .child("Your captured item appears here"),
            )
        } else {
            row
        };

        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Plus)
                            .size(rems(scale::ICON))
                            .text_color(muted),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.capture)
                                .id("welcome-capture-input")
                                .aria_label("Capture task or event")
                                .text_sm(),
                        ),
                    ),
            )
            .child(
                div()
                    .id("welcome-capture-examples")
                    .test_support()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_1()
                    .child(example_button(
                        "welcome-example-task",
                        "Try a task",
                        WELCOME_TASK,
                    ))
                    .child(example_button(
                        "welcome-example-event",
                        "Try an event",
                        WELCOME_EVENT,
                    )),
            )
            .child(
                div()
                    .id("welcome-capture-preview")
                    .test_support()
                    .aria_label(preview.clone())
                    .text_xs()
                    .text_color(muted)
                    .child(preview),
            )
            .child(
                div()
                    .border_1()
                    .border_color(border)
                    .when(!empty, move |row| row.hover(move |row| row.bg(hover)))
                    .child(row),
            )
            .into_any_element()
    }

    fn calendar_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let border = theme.border;
        let hover = theme.list_hover;
        let active = theme.list_active;
        let accent = crate::theme::accent(theme);
        let today = jiff::ZonedDateTime::now().date();
        let anchor = today;
        let selected = self.calendar_day;

        let mut weekdays = Vec::with_capacity(7);
        for label in calendar_view::WEEKDAYS {
            weekdays.push(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(muted)
                    .text_center()
                    .child(label),
            );
        }
        let days = calendar_view::month_days(anchor);
        let mut weeks = Vec::with_capacity(6);
        for week in days.chunks(7) {
            let mut cells = Vec::with_capacity(7);
            for date in week {
                let date = *date;
                let in_month = date.month() == anchor.month() && date.year() == anchor.year();
                let is_today = date == today;
                let is_selected = date == selected;
                let color = if is_today {
                    accent
                } else if in_month {
                    foreground
                } else {
                    muted
                };
                cells.push(
                    div()
                        .id(format!("welcome-calendar-day-{date}"))
                        .role(Role::Button)
                        .test_support()
                        .aria_label(date.to_string())
                        .aria_selected(is_selected)
                        .flex_1()
                        .h(rems(scale::X5))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(color)
                        .when(is_selected, move |cell| cell.bg(active))
                        .when(!is_selected, move |cell| {
                            cell.hover(move |cell| cell.bg(hover))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.calendar_day = date;
                            cx.notify();
                        }))
                        .child(date.day().to_string()),
                );
            }
            weeks.push(div().flex().children(cells));
        }

        let day_label = calendar_view::day_label(selected, today);
        let detail = if selected == today {
            format!("{day_label} - Exam 14:00 - Call mom")
        } else {
            format!("{day_label} - Nothing on this day")
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(rems(scale::ROW))
                    .px_3()
                    .border_b_1()
                    .border_color(border)
                    .text_sm()
                    .child(calendar_view::month_label(anchor))
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(muted).child("Month")),
            )
            .child(div().flex().items_center().py_1().px_3().children(weekdays))
            .child(div().flex().flex_col().px_3().children(weeks))
            .child(
                div()
                    .id("welcome-calendar-detail")
                    .test_support()
                    .aria_label(detail.clone())
                    .flex()
                    .items_center()
                    .h(rems(scale::ROW))
                    .mt_auto()
                    .px_3()
                    .border_t_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(if selected == today { foreground } else { muted })
                    .child(detail),
            )
            .into_any_element()
    }

    fn rail_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let border = theme.border;
        let sidebar = theme.sidebar;

        let mut cells = Vec::with_capacity(RailView::ALL.len());
        for view in RailView::ALL {
            let selected = self.rail_view == view;
            let color = if selected { foreground } else { muted };
            let id = format!("welcome-rail-{}", view.label().to_lowercase());
            cells.push(
                div().w_full().h(rems(scale::BAR)).child(
                    Button::new(id)
                        .ghost()
                        .selected(selected)
                        .accessibility_label(view.label())
                        .w_full()
                        .h(rems(scale::BAR))
                        .px_0()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.rail_view = view;
                            cx.notify();
                        }))
                        .child(
                            Icon::default()
                                .path(view.icon())
                                .size(rems(scale::ICON))
                                .text_color(color),
                        ),
                ),
            );
        }

        let current = self.rail_view;
        let rows = current.preview().map(|(marker, title)| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(rems(scale::ROW))
                .px_3()
                .text_sm()
                .child(
                    div()
                        .w(rems(scale::X8))
                        .flex_none()
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(marker),
                )
                .child(div().min_w_0().truncate().child(title))
                .into_any_element()
        });

        div()
            .flex()
            .size_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(rems(scale::BAR))
                    .flex_shrink_0()
                    .bg(sidebar)
                    .border_r_1()
                    .border_color(border)
                    .children(cells),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(rems(scale::BAR))
                            .px_3()
                            .border_b_1()
                            .border_color(border)
                            .child(
                                Icon::default()
                                    .path(current.icon())
                                    .size(rems(scale::ICON))
                                    .text_color(muted),
                            )
                            .child(div().text_sm().child(current.label())),
                    )
                    .child(
                        div()
                            .id("welcome-rail-description")
                            .test_support()
                            .aria_label(current.description())
                            .px_3()
                            .py_2()
                            .text_xs()
                            .text_color(muted)
                            .child(current.description()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .border_t_1()
                            .border_color(border)
                            .children(rows),
                    ),
            )
            .into_any_element()
    }
}

impl Render for WelcomeGuide {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let foreground = cx.theme().foreground;
        let copy = self.copy();
        div()
            .id("welcome-guide")
            .test_support()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .text_sm()
            .text_color(foreground)
            .child(self.stage_frame(cx))
            .child(
                div()
                    .id("welcome-copy")
                    .test_support()
                    .aria_label(copy)
                    .line_height(relative(1.45))
                    .text_color(foreground)
                    .child(copy),
            )
            .child(self.footer(cx))
    }
}

impl Shell {
    pub(super) fn mark_welcome_seen(&self) {
        if let Some(paths) = &self.app_paths
            && let Err(error) = paths.mark_welcome_seen()
        {
            tracing::warn!(%error, "welcome guide dismissed, but its marker was not saved");
        }
    }

    pub(super) fn open_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        let guide = cx.new(|cx| WelcomeGuide::new(weak, window, cx));
        let guide_weak = guide.downgrade();
        let guide_clone = guide.clone();
        let shell_close = cx.entity().downgrade();
        let width = window.rem_size() * scale::DIALOG;
        let top = rems(scale::PANEL_TOP).to_pixels(window.rem_size());
        let popover = cx.theme().popover;
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                let focus = guide_clone.read(cx).focus.clone();
                focus.focus(window, cx);
            }
            let guide_weak = guide_weak.clone();
            let shell_close = shell_close.clone();
            dialog
                .w(width)
                .margin_top(top)
                .bg(popover)
                .entrance(DialogEntrance::None)
                .title("Welcome to ksic")
                .close_button(false)
                .child(guide_clone.clone())
                .on_ok(move |_, window, cx| {
                    guide_weak
                        .update(cx, |guide, cx| guide.enter(window, cx))
                        .unwrap_or(true)
                })
                .on_close(move |_, _, cx| {
                    if let Some(shell) = shell_close.upgrade() {
                        shell.update(cx, |shell, _| shell.mark_welcome_seen());
                    }
                })
        });
        cx.notify();
    }
}
