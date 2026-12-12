//! Row and card builders shared by the sidebar and dashboards.

use super::*;

pub(super) fn task_row(
    index: usize,
    task: &TaskRecord,
    selected: bool,
    details: String,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static + use<> {
    let theme = cx.theme();
    let foreground = if task.status == "todo" {
        theme.sidebar_foreground
    } else {
        theme.muted_foreground
    };
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let details_color = theme.muted_foreground;
    let has_due = task.due.is_some();
    let marker = task_marker(&task.status);
    let title = task.title.clone();
    let mut label = format!("{marker} {title}");
    if !details.is_empty() {
        label.push_str(" - ");
        label.push_str(&details);
    }
    div()
        .id(format!("task-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(label)
        .test_support()
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(scale::ROW))
        .px_3()
        .cursor_pointer()
        .overflow_hidden()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_task(index, window, cx);
        }))
        .context_menu(task_context_menu(index, has_due, cx.entity().downgrade()))
        // The marker is state, not title text: 12px muted, as in the Day list.
        // It toggles in place like the Day list's marker; a row click opens the
        // note.
        .child(
            div()
                .id(format!("task-toggle-{index}"))
                .role(Role::Button)
                .aria_label("Toggle task")
                .test_support()
                .flex_none()
                .cursor_pointer()
                .text_xs()
                .text_color(details_color)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_task(index, window, cx);
                }))
                .child(marker),
        )
        .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
        .when(!details.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    // Enough for a complete ISO due date; the title gives way.
                    .max_w(relative(0.5))
                    .truncate()
                    .text_xs()
                    .text_color(details_color)
                    .child(details),
            )
        })
}

/// The task actions shared by the Tasks view and the calendar Day list, so the
/// same task offers the same menu wherever it is a row.
pub(super) fn task_context_menu(
    index: usize,
    has_due: bool,
    shell: WeakEntity<Shell>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| {
        let open = shell.clone();
        let toggle = shell.clone();
        let due = shell.clone();
        let clear = shell.clone();
        let menu = menu
            .item(
                PopupMenuItem::new("Open note").on_click(move |_, window, cx| {
                    let _ = open.update(cx, |this, cx| this.open_task(index, window, cx));
                }),
            )
            .item(
                PopupMenuItem::new("Toggle task").on_click(move |_, window, cx| {
                    let _ = toggle.update(cx, |this, cx| this.toggle_task(index, window, cx));
                }),
            )
            .separator()
            .item(
                PopupMenuItem::new("Set due date…").on_click(move |_, window, cx| {
                    let _ = due.update(cx, |this, cx| this.open_due_prompt(index, window, cx));
                }),
            );
        if has_due {
            menu.item(
                PopupMenuItem::new("Clear due date").on_click(move |_, window, cx| {
                    let _ = clear.update(cx, |this, cx| this.clear_task_due(index, window, cx));
                }),
            )
        } else {
            menu
        }
    }
}

pub(super) fn task_marker(status: &str) -> &'static str {
    match status {
        "done" => "[x]",
        "cancelled" => "[-]",
        _ => "[ ]",
    }
}

pub(super) fn task_details(task: &TaskRecord, inbox: &str) -> String {
    let mut details = Vec::new();
    if let Some(due) = &task.due {
        details.push(format!("due {due}"));
    }
    if let Some(scheduled) = &task.scheduled {
        details.push(format!("scheduled {scheduled}"));
    }
    if let Some(priority) = &task.priority {
        details.push(priority.clone());
    }
    if let Some(source) = task_source(task, inbox) {
        details.push(source);
    }
    details.join(" - ")
}

/// The one trailing fact a calendar Day list row shows.
///
/// The grouping already names one axis, so the row names the other; a joined
/// detail line would leave the title a few characters at the default width.
pub(super) fn sidebar_task_detail(task: &TaskRecord, show_due: bool, inbox: &str) -> String {
    let date = if show_due {
        task.due.as_deref().or(task.scheduled.as_deref())
    } else {
        None
    };
    date.map(|value| {
        let short = short_date(value);
        // A scheduled date is not a deadline; the abbreviated term keeps the
        // distinction while leaving the title its width.
        if task.due.is_none() {
            format!("sched {short}")
        } else {
            short
        }
    })
    .or_else(|| task.priority.clone())
    .or_else(|| task_source(task, inbox))
    .unwrap_or_default()
}

