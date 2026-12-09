//! Row and card builders shared by the sidebar and dashboards.

use super::*;

/// Replace the given checkbox state bytes with `x`.
///
/// Returns `None` if any position is out of bounds, not a checkbox space, or would
/// split a character; callers then leave the note untouched.
pub(super) fn apply_task_completions(text: &str, positions: &[usize]) -> Option<String> {
    let mut result = String::with_capacity(text.len());
    let mut last = 0;
    for &position in positions {
        if position < last || position >= text.len() {
            return None;
        }
        if text.get(position..position + 1)? != " " {
            return None;
        }
        result.push_str(text.get(last..position)?);
        result.push('x');
        last = position + 1;
    }
    result.push_str(text.get(last..)?);
    Some(result)
}

pub(super) fn task_row(
    index: usize,
    task: &TaskRecord,
    selected: bool,
    follow_ups: &FollowUpLoad,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = if task.status == "todo" {
        theme.sidebar_foreground
    } else {
        theme.muted_foreground
    };
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let details_color = theme.muted_foreground;
    let details = task_details(task, follow_ups);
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
                menu.item(
                    PopupMenuItem::new("Open note").on_click(move |_, window, cx| {
                        let _ = open.update(cx, |this, cx| this.open_task(index, window, cx));
                    }),
                )
                .item(
                    PopupMenuItem::new("Toggle task").on_click(move |_, window, cx| {
                        let _ = toggle.update(cx, |this, cx| this.toggle_task(index, window, cx));
                    }),
                )
            }
        })
        .child(div().flex_1().min_w_0().truncate().text_sm().child(title))
        .when(!details.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    .max_w(rems(6.875))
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

pub(super) fn task_details(task: &TaskRecord, follow_ups: &FollowUpLoad) -> String {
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
    if let Some(project) = &task.project {
        details.push(format!("project {project}"));
    }
    if let Some(repo) = &task.repo {
        details.push(format!("repo {repo}"));
    }
    if let Some(follow_up) = &task.follow_up {
        details.push(format!("follow-up {follow_up}"));
    }
    if let Some(state) = follow_ups.state(task.follow_up.as_deref()) {
        details.push(state);
    }
    details.join(" · ")
}

pub(super) fn task_label(task: &TaskRecord, follow_ups: &FollowUpLoad) -> String {
    let details = task_details(task, follow_ups);
    let mut label = format!("{} {}", task_marker(&task.status), task.title);
    if !details.is_empty() {
        label.push_str(" · ");
        label.push_str(&details);
    }
    label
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

/// Open tasks grouped for the agenda. The input must be in `sort_tasks` order.
///
/// Due dates come from the index as ISO strings, so lexicographic comparison is
/// chronological (D-0014). Closed tasks are never part of the agenda.
pub(super) struct AgendaGroup {
    pub(super) id: String,
    pub(super) label: String,
    pub(super) tasks: Vec<usize>,
}

pub(super) fn agenda_groups(tasks: &[TaskRecord], today: jiff::civil::Date) -> Vec<AgendaGroup> {
    let tomorrow = today.tomorrow().unwrap_or(today).to_string();
    let today = today.to_string();
    let mut groups: Vec<AgendaGroup> = Vec::new();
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
            _ => groups.push(AgendaGroup {
                id,
                label,
                tasks: vec![index],
            }),
        }
    }
    groups
}

/// Projects sort active first, then paused, done and unknown, each by title.
pub(super) fn sort_projects(projects: &mut [ProjectRecord]) {
    projects.sort_by(|a, b| {
        project_status_rank(&a.project.status)
            .cmp(&project_status_rank(&b.project.status))
            .then_with(|| {
                a.project
                    .title
                    .to_lowercase()
                    .cmp(&b.project.title.to_lowercase())
            })
            .then_with(|| a.path.cmp(&b.path))
    });
}

pub(super) fn project_status_rank(status: &str) -> u8 {
    match status {
        "active" => 0,
        "paused" => 1,
        "done" => 2,
        _ => 3,
    }
}

