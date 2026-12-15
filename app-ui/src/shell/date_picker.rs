//! The shared date picker (D-0047): Today, Tomorrow, Next week, pick a day, clear.
//!
//! One component serves every date input. The model is plain data so its keys and
//! choices are unit-tested without a window; the shell owns the one open picker and a
//! `DateTarget` says what a choice writes. The event form is the second target; M15-010 adds
//! the capture prompt.

use jiff::ToSpan;
use jiff::civil::Date;

use super::motion::{SETTLE_REMS, overlay_enter};
use super::*;

/// What a chosen date is written to.
#[derive(Clone)]
pub(super) enum DateTarget {
    /// One task's `📅` due date.
    TaskDue(DuePrompt),
    /// The date field of the open event form.
    EventDate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DateChoice {
    Today,
    Tomorrow,
    NextWeek,
    Pick,
    Clear,
}

/// What a key or click asks the shell to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PickerOutcome {
    /// Keep the picker open.
    Stay,
    Close,
    /// Write this date, or clear the date.
    Apply(Option<Date>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The shortcut list, with the selected row.
    Menu(usize),
    /// The month grid, with the day under the cursor.
    Month(Date),
}

pub(super) struct DatePicker {
    pub(super) target: DateTarget,
    /// What the date is for, named in the header.
    pub(super) title: String,
    pub(super) today: Date,
    /// The date the field holds now; Clear is offered only when there is one.
    pub(super) current: Option<Date>,
    /// Whether "No date" is offered; an event always has a day.
    pub(super) clearable: bool,
    stage: Stage,
    /// A refused write, shown under the choices until the next attempt.
    pub(super) message: Option<String>,
}

impl DatePicker {
    pub(super) fn new(
        target: DateTarget,
        title: impl Into<String>,
        current: Option<Date>,
        today: Date,
    ) -> Self {
        Self {
            target,
            title: title.into(),
            today,
            current,
            clearable: true,
            stage: Stage::Menu(0),
            message: None,
        }
    }

    pub(super) fn choices(&self) -> Vec<DateChoice> {
        let mut choices = vec![
            DateChoice::Today,
            DateChoice::Tomorrow,
            DateChoice::NextWeek,
            DateChoice::Pick,
        ];
        if self.current.is_some() && self.clearable {
            choices.push(DateChoice::Clear);
        }
        choices
    }

    /// The day a shortcut stands for. "Next week" is the coming Monday, so the row
    /// shows the date it will write.
    pub(super) fn date_of(&self, choice: DateChoice) -> Option<Date> {
        match choice {
            DateChoice::Today => Some(self.today),
            DateChoice::Tomorrow => self.today.checked_add(1.day()).ok(),
            DateChoice::NextWeek => {
                let ahead = 7 - i64::from(self.today.weekday().to_monday_zero_offset());
                self.today.checked_add(ahead.days()).ok()
            }
            DateChoice::Pick | DateChoice::Clear => None,
        }
    }

    #[cfg(test)]
    pub(super) fn in_month(&self) -> bool {
        matches!(self.stage, Stage::Month(_))
    }

    pub(super) fn selected_choice(&self) -> Option<DateChoice> {
        match self.stage {
            Stage::Menu(row) => self.choices().get(row).copied(),
            Stage::Month(_) => None,
        }
    }

    /// The day under the cursor while the month grid is up.
    pub(super) fn cursor(&self) -> Option<Date> {
        match self.stage {
            Stage::Month(date) => Some(date),
            Stage::Menu(_) => None,
        }
    }

    /// Take a shortcut row, by click or Enter.
    pub(super) fn choose(&mut self, choice: DateChoice) -> PickerOutcome {
        match choice {
            DateChoice::Pick => {
                let start = self.current.unwrap_or(self.today);
                self.stage = Stage::Month(start);
                PickerOutcome::Stay
            }
            DateChoice::Clear => PickerOutcome::Apply(None),
            shortcut => match self.date_of(shortcut) {
                Some(date) => PickerOutcome::Apply(Some(date)),
                None => PickerOutcome::Stay,
            },
        }
    }

