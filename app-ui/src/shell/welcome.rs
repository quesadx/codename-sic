//! The first-run welcome guide: four short steps with live, clickable stages
//! built from the app's own primitives. Nothing here writes to the vault.
// shortcut: the stages mirror the panes with shared tokens and primitives instead
// of extracting production pane widgets; upgrade if those become shared components.

use super::dialogs::dialog_footer;
use super::themes::{ThemeApply, swatch, swatch_strip};
use super::*;
use crate::theme::scheme::{self, Scheme};
use garden::{GardenPreview, PlantColors};
use gpui_kit::{HighlightStyle, StyledText};
use std::cell::Cell;

type Choice = app_runtime::Theme;

const STEP_COUNT: usize = 4;

/// The themes the guide offers by name: a spread of dark and light looks. The rest
/// are one click away in the picker.
const FEATURED: [&str; 12] = [
    "nord",
    "github",
    "gruvbox-dark-hard",
    "solarized-light",
    "dracula",
    "catppuccin-latte",
    "tokyo-night-dark",
    "rose-pine-dawn",
    "catppuccin-mocha",
    "ayu-light",
    "everforest",
    "one-light",
];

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
    calendar_day: jiff::civil::Date,
    garden: GardenPreview,
}

impl WelcomeGuide {
    fn new(shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            shell,
            step: 0,
            note_mode: NoteMode::Live,
            calendar_day: jiff::ZonedDateTime::now().date(),
            garden: GardenPreview::demo(),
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

    /// Enter from the dialog: advance, and return whether the dialog should close.
    fn enter(&mut self, cx: &mut Context<Self>) -> bool {
        if self.last() {
            self.mark_seen(cx);
            true
        } else {
            self.step += 1;
            cx.notify();
            false
        }
    }

    fn copy(&self) -> (&'static str, &'static str) {
        match self.step {
            0 => (
                "Notes",
                "Plain Markdown notes in this vault, with Live, Source and Reading.",
            ),
            1 => (
                "Calendar",
                "Events are plain .ics files in calendar/, and each can link to a note.",
            ),
            2 => (
                "Garden",
                "Every note grows a plant: links are leaves and edits are colour.",
            ),
            _ => (
                "Themes",
                "Pick a look for the whole app, or just switch between dark and light. View > Theme has hundreds more.",
            ),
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
            Some(super::format::raised(
                Button::new("welcome-next")
                    .label(if self.last() { "Done" } else { "Next" })
                    .primary()
                    .on_click(cx.listener(|this, _, window, cx| this.next(window, cx))),
                false,
                cx,
            )),
        )
        .into_any_element()
    }

    fn stage_frame(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let border = cx.theme().border;
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        let stage = match self.step {
            0 => self.notes_stage(cx),
            1 => self.calendar_stage(cx),
            2 => self.garden_stage(window, cx),
            _ => self.theme_stage(cx),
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

        let header = div()
            .id("welcome-calendar-header")
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .min_h(rems(scale::BAR))
            .py_1()
            .px_3()
            .bg(theme.background)
            .border_b_1()
            .border_color(border)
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
                let number = if is_today {
                    accent
                } else if in_month {
                    foreground
                } else {
                    muted
                };
                let cell = div()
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
                    .text_color(foreground)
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
                cells.push(cell);
            }
            weeks.push(div().flex().flex_1().min_h_0().children(cells));
        }

        let day_label = calendar_view::day_label(selected, today);
        let has_items = selected == today;
        let items_label = if has_items {
            "14:00 Exam - [ ] Call mom"
        } else {
            "Nothing on this day"
        };
        let detail = format!("{day_label} - {items_label}");
        let item = |marker: &'static str, title: &'static str| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .min_w_0()
                .child(div().flex_none().text_xs().text_color(muted).child(marker))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .text_color(foreground)
                        .child(title),
                )
        };
        let day_items = if has_items {
            div()
                .flex()
                .items_center()
                .gap_3()
                .min_w_0()
                .child(item("14:00", "Exam"))
                .child(item("[ ]", "Call mom"))
                .into_any_element()
        } else {
            div()
                .text_sm()
                .text_color(muted)
                .child(items_label)
                .into_any_element()
        };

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
                    .min_h(rems(scale::ROW))
                    .px_3()
                    .py_1()
                    .border_t_1()
                    .border_color(border)
                    .child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(muted)
                            .child(day_label),
                    )
                    .child(day_items),
            )
            .into_any_element()
    }

    /// Choose a theme here and now: dark or light, a few named looks, or the whole
    /// picker. Each click is the real choice, saved like any other; the guide around
    /// it repaints in the theme as it changes.
    fn theme_stage(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let (border, muted, foreground) = (theme.border, theme.muted_foreground, theme.foreground);
        let (hover, active_fill) = (theme.list_hover, theme.list_active);
        let accent = crate::theme::accent(theme);
        let chosen = crate::theme::active(cx);

        let cell =
            |id: String, label: String, selected: bool, choice: Choice, scheme: Option<Scheme>| {
                div()
                    .id(id)
                    .role(Role::Button)
                    .test_support()
                    .aria_label(label.clone())
                    .aria_selected(selected)
                    .flex()
                    .items_center()
                    .gap_2()
                    .min_w_0()
                    .cursor_pointer()
                    .text_sm()
                    .when(selected, move |cell| {
                        cell.bg(active_fill).text_color(foreground)
                    })
                    .when(!selected, move |cell| {
                        cell.text_color(muted)
                            .hover(move |cell| cell.bg(hover).text_color(foreground))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose(&choice, scheme.as_ref(), cx);
                    }))
            };

        let mode = |dark: bool| {
            let choice = if dark { Choice::Dark } else { Choice::Light };
            let selected = chosen == choice;
            cell(
                format!("welcome-theme-{}", choice.as_str()),
                if dark { "Dark" } else { "Light" }.to_owned(),
                selected,
                choice,
                None,
            )
            .flex_1()
            .justify_center()
            .h_full()
            .child(if dark { "Dark" } else { "Light" })
            .when(selected, move |cell| {
                cell.child(div().size(rems(scale::MARK * 2.0)).bg(accent))
            })
        };
        let modes = div()
            .flex()
            .flex_none()
            .h(rems(scale::BAR))
            .border_b_1()
            .border_color(border)
            .child(mode(true))
            .child(super::format::divider(cx))
            .child(mode(false));

        let chips = FEATURED
            .iter()
            .filter_map(|id| scheme::find_bundled(id))
            .map(|scheme| {
                let choice = Choice::Named(scheme.id.clone());
                let selected = chosen == choice;
                cell(
                    format!("welcome-theme-{}", scheme.id),
                    scheme.name.clone(),
                    selected,
                    choice,
                    None,
                )
                .w_1_2()
                .h(rems(scale::ROW))
                .px_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(scheme.name.clone()),
                )
                .child(swatch_strip(swatch(&scheme), border))
            });
        let chips = div().flex().flex_wrap().flex_1().min_h_0().children(chips);

        let browse = div()
            .id("welcome-theme-browse")
            .role(Role::Button)
            .test_support()
            .aria_label("Browse all themes")
            .flex()
            .items_center()
            .h_full()
            .px_3()
            .border_l_1()
            .border_color(border)
            .text_sm()
            .text_color(muted)
            .cursor_pointer()
            .hover(move |cell| cell.bg(hover).text_color(foreground))
            .on_click(cx.listener(|this, _, window, cx| this.browse_themes(window, cx)))
            .child("Browse all");
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(rems(scale::BAR))
            .border_t_1()
            .border_color(border)
            .child(
                div()
                    .id("welcome-theme-count")
                    .test_support()
                    .aria_label(format!("{} themes", scheme::bundled_count() + 2))
                    .px_3()
                    .text_xs()
                    .text_color(muted)
                    .child(format!(
                        "{} themes, and your own",
                        scheme::bundled_count() + 2
                    )),
            )
            .child(browse);

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(modes)
            .child(chips)
            .child(footer)
            .into_any_element()
    }

    /// Keep a theme the guide offered: it is the real choice, saved like any other.
    fn choose(&mut self, choice: &Choice, scheme: Option<&Scheme>, cx: &mut Context<Self>) {
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, cx| {
                shell.set_theme(choice, scheme, ThemeApply::Save, cx);
            });
        }
        cx.notify();
    }

    /// The guide steps aside for the full picker.
    fn browse_themes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, cx| shell.open_theme_picker(window, cx));
        }
    }

    fn garden_stage(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let rem = f32::from(window.rem_size());
        // The dialog body pads 16px on each side and the stage owns a 1px border.
        let viewport = (
            (rem * scale::DIALOG - 32.0 - 2.0).max(1.0),
            (rem * scale::WELCOME_STAGE - 2.0).max(1.0),
        );
        // shortcut: the first-run preview stays in plain daylight so the guide
        // reads the same at any hour; upgrade if the guide should follow the clock.
        let colors = PlantColors::of(theme, super::daylight::Daylight::off());
        div()
            .size_full()
            .relative()
            .child(self.garden.render(
                rem,
                viewport,
                colors,
                theme.foreground,
                theme.muted_foreground,
            ))
            // The folded Legend as the real Garden docks it: Arrange and Legend, flush
            // in the corner, cut by a full-height hairline.
            .child(
                div()
                    .id("welcome-garden-legend")
                    .test_support()
                    .aria_label("Legend")
                    .absolute()
                    .right_0()
                    .top_0()
                    .flex()
                    .items_stretch()
                    .h(rems(scale::BAR))
                    .bg(theme.popover)
                    .border_l_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .text_xs()
                    .text_color(theme.foreground)
                    .child(legend_cell("Arrange"))
                    .child(super::format::divider(cx))
                    .child(legend_cell("Legend")),
            )
            .into_any_element()
    }
}

