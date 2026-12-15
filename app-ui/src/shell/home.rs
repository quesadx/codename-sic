//! The Home tab (D-0045): what now? Today, the Inbox triage card, recent projects,
//! recent notes and a quiet link to the Garden. No pinning: recency is enough.

use super::*;

/// Rows each Home section lists before pointing at the full view.
const HOME_ROWS: usize = 8;
/// Recent projects Home lists.
const HOME_PROJECTS: usize = 4;

/// The `limit` most recently edited notes, newest first.
// shortcut: one stat per note on each Home entry, off the UI thread; upgrade to the
// index's mtimes when a very large vault makes the read noticeable.
fn recent_notes(root: &Path, notes: &[String], limit: usize) -> Vec<String> {
    let mut stamped: Vec<_> = notes
        .iter()
        .filter_map(|path| {
            let modified = app_core::fs::metadata(root.join(path))
                .ok()?
                .modified()
                .ok()?;
            Some((modified, path))
        })
        .collect();
    stamped.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    stamped
        .into_iter()
        .take(limit)
        .map(|(_, path)| path.clone())
        .collect()
}

impl Shell {
    /// Open or return to the Home tab and refresh what it shows.
    pub(super) fn show_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }
        if self.vault.is_none() {
            return;
        }
        self.open_home_tab();
        self.task_message = None;
        window.focus(&self.focus, cx);
        // Tasks and projects come from one pass; the calendar and the recent notes
        // have their own reads.
        self.load_projects(window, cx);
        self.load_calendar(window, cx);
        self.load_recent_notes(window, cx);
        cx.notify();
    }

    fn load_recent_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((root, notes)) = self
            .vault
            .as_ref()
            .map(|view| (view.vault.root().to_path_buf(), view.notes.clone()))
        else {
            return;
        };
        self.home_load_id = self.home_load_id.wrapping_add(1);
        let load_id = self.home_load_id;
        cx.spawn_in(window, async move |this, cx| {
            let recent = cx
                .background_spawn(async move { recent_notes(&root, &notes, HOME_ROWS) })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| {
                if shell.home_load_id == load_id {
                    shell.home_recent = recent;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Open undated tasks from the vault inbox: the triage queue.
    fn inbox_tasks(&self) -> Vec<usize> {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return Vec::new();
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| {
                task.status == TaskStatus::Todo.as_str()
                    && task_day(task).is_none()
                    && task.path == self.inbox
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// Open tasks due today or earlier.
    fn today_tasks(&self, today: &str) -> Vec<usize> {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return Vec::new();
        };
        tasks
            .iter()
            .enumerate()
            .filter(|(_, task)| {
                task.status == TaskStatus::Todo.as_str()
                    && task_day(task).is_some_and(|due| due <= today)
            })
            .map(|(index, _)| index)
            .collect()
    }

    /// A section: a muted heading with its count, then its rows.
    fn home_section(
        id: &'static str,
        title: &'static str,
        count: String,
        rows: Vec<AnyElement>,
        muted: Hsla,
    ) -> AnyElement {
        div()
            .id(id)
            .test_support()
            .aria_label(format!("{title} - {count}"))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .text_color(muted)
                    .child(div().child(title))
                    .child(div().child(count)),
            )
            .children(rows)
            .into_any_element()
    }

    /// "n more in Tasks": the quiet end of a capped list.
    fn home_more(
        id: &'static str,
        text: String,
        muted: Hsla,
        hover: Hsla,
        cx: &mut Context<Self>,
        open: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    ) -> AnyElement {
        div()
            .id(id)
            .role(Role::Button)
            .test_support()
            .aria_label(text.clone())
            .h(rems(scale::ROW))
            .flex()
            .items_center()
            .px_3()
            .text_xs()
            .text_color(muted)
            .cursor_pointer()
            .hover(move |row| row.bg(hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                open(this, window, cx);
            }))
            .child(text)
            .into_any_element()
    }

    /// A plain row: a title and a muted detail, one click.
    fn home_link_row(
        id: String,
        title: String,
        detail: String,
        hover: Hsla,
        muted: Hsla,
        open: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .id(id)
            .role(Role::ListItem)
            .aria_label(title.clone())
            .test_support()
            .h(rems(scale::ROW))
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .cursor_pointer()
            .overflow_hidden()
            .hover(move |row| row.bg(hover))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| open(this, window, cx)))
            .child(div().flex_1().min_w_0().truncate().child(title))
            .when(!detail.is_empty(), |row| {
                row.child(
                    div()
                        .flex_none()
                        .max_w(relative(0.5))
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(detail),
                )
            })
            .into_any_element()
    }

    /// An event today as a shared item row: the time is the marker; the row opens the
    /// Calendar on today, where the event is edited.
    fn home_event_row(
        &self,
        position: usize,
        item: &crate::calendar_view::CalendarItem,
        today: jiff::civil::Date,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = item.day_text_on(today);
        let marker = if today == item.start {
            item.time.clone().unwrap_or_default()
        } else {
            String::new()
        };
        let title = text
            .strip_prefix(&format!("{marker} "))
            .filter(|_| !marker.is_empty())
            .unwrap_or(&text)
            .to_owned();
        let context = item.categories.join(", ");
        let meta = item_row_meta(&context, "");
        let spec = ItemRow {
            id: format!("home-event-{position}"),
            marker_id: format!("home-event-time-{position}"),
            marker,
            toggles: false,
            trailing: None,
            stacked: item_row_stacked(&title, &meta, width),
            title,
            context,
            date: String::new(),
            closed: false,
            selected: false,
        };
        let open = |this: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
            this.show_calendar(window, cx);
            this.select_calendar_day(jiff::ZonedDateTime::now().date(), cx);
        };
        let shell = cx.entity().downgrade();
        let actions = ItemRowActions {
            open: cx.listener(move |this, _: &ClickEvent, window, cx| open(this, window, cx)),
            marker: |_: &ClickEvent, _: &mut Window, _: &mut App| {},
            menu: move |menu: PopupMenu, _: &mut Window, _: &mut Context<PopupMenu>| {
                let shell = shell.clone();
                menu.item(
                    PopupMenuItem::new("Open in calendar").on_click(move |_, window, cx| {
                        let _ = shell.update(cx, |this, cx| {
                            this.show_calendar(window, cx);
                            this.select_calendar_day(jiff::ZonedDateTime::now().date(), cx);
                        });
                    }),
                )
            },
        };
        item_row(spec, actions, cx).into_any_element()
    }

    /// The Home tab body: one scrolling column on the readable measure.
    pub(super) fn home_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let hover = theme.list_hover;
        let today_date = jiff::ZonedDateTime::now().date();
        let today = today_date.to_string();
        let width = self.main_measure(window).min(scale::NOTE_MEASURE);
        let mut column = div()
            .id("home-column")
            .test_support()
            .w_full()
            .max_w(rems(scale::NOTE_MEASURE))
            .mx_auto()
            // Rows pad their text by X3 for the hover fill; take it back here so
            // Home's text lines up with a note's.
            .px(rems(scale::NOTE_PAD - scale::X3))
            .py_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("home-title")
                    .test_support()
                    .aria_label(today_date.strftime("%A %-d %B").to_string())
                    .px_3()
                    .child(today_date.strftime("%A %-d %B").to_string()),
            );

        // Today: events first, then tasks due today or overdue.
        let events: Vec<&crate::calendar_view::CalendarItem> = match &self.calendar_data {
            CalendarLoad::Loaded(data) => data.events_on(today_date).collect(),
            _ => Vec::new(),
        };
        let due = self.today_tasks(&today);
        let mut rows: Vec<AnyElement> = Vec::new();
        for (position, item) in events.iter().take(HOME_ROWS).enumerate() {
            rows.push(self.home_event_row(position, item, today_date, width, cx));
        }
        let room = HOME_ROWS.saturating_sub(rows.len());
        let shown_tasks = due.len().min(room);
        for &index in due.iter().take(shown_tasks) {
            let stacked = self.task_row_stacked(index, width);
            rows.push(self.task_item_row(index, stacked, cx));
        }
        let total = events.len() + due.len();
        // Each "more" link counts its own kind and opens the surface that lists it.
        if due.len() > shown_tasks {
            rows.push(Self::home_more(
                "home-today-more",
                format!("{} more in Tasks", due.len() - shown_tasks),
                muted,
                hover,
                cx,
                |this, window, cx| {
                    this.show_tasks(window, cx);
                    this.set_task_filter(TaskFilter::Today, cx);
                },
            ));
        }
        if events.len() > HOME_ROWS {
            rows.push(Self::home_more(
                "home-events-more",
                format!("{} more events", events.len() - HOME_ROWS),
                muted,
                hover,
                cx,
                |this, window, cx| {
                    this.show_calendar(window, cx);
                    this.select_calendar_day(jiff::ZonedDateTime::now().date(), cx);
                },
            ));
        }
        if let (true, TaskList::Error(error)) = (rows.is_empty(), &self.tasks) {
            rows.push(sidebar_error(
                "home-today-error",
                error.clone(),
                cx,
                |this, window, cx| this.load_tasks(window, cx),
            ));
        } else if rows.is_empty() {
            let label = match &self.tasks {
                TaskList::Loading => "Loading tasks…".to_owned(),
                _ => "Nothing due today".to_owned(),
            };
            rows.push(
                div()
                    .id("home-today-empty")
                    .test_support()
                    .aria_label(label.clone())
                    .px_3()
                    .py_1()
                    .text_sm()
                    .text_color(muted)
                    .child(label)
                    .into_any_element(),
            );
        }
        let count = if total == 0 {
            String::new()
        } else {
            count_label(total, "item")
        };
        column = column.child(Self::home_section(
            "home-today",
            "Today",
            count,
            rows,
            muted,
        ));

        // Inbox: the triage queue, with a date button on each row.
        let inbox = self.inbox_tasks();
        if !inbox.is_empty() {
            let mut rows: Vec<AnyElement> = Vec::new();
            for &index in inbox.iter().take(HOME_ROWS) {
                let date = Button::new(format!("inbox-date-{index}"))
                    .flex_none()
                    .small()
                    .ghost()
                    .icon(Icon::default().path("icons/calendar.svg"))
                    .accessibility_label("Set due date")
                    .tooltip("Set due date")
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_due_prompt(index, window, cx);
                    }))
                    .into_any_element();
                let stacked = self.task_row_stacked(index, width - scale::X8);
                rows.push(self.task_item_row_with(index, stacked, Some(date), cx));
            }
            if inbox.len() > HOME_ROWS {
                rows.push(Self::home_more(
                    "home-inbox-more",
                    format!("{} more in Inbox", inbox.len() - HOME_ROWS),
                    muted,
                    hover,
                    cx,
                    |this, window, cx| {
                        let inbox = this.inbox.clone();
                        this.open_vault_note(&inbox, window, cx);
                    },
                ));
            }
            column = column.child(Self::home_section(
                "home-inbox",
                "Inbox",
                count_label(inbox.len(), "task"),
                rows,
                muted,
            ));
        }

        // Recent projects, most recently touched first.
        if let ProjectState::Loaded(projects) = &self.projects {
            let mut rows = Vec::new();
            for &slot in self
                .visible_projects(None)
                .iter()
                .filter(|&&slot| projects.get(slot).is_some_and(|project| !project.missing))
                .take(HOME_PROJECTS)
            {
                let Some(project) = projects.get(slot) else {
                    continue;
                };
                let folder = project.folder.clone();
                rows.push(Self::home_link_row(
                    format!("home-project-{}", rows.len()),
                    project.title.clone(),
                    project.folder.clone(),
                    hover,
                    muted,
                    move |this, window, cx| this.open_project_folder(&folder, window, cx),
                    cx,
                ));
            }
            if !rows.is_empty() {
                column = column.child(Self::home_section(
                    "home-projects",
                    "Recent projects",
                    String::new(),
                    rows,
                    muted,
                ));
            }
        }

        // Recent notes.
        if !self.home_recent.is_empty() {
            let rows = self
                .home_recent
                .iter()
                .enumerate()
                .map(|(index, path)| {
                    let target = path.clone();
                    let parent = path
                        .rsplit_once('/')
                        .map(|(parent, _)| parent.to_owned())
                        .unwrap_or_default();
                    Self::home_link_row(
                        format!("home-note-{index}"),
                        display_name(path.rsplit('/').next().unwrap_or(path)).to_owned(),
                        parent,
                        hover,
                        muted,
                        move |this, window, cx| {
                            this.open_vault_note(&target, window, cx);
                        },
                        cx,
                    )
                })
                .collect();
            column = column.child(Self::home_section(
                "home-notes",
                "Recent notes",
                String::new(),
                rows,
                muted,
            ));
        }

        // A vault with no notes has nothing to list: carry the next step, as the
        // other empty panes do.
        if self
            .vault
            .as_ref()
            .is_some_and(|view| view.notes.is_empty())
        {
            column = column.child(
                div()
                    .id("home-new-note")
                    .role(Role::Button)
                    .test_support()
                    .aria_label("New note")
                    .h(rems(scale::ROW))
                    .flex()
                    .items_center()
                    .px_3()
                    .cursor_pointer()
                    .hover(move |link| link.bg(hover))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_entry_prompt(PaletteMode::NewNote, None, None, window, cx);
                    }))
                    .child("New note"),
            );
        }

        if let Some(message) = self.task_message.clone() {
            column = column.child(
                div()
                    .id("home-message")
                    .test_support()
                    .aria_label(message.clone())
                    .px_3()
                    .text_xs()
                    .text_color(danger)
                    .child(message),
            );
        }

        // The Garden's one entry besides the palette.
        column = column.child(
            div()
                .id("home-garden")
                .role(Role::Button)
                .test_support()
                .aria_label("Open garden")
                .h(rems(scale::ROW))
                .flex()
                .items_center()
                .px_3()
                .text_xs()
                .text_color(muted)
                .cursor_pointer()
                .hover(move |link| link.bg(hover))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.show_garden(window, cx);
                }))
                .child("Open garden"),
        );

        div()
            .id("home")
            .test_support()
            .flex_1()
            .min_h_0()
            .map(|area| self.scroll_area(area, "home"))
            .child(column)
            .into_any_element()
    }

    /// Whether a task row's metadata no longer fits beside its title on `width` rems.
    fn task_row_stacked(&self, index: usize, width: f32) -> bool {
        let TaskList::Loaded(tasks) = &self.tasks else {
            return false;
        };
        let Some(task) = tasks.get(index) else {
            return false;
        };
        let date = task_date_text(task, &today());
        let meta = item_row_meta(
            &task_context_text(task, self.task_project_title(index), &self.inbox),
            &date,
        );
        item_row_stacked(&task.title, &meta, width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_notes_are_newest_first_and_capped() {
        let dir = tempfile::tempdir().expect("dir");
        let now = std::time::SystemTime::now();
        let notes: Vec<String> = ["a.md", "b.md", "c.md", "gone.md"]
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        for (name, age) in [("a.md", 30), ("b.md", 10), ("c.md", 20)] {
            let file = app_core::fs::File::create(dir.path().join(name)).expect("file");
            file.set_modified(now - std::time::Duration::from_secs(age))
                .expect("mtime");
        }
        // A path the index still lists but the disk no longer has is skipped.
        assert_eq!(recent_notes(dir.path(), &notes, 2), ["b.md", "c.md"]);
        assert_eq!(
            recent_notes(dir.path(), &notes, 10),
            ["b.md", "c.md", "a.md"]
        );
    }
}