    /// A key while the picker is open.
    pub(super) fn key(&mut self, key: &str) -> PickerOutcome {
        match self.stage {
            Stage::Menu(row) => {
                let last = self.choices().len() - 1;
                match key {
                    "escape" => return PickerOutcome::Close,
                    "up" => self.stage = Stage::Menu(row.saturating_sub(1)),
                    "down" => self.stage = Stage::Menu((row + 1).min(last)),
                    "home" => self.stage = Stage::Menu(0),
                    "end" => self.stage = Stage::Menu(last),
                    "enter" => {
                        if let Some(choice) = self.selected_choice() {
                            return self.choose(choice);
                        }
                    }
                    _ => {}
                }
            }
            Stage::Month(cursor) => {
                let moved = match key {
                    "escape" => {
                        // One step back: the grid returns to the list on "Pick".
                        let pick = self
                            .choices()
                            .iter()
                            .position(|choice| *choice == DateChoice::Pick)
                            .unwrap_or(0);
                        self.stage = Stage::Menu(pick);
                        return PickerOutcome::Stay;
                    }
                    "enter" => return PickerOutcome::Apply(Some(cursor)),
                    "left" => cursor.checked_sub(1.day()),
                    "right" => cursor.checked_add(1.day()),
                    "up" => cursor.checked_sub(7.days()),
                    "down" => cursor.checked_add(7.days()),
                    "pageup" => cursor.checked_sub(1.month()),
                    "pagedown" => cursor.checked_add(1.month()),
                    _ => return PickerOutcome::Stay,
                };
                if let Ok(date) = moved {
                    self.stage = Stage::Month(date);
                }
            }
        }
        PickerOutcome::Stay
    }

    /// Step the grid a month; a click on its arrows.
    pub(super) fn step_month(&mut self, forward: bool) {
        if let Stage::Month(cursor) = self.stage {
            let moved = if forward {
                cursor.checked_add(1.month())
            } else {
                cursor.checked_sub(1.month())
            };
            if let Ok(date) = moved {
                self.stage = Stage::Month(date);
            }
        }
    }
}

/// `Fri 18 Dec`, with the year when it is not this one.
pub(super) fn picker_date(date: Date, today: Date) -> String {
    let day = calendar_view::day_date(date);
    if date.year() == today.year() {
        day
    } else {
        format!("{day} {}", date.year())
    }
}

fn choice_label(choice: DateChoice) -> &'static str {
    match choice {
        DateChoice::Today => "Today",
        DateChoice::Tomorrow => "Tomorrow",
        DateChoice::NextWeek => "Next week",
        DateChoice::Pick => "Pick a date",
        DateChoice::Clear => "No date",
    }
}

fn choice_id(choice: DateChoice) -> &'static str {
    match choice {
        DateChoice::Today => "date-today",
        DateChoice::Tomorrow => "date-tomorrow",
        DateChoice::NextWeek => "date-next-week",
        DateChoice::Pick => "date-pick",
        DateChoice::Clear => "date-clear",
    }
}

impl Shell {
    /// Show the picker over the window and take the keyboard for it.
    pub(super) fn open_date_picker(
        &mut self,
        picker: DatePicker,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.date_picker = Some(picker);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn close_date_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.date_picker.take().is_some() {
            // The picker is shell-focused; hand the keyboard back to where it was.
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// A key while the picker is open; it swallows every key.
    pub(super) fn date_picker_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outcome = match self.date_picker.as_mut() {
            Some(picker) => picker.key(key),
            None => return,
        };
        self.finish_date_pick(outcome, window, cx);
    }

    pub(super) fn finish_date_pick(
        &mut self,
        outcome: PickerOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match outcome {
            PickerOutcome::Stay => cx.notify(),
            PickerOutcome::Close => self.close_date_picker(window, cx),
            PickerOutcome::Apply(date) => {
                let Some(target) = self
                    .date_picker
                    .as_ref()
                    .map(|picker| picker.target.clone())
                else {
                    return;
                };
                match target {
                    DateTarget::TaskDue(prompt) => self.write_task_due(&prompt, date, window, cx),
                    DateTarget::EventDate => self.apply_event_date(date, window, cx),
                }
            }
        }
    }

    /// The picker as a centred panel under a scrim; the scrim closes it.
    pub(super) fn date_picker_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let picker = self.date_picker.as_ref()?;
        let theme = cx.theme();
        let (popover, border, overlay) = (theme.popover, theme.border, theme.overlay);
        let (muted, foreground) = (theme.muted_foreground, theme.foreground);
        let (active, hover) = (theme.list_active, theme.list_hover);
        let today = picker.today;

        let body = if let Some(cursor) = picker.cursor() {
            self.month_grid(cursor, today, picker.current, cx)
        } else {
            let selected = picker.selected_choice();
            let mut list = div().flex().flex_col();
            for choice in picker.choices() {
                let chosen = selected == Some(choice);
                let detail = match choice {
                    DateChoice::Clear => picker
                        .current
                        .map(|date| format!("now {}", picker_date(date, today))),
                    _ => picker.date_of(choice).map(|date| picker_date(date, today)),
                };
                let label = choice_label(choice);
                list = list.child(
                    div()
                        .id(choice_id(choice))
                        .role(Role::Button)
                        .test_support()
                        .aria_label(label)
                        .aria_selected(chosen)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .h(rems(scale::ROW))
                        .px_3()
                        .cursor_pointer()
                        .when(chosen, move |row| row.bg(active))
                        .when(!chosen, move |row| row.hover(move |row| row.bg(hover)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            let outcome = match this.date_picker.as_mut() {
                                Some(picker) => picker.choose(choice),
                                None => return,
                            };
                            this.finish_date_pick(outcome, window, cx);
                        }))
                        .child(div().child(label))
                        .when_some(detail, |row, detail| {
                            row.child(div().text_xs().text_color(muted).child(detail))
                        }),
                );
            }
            list.into_any_element()
        };