/// A task belongs to a project when its `project:` metadata matches the title or
/// the project note's file stem.
pub(super) fn task_belongs(task: &TaskRecord, record: &ProjectRecord) -> bool {
    let Some(name) = task.project.as_deref().map(str::trim) else {
        return false;
    };
    name.eq_ignore_ascii_case(record.project.title.trim())
        || Path::new(&record.path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .is_some_and(|stem| name.eq_ignore_ascii_case(stem))
}

pub(super) fn project_card(
    index: usize,
    task: &TaskRecord,
    selected: bool,
    follow_ups: &FollowUpLoad,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = if task.status == "todo" {
        theme.sidebar_foreground
    } else {
        theme.muted_foreground
    };
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let mut details = Vec::new();
    if let Some(due) = &task.due {
        details.push(format!("due {due}"));
    }
    if let Some(priority) = &task.priority {
        details.push(priority.clone());
    }
    if let Some(state) = follow_ups.state(task.follow_up.as_deref()) {
        details.push(state);
    }
    let details = details.join(" · ");
    div()
        .id(format!("project-card-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(task_label(task, follow_ups))
        .test_support()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .cursor_pointer()
        .text_color(foreground)
        .when(selected, |card| card.bg(selected_background))
        .when(!selected, |card| {
            card.hover(|card| card.bg(hover_background))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_task(index, window, cx);
        }))
        .context_menu({
            let shell = cx.entity().downgrade();
            move |menu, _, _| {
                let open = shell.clone();
                let toggle = shell.clone();
                menu.item(
                    PopupMenuItem::new("Open note").on_click(move |_, window, cx| {
                        let _ = open.update(cx, |this, cx| this.open_task(index, window, cx));
                    }),
                )
                .item(
                    PopupMenuItem::new("Toggle task").on_click(move |_, window, cx| {
                        let _ = toggle.update(cx, |this, cx| this.toggle_task(index, window, cx));
                    }),
                )
            }
        })
        .child(
            div()
                .text_sm()
                .child(format!("{} {}", task_marker(&task.status), task.title)),
        )
        .when(!details.is_empty(), |card| {
            card.child(div().text_xs().text_color(muted).child(details))
        })
}

/// The three months a timeline window shows, starting at the anchor month.
pub(super) fn timeline_months(anchor: jiff::civil::Date) -> Vec<jiff::civil::Date> {
    let mut months = Vec::with_capacity(3);
    let mut month = anchor.first_of_month();
    for _ in 0..3 {
        months.push(month);
        month = month
            .checked_add(jiff::Span::new().months(1))
            .unwrap_or(month);
    }
    months
}

/// Milestones with a due date, by date then source order.
pub(super) fn dated_milestone_indices(project: &Project) -> Vec<usize> {
    let mut indices: Vec<usize> = project
        .milestones
        .iter()
        .enumerate()
        .filter(|(_, milestone)| milestone.due.is_some())
        .map(|(index, _)| index)
        .collect();
    indices.sort_by_key(|&index| (project.milestones[index].due, index));
    indices
}

/// First month to show: the earliest milestone's month, else the current month.
pub(super) fn milestone_anchor(project: &Project) -> jiff::civil::Date {
    project
        .milestones
        .iter()
        .filter_map(|milestone| milestone.due)
        .min()
        .map(jiff::civil::Date::first_of_month)
        .unwrap_or_else(|| jiff::ZonedDateTime::now().date().first_of_month())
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

pub(super) fn project_row(
    index: usize,
    record: &ProjectRecord,
    selected: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let project = &record.project;
    // The dashboard already lists the owners; status is the one fact worth the
    // row's trailing space without squeezing the title.
    let detail = project.status.clone();
    let label = format!("{} · {detail}", project.title);
    div()
        .id(format!("project-{index}"))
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
            this.open_project(index, window, cx);
        }))
        .context_menu({
            let shell = cx.entity().downgrade();
            move |menu, _, _| {
                let open = shell.clone();
                menu.item(
                    PopupMenuItem::new("Open project").on_click(move |_, window, cx| {
                        let _ = open.update(cx, |this, cx| this.open_project(index, window, cx));
                    }),
                )
            }
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_sm()
                .child(project.title.clone()),
        )
        .child(div().flex_none().text_xs().text_color(muted).child(detail))
}

/// One event in the calendar sidebar's day list, at the shared 26px row height.
pub(super) fn calendar_event_row(
    index: usize,
    item: &crate::calendar_view::CalendarItem,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let hover_background = theme.list_hover;
    let label = calendar_view::item_text(item);
    let name = item.name.clone();
    let uid = item.uid.clone();
    let menu_name = item.name.clone();
    let menu_uid = item.uid.clone();
    let time = item.time.clone().unwrap_or_else(|| "all-day".to_owned());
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
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.open_backlink(index, window, cx);
        }))
        .context_menu({
            let shell = cx.entity().downgrade();
            let target = path.to_owned();
            move |menu, _, _| {
                let open = shell.clone();
                let new_tab = shell.clone();
                let target_new = target.clone();
                menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
                    let _ = open.update(cx, |this, cx| this.open_backlink(index, window, cx));
                }))
                .item(
                    PopupMenuItem::new("Open in new tab").on_click(move |_, window, cx| {
                        let _ = new_tab.update(cx, |this, cx| {
                            this.open_note(target_new.clone(), OpenMode::NewTab, window, cx);
                        });
                    }),
                )
            }
        })
        .child(div().flex_1().min_w_0().truncate().child(path.to_owned()))
}

pub(super) fn note_row(
    index: usize,
    path: &str,
    selected: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let (dir, name) = match path.rsplit_once('/') {
        Some((dir, name)) => (Some(dir), name),
        None => (None, path),
    };
    div()
        .id(format!("note-{index}"))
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
        .overflow_hidden()
        .text_sm()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .when(!selected, |row| row.hover(|row| row.bg(hover_background)))
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            if event.modifiers().secondary(cx) {
                if let Some(path) = this
                    .vault
                    .as_ref()
                    .and_then(|vault| vault.notes.get(index).cloned())
                {
                    this.open_note(path, OpenMode::NewTab, window, cx);
                }
            } else {
                this.select(index, window, cx);
            }
        }))
        .context_menu({
            let shell = cx.entity().downgrade();
            let target = path.to_owned();
            move |menu, _, _| {
                let open = shell.clone();
                let new_tab = shell.clone();
                let target_new = target.clone();
                menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
                    let _ = open.update(cx, |this, cx| {
                        this.select(index, window, cx);
                    });
                }))
                .item(
                    PopupMenuItem::new("Open in new tab").on_click(move |_, window, cx| {
                        let _ = new_tab.update(cx, |this, cx| {
                            this.open_note(target_new.clone(), OpenMode::NewTab, window, cx);
                        });
                    }),
                )
            }
        })
        .when_some(dir, |row, dir| {
            row.child(
                div()
                    .flex_none()
                    .max_w(relative(0.6))
                    .truncate()
                    .text_color(muted)
                    .child(format!("{dir}/")),
            )
        })
        .child(div().flex_1().min_w_0().truncate().child(name.to_owned()))
}