/// One cell of the miniature's folded Legend bar.
fn legend_cell(label: &'static str) -> impl IntoElement {
    div().flex().items_center().px(rems(scale::X3)).child(label)
}

impl Render for WelcomeGuide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let (title, copy) = self.copy();
        let copy_label = format!("{title}. {copy}");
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
                    .aria_label(copy_label)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .id("welcome-step-title")
                            .test_support()
                            .aria_label(title)
                            .text_xs()
                            .text_color(muted)
                            .child(title),
                    )
                    .child(
                        div()
                            .line_height(relative(1.45))
                            .text_color(foreground)
                            .child(copy),
                    ),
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
        let guide = cx.new(|cx| WelcomeGuide::new(weak, cx));
        let guide_weak = guide.downgrade();
        let guide_clone = guide.clone();
        let shell_close = cx.entity().downgrade();
        let width = window.rem_size() * scale::DIALOG;
        let top = rems(scale::PANEL_TOP).to_pixels(window.rem_size());
        let first = Cell::new(true);
        window.open_dialog(cx, move |dialog, window, cx| {
            if first.replace(false) {
                let focus = guide_clone.read(cx).focus.clone();
                focus.focus(window, cx);
            }
            let guide_weak = guide_weak.clone();
            let shell_close = shell_close.clone();
            // Read each frame: the guide's own Themes step changes it while it is open.
            let popover = cx.theme().popover;
            dialog
                .w(width)
                .margin_top(top)
                .bg(popover)
                .entrance(DialogEntrance::None)
                .title("Welcome to ksic")
                .close_button(false)
                .child(guide_clone.clone())
                .on_ok(move |_, _, cx| {
                    guide_weak
                        .update(cx, |guide, cx| guide.enter(cx))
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