        let message = picker.message.clone().map(|message| {
            let notice = Notice::danger(message);
            div()
                .border_t_1()
                .border_color(border)
                .px_3()
                .py_2()
                .child(inline_notice("date-message", &notice, cx))
        });

        let panel = overlay_enter(
            div()
                .id("date-picker-panel")
                .role(Role::Dialog)
                .test_support()
                .aria_label(picker.title.clone())
                .w(rems(scale::MENU_WIDE))
                .max_w_full()
                .flex()
                .flex_col()
                .bg(popover)
                .border_1()
                .border_color(border)
                .text_color(foreground)
                // A click inside the panel must not reach the scrim.
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .px_3()
                        .py_2()
                        .border_b_1()
                        .border_color(border)
                        .text_xs()
                        .text_color(muted)
                        .truncate()
                        .child(picker.title.clone()),
                )
                .child(body)
                .children(message),
            "date-picker-panel-enter",
            rems(0.),
            rems(SETTLE_REMS),
            false,
        );
        Some(
            div()
                .id("date-picker")
                .test_support()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(rems(scale::PANEL_TOP))
                .bg(overlay)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_date_picker(window, cx);
                }))
                .child(panel)
                .into_any_element(),
        )
    }

    /// The Monday-first month grid with the cursor day and today marked.
    fn month_grid(
        &self,
        cursor: Date,
        today: Date,
        current: Option<Date>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (muted, foreground) = (theme.muted_foreground, theme.foreground);
        let (active, hover) = (theme.list_active, theme.list_hover);
        let accent = crate::theme::accent(theme);
        let days = calendar_view::month_days(cursor);
        let mut grid = div().flex().flex_col().px_2().pb_2();
        grid = grid.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(rems(scale::BAR))
                .child(
                    Button::new("date-prev-month")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::ChevronLeft))
                        .accessibility_label("Previous month")
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            if let Some(picker) = this.date_picker.as_mut() {
                                picker.step_month(false);
                            }
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .id("date-month")
                        .test_support()
                        .aria_label(calendar_view::month_label(cursor))
                        .child(calendar_view::month_label(cursor)),
                )
                .child(
                    Button::new("date-next-month")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::ChevronRight))
                        .accessibility_label("Next month")
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            if let Some(picker) = this.date_picker.as_mut() {
                                picker.step_month(true);
                            }
                            cx.notify();
                        })),
                ),
        );
        grid = grid.child(
            div()
                .flex()
                .children(calendar_view::WEEKDAYS.iter().map(|name| {
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_xs()
                        .text_color(muted)
                        .child(name.chars().take(2).collect::<String>())
                })),
        );
        for week in days.chunks(7) {
            grid = grid.child(div().flex().children(week.iter().map(|day| {
                let date = *day;
                let here = date == cursor;
                let outside = date.month() != cursor.month();
                div()
                    .id(format!("date-day-{date}"))
                    .role(Role::Button)
                    .test_support()
                    .aria_label(date.to_string())
                    .aria_selected(here)
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(rems(scale::ROW))
                    .cursor_pointer()
                    .text_color(if outside { muted } else { foreground })
                    .when(Some(date) == current, move |cell| cell.border_b_1())
                    .when(date == today, move |cell| cell.text_color(accent))
                    .when(here, move |cell| cell.bg(active))
                    .when(!here, move |cell| cell.hover(move |cell| cell.bg(hover)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.finish_date_pick(PickerOutcome::Apply(Some(date)), window, cx);
                    }))
                    .child(date.day().to_string())
            })));
        }
        grid.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::Weekday;

    /// A Friday.
    const TODAY: Date = Date::constant(2026, 12, 11);

    fn picker(current: Option<Date>) -> DatePicker {
        DatePicker::new(
            DateTarget::TaskDue(DuePrompt {
                path: "a.md".to_owned(),
                start: 0,
                title: "task".to_owned(),
            }),
            "Due date",
            current,
            TODAY,
        )
    }

    #[test]
    fn shortcuts_name_the_dates_they_write() {
        let picker = picker(None);
        assert_eq!(picker.date_of(DateChoice::Today), Some(TODAY));
        assert_eq!(
            picker.date_of(DateChoice::Tomorrow),
            Some(Date::constant(2026, 12, 12))
        );
        // The coming Monday, for every weekday including a Monday itself.
        let next_week = picker.date_of(DateChoice::NextWeek).expect("next week");
        assert_eq!(next_week, Date::constant(2026, 12, 14));
        assert_eq!(next_week.weekday(), Weekday::Monday);
        let monday = DatePicker::new(
            picker.target.clone(),
            "x",
            None,
            Date::constant(2026, 12, 14),
        );
        assert_eq!(
            monday.date_of(DateChoice::NextWeek),
            Some(Date::constant(2026, 12, 21))
        );
    }

    #[test]
    fn clear_is_offered_only_when_there_is_a_date() {
        assert!(!picker(None).choices().contains(&DateChoice::Clear));
        let mut with_date = picker(Some(TODAY));
        assert_eq!(with_date.choices().last(), Some(&DateChoice::Clear));
        assert_eq!(
            with_date.choose(DateChoice::Clear),
            PickerOutcome::Apply(None)
        );
    }

    #[test]
    fn the_list_moves_and_enter_applies_the_selected_row() {
        let mut picker = picker(None);
        assert_eq!(picker.selected_choice(), Some(DateChoice::Today));
        assert_eq!(picker.key("down"), PickerOutcome::Stay);
        assert_eq!(picker.selected_choice(), Some(DateChoice::Tomorrow));
        assert_eq!(
            picker.key("enter"),
            PickerOutcome::Apply(Some(Date::constant(2026, 12, 12)))
        );
        // The selection stops at both ends.
        picker.key("up");
        picker.key("up");
        assert_eq!(picker.selected_choice(), Some(DateChoice::Today));
        picker.key("end");
        assert_eq!(picker.selected_choice(), Some(DateChoice::Pick));
        assert_eq!(picker.key("escape"), PickerOutcome::Close);
    }

    #[test]
    fn the_month_grid_moves_by_day_week_and_month() {
        let mut picker = picker(Some(Date::constant(2026, 12, 20)));
        assert_eq!(picker.choose(DateChoice::Pick), PickerOutcome::Stay);
        assert!(picker.in_month());
        assert_eq!(picker.cursor(), Some(Date::constant(2026, 12, 20)));
        picker.key("right");
        picker.key("down");
        assert_eq!(picker.cursor(), Some(Date::constant(2026, 12, 28)));
        picker.key("pagedown");
        assert_eq!(picker.cursor(), Some(Date::constant(2027, 1, 28)));
        picker.key("left");
        picker.key("up");
        assert_eq!(picker.cursor(), Some(Date::constant(2027, 1, 20)));
        assert_eq!(
            picker.key("enter"),
            PickerOutcome::Apply(Some(Date::constant(2027, 1, 20)))
        );
        // Escape steps back to the list; a second one closes.
        assert_eq!(picker.key("escape"), PickerOutcome::Stay);
        assert!(!picker.in_month());
        assert_eq!(picker.selected_choice(), Some(DateChoice::Pick));
        assert_eq!(picker.key("escape"), PickerOutcome::Close);
    }

    #[test]
    fn picking_starts_on_today_without_a_date() {
        let mut picker = picker(None);
        picker.choose(DateChoice::Pick);
        assert_eq!(picker.cursor(), Some(TODAY));
    }

    #[test]
    fn dates_name_their_year_only_when_it_is_not_this_one() {
        assert_eq!(
            picker_date(Date::constant(2026, 12, 18), TODAY),
            "Fri 18 Dec"
        );
        assert_eq!(
            picker_date(Date::constant(2027, 12, 5), TODAY),
            "Sun 5 Dec 2027"
        );
    }
}
