//! The right panel: Backlinks, Outline and Events for the note you are in (D-0045).
//!
//! It shows only while a note tab is selected. On a view tab it is hidden, not
//! closed: `layout.right_panel` keeps the choice, so it returns when you do.
//! It also yields to the note when the window is too narrow for both: the note
//! keeps at least half of the content area, so a compact window trades the panel
//! for a readable buffer instead of a sliver.

use super::*;

/// The note keeps at least this share of the content area beside the panel.
const PANEL_NOTE_SHARE: f32 = 0.5;

/// Whether a `content`-rem-wide pane, panel included, leaves the note half.
fn panel_fits_content(content: f32) -> bool {
    content - scale::SIDEBAR >= content * PANEL_NOTE_SHARE
}

/// A heading of the active note: its level, text and byte offset.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct OutlineEntry {
    pub(super) level: usize,
    pub(super) title: String,
    pub(super) offset: usize,
}

/// ATX headings outside fenced code, in document order.
// shortcut: a line scan on every frame the Outline shows, not the Markdown parser;
// setext headings are missed. Upgrade when the outline needs them or a 400 KB note
// makes the frame measurable.
pub(super) fn outline(text: &str) -> Vec<OutlineEntry> {
    let mut entries = Vec::new();
    let mut fenced = false;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fenced = !fenced;
        } else if !fenced {
            let level = trimmed.bytes().take_while(|byte| *byte == b'#').count();
            let rest = &trimmed[level..];
            if (1..=6).contains(&level) && rest.starts_with([' ', '\t']) {
                let title = rest.trim().trim_end_matches('#').trim();
                if !title.is_empty() {
                    entries.push(OutlineEntry {
                        level,
                        title: title.to_owned(),
                        offset,
                    });
                }
            }
        }
        offset += line.len();
    }
    entries
}

impl Shell {
    /// The panel is open and a note is on the surface.
    pub(super) fn panel_visible(&self) -> bool {
        self.layout.right_panel
            && self.vault.is_some()
            && !self.view_selected()
            && self.active_tab().is_some()
    }

    /// The window has room for the note and the panel side by side.
    pub(super) fn panel_fits(&self, window: &Window) -> bool {
        let rem = f32::from(window.rem_size());
        if rem <= 0.0 {
            return false;
        }
        let sidebar = if self.layout.sidebar {
            self.sidebar_width
        } else {
            0.0
        };
        let content = f32::from(window.viewport_size().width) / rem - scale::BAR - sidebar;
        panel_fits_content(content)
    }

    pub(super) fn set_panel_tab(
        &mut self,
        tab: PanelTab,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.panel = tab;
        if tab == PanelTab::Backlinks {
            self.load_panel_backlinks(window, cx);
        }
        if tab == PanelTab::Events {
            self.load_calendar(window, cx);
        }
        cx.notify();
    }