/// `2026-11-20` as `20 Nov`, the form the calendar's day header uses.
fn short_date(value: &str) -> String {
    value.parse::<jiff::civil::Date>().map_or_else(
        |_| value.to_owned(),
        |date| format!("{} {}", date.day(), date.strftime("%b")),
    )
}

/// The source note's display name, unless it is the vault inbox.
fn task_source(task: &TaskRecord, inbox: &str) -> Option<String> {
    let source = task.path.rsplit('/').next().unwrap_or(&task.path);
    (task.path != inbox).then(|| source.strip_suffix(".md").unwrap_or(source).to_owned())
}

/// Open tasks first, then cancelled and done, each by due date and source order.
pub(super) fn sort_tasks(tasks: &mut [TaskRecord]) {
    tasks.sort_by(|a, b| {
        status_rank(&a.status)
            .cmp(&status_rank(&b.status))
            .then_with(|| match (&a.due, &b.due) {
                (Some(a), Some(b)) => a.cmp(b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| a.path.cmp(&b.path))
            .then_with(|| a.start.cmp(&b.start))
    });
}

pub(super) fn status_rank(status: &str) -> u8 {
    match status {
        "todo" => 0,
        "cancelled" => 1,
        _ => 2,
    }
}

/// One project group in the Tasks view: its header and the task indices it lists, in
/// `sort_tasks` order.
pub(super) struct TaskGroup {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) tasks: Vec<usize>,
}

/// Whether a task belongs under a Tasks view filter on `today`.
///
/// Today, Upcoming, Overdue and No date are open tasks sorted by their due date; Done
/// is every closed task. Due dates come from the index as ISO strings, so comparing
/// them as text is chronological (D-0014).
pub(super) fn task_matches(task: &TaskRecord, filter: TaskFilter, today: &str) -> bool {
    let open = task.status == TaskStatus::Todo.as_str();
    let due = task.due.as_deref();
    match filter {
        TaskFilter::Today => open && due == Some(today),
        TaskFilter::Upcoming => open && due.is_some_and(|due| due > today),
        TaskFilter::Overdue => open && due.is_some_and(|due| due < today),
        TaskFilter::NoDate => open && due.is_none(),
        TaskFilter::Done => !open,
    }
}

/// The date cell of a task row: its due date, else its scheduled date, then the
/// priority mark.
pub(super) fn task_date_text(task: &TaskRecord) -> String {
    let date = task
        .due
        .as_deref()
        .or(task.scheduled.as_deref())
        .map(|value| {
            let short = short_date(value);
            // A scheduled date is not a deadline; the abbreviated term keeps the
            // distinction without a long label.
            if task.due.is_none() {
                format!("sched {short}")
            } else {
                short
            }
        });
    [date, task.priority.clone()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" - ")
}

/// The context cell of a task row: its project, then its note unless that is the
/// vault inbox.
pub(super) fn task_context_text(task: &TaskRecord, project: Option<&str>, inbox: &str) -> String {
    [project.map(str::to_owned), task_source(task, inbox)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" - ")
}

/// One open task due in the Calendar Day list: the marker toggles, the row opens
/// the source note.
pub(super) fn calendar_task_row(
    index: usize,
    task: &TaskRecord,
    show_details: bool,
    inbox: &str,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static + use<> {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let hover_background = theme.list_hover;
    let marker = task_marker(&task.status);
    let title = task.title.clone();
    // The day header already names the date; the row carries the other fact
    // (priority, then source note) so the title keeps its width.
    let details = if show_details {
        sidebar_task_detail(task, false, inbox)
    } else {
        String::new()
    };
    let mut label = format!("{marker} {title}");
    if !details.is_empty() {
        label.push_str(" - ");
        label.push_str(&details);
    }
    div()
        .id(format!("calendar-day-task-{index}"))
        .role(Role::ListItem)
        .aria_label(label)
        .test_support()
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(scale::ROW))
        .px_3()
        .cursor_pointer()
        .overflow_hidden()
        .text_color(foreground)
        .hover(move |row| row.bg(hover_background))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_task(index, window, cx);
        }))
        .context_menu(task_context_menu(
            index,
            task.due.is_some(),
            cx.entity().downgrade(),
        ))
        .child(
            div()
                .id(format!("calendar-day-task-toggle-{index}"))
                .role(Role::Button)
                .aria_label("Toggle task")
                .test_support()
                .flex_none()
                .cursor_pointer()
                .text_xs()
                .text_color(muted)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_task(index, window, cx);
                }))
                .child(marker),
        )
        .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
        .when(!details.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    // The due date is the row's one fact worth keeping whole.
                    .max_w(relative(0.5))
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(details),
            )
        })
}

