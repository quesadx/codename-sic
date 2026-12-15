//! The first-run welcome guide: four short steps with live, clickable stages
//! built from the app's own primitives. Nothing here writes to the vault.
// shortcut: the stages mirror the panes with shared tokens and primitives instead
// of extracting production pane widgets; upgrade if those become shared components.

use super::dialogs::dialog_footer;
use super::*;
use garden::{GardenPreview, PlantColors};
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

impl NoteMode {
    fn label(self) -> &'static str {
        match self {
            Self::Live => LIVE_MODE,
            Self::Source => SOURCE_MODE,
            Self::Reading => PREVIEW_MODE,
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Live => Self::Source,
            Self::Source => Self::Reading,
            Self::Reading => Self::Live,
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
    garden: GardenPreview,
    _events: Vec<Subscription>,
}

impl WelcomeGuide {
    fn new(shell: WeakEntity<Shell>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let capture = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Task or event - added to Week 3")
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
            garden: GardenPreview::demo(),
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
                "Garden maps every note to a plant, links to leaves and edits to colour; project folders become hubs for their notes, events and read-only repository status. ctrl-p goes to a note, ctrl-shift-p opens the command palette and F10 opens the menus."
            }
        }
    }

    fn footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let progress = format!("Step {} of {}", self.step + 1, STEP_COUNT);
        let mut leading = div().flex().items_center().gap_2();
        if !self.last() {
            leading = leading.child(
                Button::new("welcome-skip")
                    .label("Skip")
                    .ghost()
                    .on_click(cx.listener(|this, _, window, cx| this.dismiss(window, cx))),
            );
        }
        leading = leading.child(
            div()
                .id("welcome-progress")
                .test_support()
                .aria_label(progress.clone())
                .text_xs()
                .text_color(muted)
                .child(progress),
        );
        let back: AnyElement = if self.step > 0 {
            Button::new("welcome-back")
                .label("Back")
                .ghost()
                .on_click(cx.listener(|this, _, _, cx| this.back(cx)))
                .into_any_element()
        } else {
            div().into_any_element()
        };
        dialog_footer(
            Some(leading.into_any_element()),
            back,
            Button::new("welcome-next")
                .label(if self.last() { "Done" } else { "Next" })
                .primary()
                .on_click(cx.listener(|this, _, window, cx| this.next(window, cx))),
        )
        .into_any_element()
    }

    fn stage_frame(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        let stage = match self.step {
            0 => self.notes_stage(cx),
            1 => self.capture_stage(cx),
            2 => self.calendar_stage(cx),
            _ => self.garden_stage(window, cx),
        };
        div()
            .id(format!("welcome-stage-{}", self.step))
            .test_support()
            .relative()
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

        let mode_label = self.note_mode.label();
        let mode_cell = div()
            .id("welcome-note-mode")
            .role(Role::Button)
            .test_support()
            .aria_label(mode_label)
            .flex()
            .items_center()
            .h_full()
            .px_3()
            .border_l_1()
            .border_b_1()
            .border_color(border)
            .text_sm()
            .text_color(muted)
            .cursor_pointer()
            .hover(move |cell| cell.bg(hover).text_color(foreground))
            .on_click(cx.listener(|this, _, _, cx| {
                this.note_mode = this.note_mode.next();
                cx.notify();
            }))
            .child(mode_label);

        let tab_strip = div()
            .id("welcome-note-tabs")
            .test_support()
            .flex()
            .items_center()
            .h(rems(scale::BAR))
            .bg(theme.sidebar)
            .child(
                div()
                    .flex()
                    .h_full()
                    .items_center()
                    .px_3()
                    .bg(theme.tokens.tab_active)
                    .border_r_1()
                    .border_color(border)
                    .text_sm()
                    .child("Week 3"),
            )
            .child(div().flex_1().h_full().border_b_1().border_color(border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h_full()
                    .px_2()
                    .border_b_1()
                    .border_color(border)
                    .text_color(muted)
                    .child(Icon::new(IconName::ChevronDown).size(rems(scale::ICON))),
            )
            .child(mode_cell);

        let link = theme.colors.link;
        let heading_size = rems(scale::NOTE_TEXT * 1.8);
        let paragraph = div()
            .flex()
            .items_center()
            .gap_1()
            .child("Read")
            .child(div().text_color(link).child("Reading list"))
            .child("before Friday.");
        let checkbox = div()
            .flex_none()
            .size(rems(scale::ICON_SM))
            .border_1()
            .border_color(muted);
        let task = div()
            .flex()
            .items_center()
            .gap_2()
            .child(checkbox)
            .child("Outline the parser");

        let body = match self.note_mode {
            NoteMode::Live => div()
                .flex()
                .flex_col()
                .gap_3()
                .px(rems(scale::NOTE_PAD))
                .py_3()
                .text_size(rems(scale::NOTE_TEXT))
                .line_height(relative(1.45))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            div()
                                .text_size(heading_size)
                                .font_weight(gpui_kit::FontWeight::BOLD)
                                .line_height(relative(1.15))
                                .child(StyledText::new("# Week 3").with_highlights(vec![(
                                    0..2,
                                    HighlightStyle {
                                        color: Some(muted),
                                        ..Default::default()
                                    },
                                )])),
                        )
                        .child(div().w(px(2.)).h(rems(scale::X5)).bg(accent)),
                )
                .child(paragraph)
                .child(task)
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
                    .px(rems(scale::NOTE_PAD))
                    .py_3()
                    .text_size(rems(scale::NOTE_TEXT))
                    .line_height(relative(1.45))
                    .child(StyledText::new("# Week 3").with_highlights(vec![(0..2, markers)]))
                    .child(
                        StyledText::new("Read [[Reading list]] before Friday.")
                            .with_highlights(vec![(5..7, markers), (19..21, markers)]),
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
                .gap_3()
                .px(rems(scale::NOTE_PAD))
                .py_3()
                .text_size(rems(scale::NOTE_TEXT))
                .line_height(relative(scale::READING_LEADING))
                .child(
                    div()
                        .text_size(heading_size)
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .line_height(relative(1.15))
                        .child("Week 3"),
                )
                .child(paragraph)
                .child(task)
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
        let active = theme.accent;
        let active_foreground = theme.accent_foreground;
        let today = jiff::ZonedDateTime::now().date();
        let text = self.capture.read(cx).value().to_string();
        let preview = super::tasks::capture_preview(&text, today)
            .unwrap_or_else(|| "Type a task or event".to_owned());
        let capture = app_core::capture::parse(&text, today);
        let empty = capture.title.trim().is_empty();
        let is_event = capture.time.is_some();
        let action = if is_event {
            "Add event".to_owned()
        } else {
            "Add to Week 3".to_owned()
        };

        let example_button = |id: &'static str, label: &'static str, text: &'static str| {
            Button::new(id)
                .label(label)
                .ghost()
                .small()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.set_capture(text, window, cx);
                }))
        };

        let prompt = div()
            .flex_none()
            .px_3()
            .border_b_1()
            .border_color(border)
            .child(
                Input::new(&self.capture)
                    .id("welcome-capture-input")
                    .aria_label("Capture task or event")
                    .appearance(false)
                    .p_0()
                    .text_sm()
                    .prefix(Icon::new(IconName::Search).text_color(muted)),
            );

        let panel = div()
            .w_full()
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(border)
            .child(prompt)
            .child(
                div().p_1().child(
                    div()
                        .id("welcome-capture-action")
                        .test_support()
                        .aria_label(action.clone())
                        .flex()
                        .items_center()
                        .w_full()
                        .min_h(rems(scale::BAR))
                        .px_2()
                        .py_1()
                        .bg(active)
                        .text_color(active_foreground)
                        .text_sm()
                        .child(action),
                ),
            )
            .child(
                div().border_t_1().border_color(border).px_3().py_2().child(
                    div()
                        .id("welcome-capture-preview")
                        .test_support()
                        .aria_label(preview.clone())
                        .text_xs()
                        .text_color(muted)
                        .child(preview),
                ),
            );

        let marker: AnyElement = if is_event {
            let time = capture
                .time
                .as_ref()
                .map(|time| time.start.strftime("%H:%M").to_string())
                .unwrap_or_default();
            div()
                .flex_none()
                .text_xs()
                .text_color(muted)
                .child(time)
                .into_any_element()
        } else {
            div()
                .id("welcome-capture-toggle")
                .role(Role::Button)
                .test_support()
                .aria_label(if self.capture_done {
                    "Mark demo task open"
                } else {
                    "Mark demo task done"
                })
                .flex_none()
                .text_xs()
                .text_color(muted)
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.capture_done = !this.capture_done;
                    cx.notify();
                }))
                .child(if self.capture_done { "[x]" } else { "[ ]" })
                .into_any_element()
        };
        let due = capture
            .due
            .map(|due| date_picker::picker_date(due, today))
            .unwrap_or_default();
        let meta = [
            Some(due).filter(|due| !due.is_empty()),
            capture
                .priority
                .filter(|_| !is_event)
                .map(|priority| priority.as_str().to_owned()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" - ");

        let result = if empty {
            div()
                .px_3()
                .py_2()
                .text_xs()
                .text_color(muted)
                .child("Your captured item appears here")
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap_2()
                .h(rems(scale::ROW))
                .px_3()
                .text_sm()
                .child(marker)
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .when(self.capture_done && !is_event, move |title| {
                            title.text_color(muted)
                        })
                        .child(capture.title.clone()),
                )
                .when(!meta.is_empty(), |row| {
                    row.child(div().flex_none().text_xs().text_color(muted).child(meta))
                })
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_2()
            .p_3()
            .child(panel)
            .child(
                div()
                    .id("welcome-capture-examples")
                    .test_support()
                    .flex()
                    .items_center()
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
            .child(result)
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

        let view_tab = |id: &'static str, label: &'static str, selected: bool| {
            div()
                .id(id)
                .test_support()
                .aria_label(label)
                .aria_selected(selected)
                .flex()
                .items_center()
                .h(rems(scale::ROW))
                .px_2()
                .text_sm()
                .when(selected, move |tab| tab.bg(active).text_color(foreground))
                .child(label)
        };

        let header = div()
            .id("welcome-calendar-header")
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .flex_wrap()
            .gap_2()
            .min_h(rems(scale::BAR))
            .py_1()
            .px_3()
            .bg(theme.background)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .min_w_0()
                    .child(
                        Button::new("welcome-calendar-prev")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::ChevronLeft))
                            .accessibility_label("Previous"),
                    )
                    .child(
                        div()
                            .id("welcome-calendar-title")
                            .test_support()
                            .aria_label(calendar_view::month_label(anchor))
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(foreground)
                            .child(calendar_view::month_label(anchor)),
                    )
                    .child(
                        Button::new("welcome-calendar-next")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::ChevronRight))
                            .accessibility_label("Next"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(rems(scale::ROW))
                            .px_2()
                            .text_sm()
                            .child("Today"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .flex_wrap()
                    .gap_1()
                    .ml_auto()
                    .min_w_0()
                    .child(
                        Button::new("welcome-calendar-new")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Plus))
                            .label("New event")
                            .accessibility_label("New event"),
                    )
                    .child(view_tab("welcome-calendar-month", "Month", true))
                    .child(view_tab("welcome-calendar-week", "Week", false)),
            );

        let weekdays =
            div()
                .flex()
                .flex_none()
                .py_1()
                .children(calendar_view::WEEKDAYS.into_iter().map(|label| {
                    div()
                        .flex_1()
                        .text_xs()
                        .text_color(muted)
                        .text_center()
                        .child(label)
                }));
        let days = calendar_view::month_days(anchor);
        let mut weeks = Vec::with_capacity(6);
        for week in days.chunks(7) {
            let mut cells = Vec::with_capacity(7);
            for date in week {
                let date = *date;
                let in_month = date.month() == anchor.month() && date.year() == anchor.year();
                let is_today = date == today;
                let is_selected = date == selected;
                let left_border = date.weekday().to_monday_zero_offset() != 0;
                let color = if is_today {
                    accent
                } else if in_month {
                    foreground
                } else {
                    muted
                };
                let number = if is_today {
                    accent
                } else if in_month {
                    foreground
                } else {
                    muted
                };
                let mut cell = div()
                    .id(format!("welcome-calendar-day-{date}"))
                    .role(Role::Button)
                    .test_support()
                    .aria_label(date.to_string())
                    .aria_selected(is_selected)
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .when(left_border, |day| day.border_l_1())
                    .border_color(border)
                    .px_1()
                    .py(px(scale::HAIRLINE_PX))
                    .line_height(relative(1.0))
                    .overflow_hidden()
                    .cursor_pointer()
                    .text_color(color)
                    .when(is_selected, move |day| day.bg(active))
                    .when(!is_selected, move |day| day.hover(move |day| day.bg(hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.calendar_day = date;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_end()
                            .text_xs()
                            .text_color(number)
                            .child(date.day().to_string()),
                    );
                if is_today {
                    cell = cell.child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_xs()
                            .child(div().min_w_0().truncate().child("Exam")),
                    );
                }
                cells.push(cell);
            }
            weeks.push(div().flex().flex_1().min_h_0().children(cells));
        }

        let day_label = calendar_view::day_label(selected, today);
        let day_items = if selected == today {
            "14:00 Exam - [ ] Call mom"
        } else {
            "Nothing on this day"
        };
        let detail = format!("{day_label} - {day_items}");

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(weekdays)
            .child(
                div()
                    .id("welcome-calendar-grid")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .children(weeks),
            )
            .child(
                div()
                    .id("welcome-calendar-detail")
                    .test_support()
                    .aria_label(detail)
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(muted)
                    .child(div().truncate().child(day_label))
                    .child(div().flex_none().child(day_items)),
            )
            .into_any_element()
    }

    fn garden_stage(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let rem = f32::from(window.rem_size());
        // The dialog body pads 16px on each side and the stage owns a 1px border.
        let viewport = (
            (rem * scale::DIALOG - 32.0 - 2.0).max(1.0),
            (rem * scale::WELCOME_STAGE - 2.0).max(1.0),
        );
        let colors = PlantColors {
            green: theme.colors.success,
            gray: theme.muted_foreground,
            border: theme.border,
            accent: crate::theme::accent(theme),
        };
        div()
            .size_full()
            .relative()
            .child(
                self.garden
                    .render(rem, viewport, colors, theme.muted_foreground),
            )
            .child(
                div()
                    .id("welcome-garden-key")
                    .test_support()
                    .absolute()
                    .left(rems(scale::X4))
                    .bottom(rems(scale::X4))
                    .flex()
                    .items_center()
                    .h(rems(scale::ROW))
                    .px(rems(scale::X2))
                    .bg(theme.popover)
                    .border_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.foreground)
                    .child("Key"),
            )
            .into_any_element()
    }
}

impl Render for WelcomeGuide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
            .child(self.stage_frame(window, cx))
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