    /// Backlinks need the index; build it first when the app has not yet.
    pub(super) fn load_panel_backlinks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.panel_visible() {
            return;
        }
        if self.index_path.is_none() {
            self.backlinks =
                BacklinkLoad::Error("Links are unavailable: no index path.".to_owned());
            cx.notify();
            return;
        }
        if self.index_ready {
            self.load_backlinks(window, cx);
        } else {
            self.backlinks = BacklinkLoad::Loading;
            self.rescan_index(window, cx);
        }
    }

    /// Upcoming events linked to the note or a folder above it, one row each.
    fn events_panel_body(
        &self,
        cx: &mut Context<Self>,
        note_empty: impl Fn(&'static str, &'static str, &App) -> AnyElement,
    ) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let hover = theme.list_hover;
        let note = self
            .active_tab()
            .map(|note| note.path.clone())
            .unwrap_or_default();
        let data = match &self.calendar_data {
            CalendarLoad::Loading => {
                return centered_message("panel-loading", "Loading events…".to_owned(), muted)
                    .into_any_element();
            }
            CalendarLoad::Error(error) => {
                return sidebar_error("panel-error", error.clone(), cx, |this, window, cx| {
                    this.load_calendar(window, cx);
                });
            }
            CalendarLoad::Loaded(data) => data,
        };
        // A link covers the note when it is the note itself or a folder above it.
        let items = data.next_per_event(jiff::ZonedDateTime::now().datetime(), |item| {
            item.link.as_deref().is_some_and(|link| {
                let link = link.trim_end_matches('/');
                note == link
                    || note
                        .strip_prefix(link)
                        .is_some_and(|rest| rest.starts_with('/'))
            })
        });
        if items.is_empty() {
            return note_empty(
                "No events",
                "Link an event to this note or its folder in the calendar.",
                cx,
            );
        }
        div()
            .id("event-list")
            .test_support()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .map(|area| self.scroll_area(area, "event-list"))
            .children(items.into_iter().enumerate().map(|(index, item)| {
                let label = format!(
                    "{} - {} - {}",
                    crate::calendar_view::day_date(item.start),
                    item.time.as_deref().unwrap_or("all-day"),
                    item.summary
                );
                let (name, uid, date) = (item.name.clone(), item.uid.clone(), item.start);
                div()
                    .id(format!("panel-event-{index}"))
                    .role(Role::ListItem)
                    .aria_label(label.clone())
                    .test_support()
                    .flex_shrink_0()
                    .h(rems(scale::ROW))
                    .flex()
                    .items_center()
                    .px_3()
                    .cursor_pointer()
                    .overflow_hidden()
                    .hover(move |row| row.bg(hover))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_calendar_event(name.clone(), uid.clone(), date, window, cx);
                    }))
                    .child(div().min_w_0().truncate().child(label))
            }))
            .into_any_element()
    }

    /// Put the caret on a heading of the active note and hand it the keys.
    fn jump_to_heading(&mut self, offset: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = self.active_tab_mut() else {
            return;
        };
        let NoteBody::Loaded { editor, .. } = &note.body else {
            return;
        };
        let editor = editor.clone();
        note.reveal_caret = true;
        editor.update(cx, |state, cx| state.set_cursor(offset, cx));
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// The panel element, or None when it is closed, a view tab is selected, or
    /// the window cannot show it beside a readable note.
    pub(super) fn right_panel(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let fits = self.panel_fits(window);
        let note_surface =
            self.vault.is_some() && !self.view_selected() && self.active_tab().is_some();
        let showing = self.panel_visible() && fits;
        let closing =
            self.right_panel_motion.is_some() && !self.layout.right_panel && note_surface && fits;
        if !showing && !closing {
            return None;
        }
        let theme = cx.theme();
        let border = theme.border;
        let muted = theme.muted_foreground;
        let background = theme.sidebar;
        let hover = theme.list_hover;

        let note_empty = |label: &'static str, hint: &'static str, cx: &App| {
            empty_state_hint("panel-empty", label, hint, cx).into_any_element()
        };
        let body = match self.panel {
            PanelTab::Backlinks => match &self.backlinks {
                BacklinkLoad::Loading => {
                    centered_message("panel-loading", "Loading backlinks…".to_owned(), muted)
                        .into_any_element()
                }
                BacklinkLoad::Error(error) => {
                    sidebar_error("panel-error", error.clone(), cx, |this, window, cx| {
                        this.load_backlinks(window, cx);
                    })
                }
                BacklinkLoad::Loaded(paths) if paths.is_empty() => {
                    note_empty("No backlinks", "No other note links here yet.", cx)
                }
                BacklinkLoad::Loaded(paths) => {
                    let mut rows = Vec::with_capacity(paths.len());
                    for (index, path) in paths.iter().enumerate() {
                        rows.push(backlink_row(
                            index,
                            path,
                            false,
                            false,
                            self.layout.show_extensions,
                            cx,
                        ));
                    }
                    div()
                        .id("backlink-list")
                        .test_support()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .map(|area| self.scroll_area(area, "backlink-list"))
                        .children(rows)
                        .into_any_element()
                }
            },
            PanelTab::Events => self.events_panel_body(cx, note_empty),
            PanelTab::Outline => {
                let entries = match self.active_tab().map(|note| &note.body) {
                    Some(NoteBody::Loaded { editor, .. }) => outline(editor.read(cx).text()),
                    _ => Vec::new(),
                };
                if entries.is_empty() {
                    note_empty("No headings", "Start a line with # to add one.", cx)
                } else {
                    div()
                        .id("outline-list")
                        .test_support()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .map(|area| self.scroll_area(area, "outline-list"))
                        .children(entries.into_iter().enumerate().map(|(index, entry)| {
                            let offset = entry.offset;
                            div()
                                .id(format!("outline-{index}"))
                                .role(Role::ListItem)
                                .aria_label(entry.title.clone())
                                .test_support()
                                .flex_shrink_0()
                                .h(rems(scale::ROW))
                                .flex()
                                .items_center()
                                .pl(rems(scale::X3 + scale::X3 * (entry.level - 1) as f32))
                                .pr_3()
                                .cursor_pointer()
                                .overflow_hidden()
                                .hover(move |row| row.bg(hover))
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    this.jump_to_heading(offset, window, cx);
                                }))
                                .child(div().min_w_0().truncate().child(entry.title))
                        }))
                        .into_any_element()
                }
            }
        };

        let tab_bar = div()
            .id("panel-tabs")
            .test_support()
            .flex()
            .items_center()
            .px_1()
            .h(rems(scale::BAR))
            .flex_shrink_0()
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(compact_text_button(
                        "panel-tab-backlinks",
                        "Backlinks",
                        self.panel == PanelTab::Backlinks,
                        cx,
                        |this, window, cx| this.set_panel_tab(PanelTab::Backlinks, window, cx),
                    ))
                    .child(compact_text_button(
                        "panel-tab-outline",
                        "Outline",
                        self.panel == PanelTab::Outline,
                        cx,
                        |this, window, cx| this.set_panel_tab(PanelTab::Outline, window, cx),
                    ))
                    .child(compact_text_button(
                        "panel-tab-events",
                        "Events",
                        self.panel == PanelTab::Events,
                        cx,
                        |this, window, cx| this.set_panel_tab(PanelTab::Events, window, cx),
                    )),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .items_center()
                    .self_stretch()
                    .child(divider(cx))
                    .child(
                        Button::new("panel-close")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Close))
                            .tooltip("Close panel")
                            .accessibility_label("Close panel")
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.toggle_right_panel(window, cx);
                            })),
                    ),
            );

        let content = div()
            .w(rems(scale::SIDEBAR))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(background)
            .child(tab_bar)
            .child(div().flex_1().min_h_0().flex().flex_col().child(body));
        Some(self.panel_surface(
            "right-panel",
            content,
            rems(scale::SIDEBAR),
            true,
            true,
            self.right_panel_motion,
            closing,
            cx,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_yields_before_the_note_drops_below_half() {
        // 800×600: 50 rem less the rail and sidebar leaves 32.5 rem for both.
        assert!(panel_fits_content(32.5));
        // 640×480 with the sidebar open: the note would keep only 7 rem.
        assert!(!panel_fits_content(22.5));
        // 640 with the sidebar hidden: the note keeps 22.5 of 38 rem.
        assert!(panel_fits_content(38.0));
        assert!(!panel_fits_content(0.0));
    }

    #[test]
    fn outline_lists_headings_with_offsets_and_skips_code() {
        let text = "# One\n\ntext\n## Two ##\n```\n# not a heading\n```\n#tag\n###### Six\n####### seven\n";
        let entries = outline(text);
        let seen: Vec<_> = entries
            .iter()
            .map(|e| (e.level, e.title.as_str(), e.offset))
            .collect();
        let two = text.find("## Two").expect("two");
        let six = text.find("###### Six").expect("six");
        assert_eq!(seen, [(1, "One", 0), (2, "Two", two), (6, "Six", six)]);
    }
}
