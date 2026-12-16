//! Row builders shared by the sidebar and the right panel.

use super::*;

pub(super) fn backlink_row(
    index: usize,
    path: &str,
    selected: bool,
    show_parent: bool,
    show_extensions: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    // A backlink scans like a note row: its name leads, the folder it came from
    // is the muted trailing fact. The aria label keeps the full path.
    let name = display_name(path.rsplit('/').next().unwrap_or(path), show_extensions).to_owned();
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
                // The index that produced the row can outlive the vault listing; open
                // the note anyway. One deleted since indexing shows its read error.
                if !this.open_vault_note(&target, window, cx) {
                    this.open_note(target.clone(), OpenMode::Replace, window, cx);
                }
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
