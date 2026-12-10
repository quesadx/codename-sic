//! Row and card builders shared by the sidebar and dashboards.

use super::*;

pub(super) fn task_row(
    index: usize,
    task: &TaskRecord,
    selected: bool,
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
    let details = task_details(task);
    let has_due = task.due.is_some();
    let title = format!("{} {}", task_marker(&task.status), task.title);
    let mut label = title.clone();
    if !details.is_empty() {
        label.push_str(" · ");
        label.push_str(&details);
    }
    div()
        .id(format!("task-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(label)
        .test_support()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(1.625))
        .px_3()
        .cursor_pointer()
        .overflow_hidden()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_task(index, window, cx);
        }))
        .context_menu({
            let shell = cx.entity().downgrade();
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
                            let _ =
                                toggle.update(cx, |this, cx| this.toggle_task(index, window, cx));
                        }),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Set due date…").on_click(move |_, window, cx| {
                            let _ =
                                due.update(cx, |this, cx| this.open_due_prompt(index, window, cx));
                        }),
                    );
                if has_due {
                    menu.item(PopupMenuItem::new("Clear due date").on_click(
                        move |_, window, cx| {
                            let _ =
                                clear.update(cx, |this, cx| this.clear_task_due(index, window, cx));
                        },
                    ))
                } else {
                    menu
                }
            }
        })
        .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
        .when(!details.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    .max_w(rems(11.5))
                    .truncate()
                    .text_xs()
                    .text_color(details_color)
                    .child(details),
            )
        })
}

pub(super) fn task_marker(status: &str) -> &'static str {
    match status {
        "done" => "[x]",
        "cancelled" => "[-]",
        _ => "[ ]",
    }
}

pub(super) fn task_details(task: &TaskRecord) -> String {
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
    let source = task.path.rsplit('/').next().unwrap_or(&task.path);
    if source != "Inbox.md" {
        details.push(source.strip_suffix(".md").unwrap_or(source).to_owned());
    }
    details.join(" · ")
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

/// One group in the Tasks pane: a project or a due-date bucket, plus the task
/// indices it shows in `sort_tasks` order.
pub(super) struct TaskGroup {
    pub(super) id: String,
    pub(super) label: String,
    /// Open tasks in the group, for the project header's count.
    pub(super) open: usize,
    pub(super) tasks: Vec<usize>,
}

/// Open tasks grouped for By due. The input must be in `sort_tasks` order.
///
/// Due dates come from the index as ISO strings, so lexicographic comparison is
/// chronological (D-0014). Closed tasks are never part of By due.
pub(super) fn due_groups(tasks: &[TaskRecord], today: jiff::civil::Date) -> Vec<TaskGroup> {
    let tomorrow = today.tomorrow().unwrap_or(today).to_string();
    let today = today.to_string();
    let mut groups: Vec<TaskGroup> = Vec::new();
    for (index, task) in tasks.iter().enumerate() {
        if task.status != TaskStatus::Todo.as_str() {
            continue;
        }
        let (id, label) = match task.due.as_deref() {
            None => ("no-due".to_owned(), "No due date".to_owned()),
            Some(due) if due < today.as_str() => ("overdue".to_owned(), "Overdue".to_owned()),
            Some(due) if due == today => ("today".to_owned(), "Today".to_owned()),
            Some(due) if due == tomorrow => ("tomorrow".to_owned(), "Tomorrow".to_owned()),
            Some(due) => (due.to_owned(), due.to_owned()),
        };
        match groups.last_mut() {
            Some(group) if group.id == id => group.tasks.push(index),
            _ => groups.push(TaskGroup {
                id,
                label,
                open: 0,
                tasks: vec![index],
            }),
        }
    }
    for group in &mut groups {
        group.open = group.tasks.len();
    }
    groups
}

/// Branch, change counts and ahead/behind in one dashboard line.
pub(super) fn repo_summary(snapshot: &RepoSnapshot) -> String {
    let mut parts = Vec::new();
    match (&snapshot.branch, &snapshot.head) {
        (Some(branch), _) => parts.push(branch.clone()),
        (None, Some(head)) => parts.push(format!("detached {head}")),
        (None, None) => parts.push("no commits".to_owned()),
    }
    let counts = [
        (snapshot.staged, "staged"),
        (snapshot.unstaged, "unstaged"),
        (snapshot.untracked, "untracked"),
        (snapshot.conflicted, "conflicted"),
    ];
    let mut changes = Vec::new();
    for (count, label) in counts {
        if count > 0 {
            changes.push(format!("{count} {label}"));
        }
    }
    if changes.is_empty() {
        parts.push("clean".to_owned());
    } else {
        parts.extend(changes);
    }
    if snapshot.ahead > 0 {
        parts.push(format!("↑{}", snapshot.ahead));
    }
    if snapshot.behind > 0 {
        parts.push(format!("↓{}", snapshot.behind));
    }
    parts.join(" · ")
}

/// One open task due in the Calendar Day list: the marker toggles, the row opens
/// the source note.
pub(super) fn calendar_task_row(
    index: usize,
    task: &TaskRecord,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static + use<> {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let hover_background = theme.list_hover;
    let marker = task_marker(&task.status);
    let title = task.title.clone();
    let details = task_details(task);
    let mut label = format!("{marker} {title}");
    if !details.is_empty() {
        label.push_str(" · ");
        label.push_str(&details);
    }
    div()
        .id(format!("calendar-day-task-{index}"))
        .role(Role::ListItem)
        .aria_label(label)
        .test_support()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap_2()
        .h(rems(1.625))
        .px_3()
        .cursor_pointer()
        .overflow_hidden()
        .text_color(foreground)
        .hover(move |row| row.bg(hover_background))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_task(index, window, cx);
        }))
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
                    .max_w(rems(11.5))
                    .truncate()
                    .text_xs()
                    .text_color(muted)
                    .child(details),
            )
        })
}

/// One event in the calendar sidebar's day list, at the shared 26px row height.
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
        .flex()
        .items_center()
        .gap_2()
        .h(rems(1.625))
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
                .flex_none()
                .w(rems(3.25))
                .truncate()
                .text_xs()
                .text_color(muted)
                .child(time),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .child(item.summary.clone()),
        )
        .when_some(item.link.clone(), |row, link| {
            let label = crate::calendar_view::link_label(&link);
            row.child(
                div()
                    .id(format!("calendar-day-event-link-{index}"))
                    .role(Role::Button)
                    .aria_label(format!("Open {link}"))
                    .test_support()
                    .flex_none()
                    .max_w(rems(8.))
                    .truncate()
                    .cursor_pointer()
                    .text_xs()
                    .text_color(muted)
                    .hover(move |chip| chip.text_color(foreground))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.open_event_link(&link, window, cx);
                    }))
                    .child(label),
            )
        })
}

pub(super) fn backlink_row(
    index: usize,
    path: &str,
    selected: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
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
        .flex()
        .items_center()
        .h(rems(1.625))
        .px_3()
        .cursor_pointer()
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
        .child(div().flex_1().min_w_0().truncate().child(path.to_owned()))
}