/// One event in the calendar sidebar's day list, at the shared 24px row height.
pub(super) fn calendar_event_row(
    index: usize,
    item: &crate::calendar_view::CalendarItem,
    day: jiff::civil::Date,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let hover_background = theme.list_hover;
    let label = item.day_text_on(day);
    let name = item.name.clone();
    let uid = item.uid.clone();
    let menu_name = item.name.clone();
    let menu_uid = item.uid.clone();
    let time = if day == item.start {
        item.time.clone().unwrap_or_else(|| "all-day".to_owned())
    } else {
        String::new()
    };
    div()
        .id(format!("calendar-day-event-{index}"))
        .role(Role::ListItem)
        .aria_label(label)
        .test_support()
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(scale::ROW))
        .px_3()
        .cursor_pointer()
        .overflow_hidden()
        .text_color(foreground)
        .hover(move |row| row.bg(hover_background))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.edit_calendar_event(&name, uid.clone(), window, cx);
        }))
        .context_menu({
            let shell = cx.entity().downgrade();
            move |menu, _, _| {
                let shell = shell.clone();
                let name = menu_name.clone();
                let uid = menu_uid.clone();
                menu.item(
                    PopupMenuItem::new("Edit event").on_click(move |_, window, cx| {
                        let _ = shell.update(cx, |this, cx| {
                            this.edit_calendar_event(&name, uid.clone(), window, cx);
                        });
                    }),
                )
            }
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap_2()
                .when(!time.is_empty(), |cell| {
                    cell.child(div().flex_none().text_xs().text_color(muted).child(time))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(item.summary.clone()),
                ),
        )
        .when(!item.categories.is_empty(), |row| {
            row.child(
                div()
                    .id(format!("calendar-day-event-categories-{index}"))
                    .test_support()
                    .aria_label(item.categories.join(", "))
                    .flex_none()
                    .max_w(relative(0.25))
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(item.categories.join(", ")),
            )
        })
        .when_some(item.link.clone(), |row, link| {
            let label = crate::calendar_view::link_label(&link);
            row.child(
                Button::new(format!("calendar-day-event-link-{index}"))
                    .flex_none()
                    .small()
                    .ghost()
                    .icon(Icon::default().path("icons/external-link.svg"))
                    .accessibility_label(format!("Open {link}"))
                    .tooltip(format!("Open {label}"))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_event_link(&link, window, cx);
                    })),
            )
        })
}

pub(super) fn backlink_row(
    index: usize,
    path: &str,
    selected: bool,
    show_parent: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    // A backlink scans like a note row: its name leads, the folder it came from
    // is the muted trailing fact. The aria label keeps the full path.
    let name = display_name(path.rsplit('/').next().unwrap_or(path)).to_owned();
    let parent = if show_parent {
        path.rsplit_once('/')
            .map(|(parent, _)| parent)
            .filter(|parent| !parent.is_empty())
            .map(str::to_owned)
    } else {
        None
    };
    // Resolve the captured path, not the row index: a refresh can renumber the
    // backlink list between this frame and a click.
    let target = path.to_owned();
    div()
        .id(format!("backlink-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(path.to_owned())
        .test_support()
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(scale::ROW))
        .px_3()
        .cursor_pointer()
        .overflow_hidden()
        .text_sm()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click({
            let target = target.clone();
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.open_vault_note(&target, window, cx);
            })
        })
        .context_menu({
            let shell = cx.entity().downgrade();
            move |menu, _, _| {
                let open = shell.clone();
                let new_tab = shell.clone();
                let open_target = target.clone();
                let new_tab_target = target.clone();
                menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
                    let _ = open.update(cx, |this, cx| {
                        this.open_vault_note(&open_target, window, cx);
                    });
                }))
                .item(
                    PopupMenuItem::new("Open in new tab").on_click(move |_, window, cx| {
                        let _ = new_tab.update(cx, |this, cx| {
                            this.open_note(new_tab_target.clone(), OpenMode::NewTab, window, cx);
                        });
                    }),
                )
            }
        })
        .child(div().flex_1().min_w_0().truncate().child(name))
        .when_some(parent, |row, parent| {
            row.child(
                div()
                    .flex_none()
                    .max_w(relative(0.5))
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(parent),
            )
        })
}
