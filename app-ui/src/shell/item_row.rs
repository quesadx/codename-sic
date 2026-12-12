//! The shared item row (D-0047): marker, title, `project - note` and a date.
//!
//! Tasks use it first; the Calendar Day panel, Home and the project hub reuse it as
//! their tasks move into the main area. The title is never given up for the
//! metadata: when both do not fit one line, the metadata drops to a second line
//! under the title instead of cutting the title short.

use super::*;

/// What one row shows. The caller adds the click, the context menu and the marker
/// action; the row owns the anatomy.
pub(super) struct ItemRow {
    pub(super) id: String,
    /// `[ ]`, `[x]` or a time: state, not title text. Empty for an all-day event.
    pub(super) marker: String,
    pub(super) marker_id: String,
    /// The marker is a button that acts on the item (a task); an event's is text.
    pub(super) toggles: bool,
    /// An action at the trailing edge, such as an event's link button.
    pub(super) trailing: Option<AnyElement>,
    pub(super) title: String,
    /// `project - note`, empty when the item has neither.
    pub(super) context: String,
    /// The date and any mark that belongs to it; empty when there is none.
    pub(super) date: String,
    /// A closed item reads muted.
    pub(super) closed: bool,
    pub(super) selected: bool,
    /// The metadata sits under the title; see [`item_row_stacked`].
    pub(super) stacked: bool,
}

/// Row height in rems: one list row, or a row plus the metadata line.
pub(super) fn item_row_height(stacked: bool) -> f32 {
    if stacked { scale::X10 } else { scale::ROW }
}

/// The metadata of a row: context and date, joined as inline list metadata is.
pub(super) fn item_row_meta(context: &str, date: &str) -> String {
    [context, date]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" - ")
}

// Glyph widths in rems for the 14px title and the 12px metadata, sized for the
// monospace UI font (0.6 em) with a little margin. A measured
// width would need the text system for every row of a long list; this estimate only
// picks between two layouts, and the title keeps the whole line either way.
const TITLE_GLYPH: f32 = 0.55;
const META_GLYPH: f32 = 0.47;
/// Side padding, the marker with its gap and the gap before the metadata.
const ROW_OVERHEAD: f32 = scale::X3 * 2. + scale::X6 + scale::X2 + scale::X3;

/// Whether the metadata no longer fits beside the title on a `width` rem measure, so
/// it moves below. Used for both the row's height and its layout, so the two agree.
pub(super) fn item_row_stacked(title: &str, meta: &str, width: f32) -> bool {
    if meta.is_empty() {
        return false;
    }
    let title = title.chars().count() as f32 * TITLE_GLYPH;
    let meta = meta.chars().count() as f32 * META_GLYPH;
    ROW_OVERHEAD + title + meta > width
}

/// What a row does: the row opens its item, the marker acts on it in place, and the
/// menu lists the item's other actions.
pub(super) struct ItemRowActions<Open, Marker, Menu> {
    pub(super) open: Open,
    pub(super) marker: Marker,
    pub(super) menu: Menu,
}

pub(super) fn item_row<Open, Marker, Menu>(
    spec: ItemRow,
    actions: ItemRowActions<Open, Marker, Menu>,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static + use<Open, Marker, Menu>
where
    Open: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Marker: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    Menu: Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static,
{
    let theme = cx.theme();
    let foreground = if spec.closed {
        theme.muted_foreground
    } else {
        theme.foreground
    };
    let muted = theme.muted_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    let meta = item_row_meta(&spec.context, &spec.date);
    // An all-day event has no marker; the label must not start with a stray space.
    let mut label = format!("{} {}", spec.marker, spec.title).trim().to_owned();
    if !meta.is_empty() {
        label.push_str(" - ");
        label.push_str(&meta);
    }
    let on_marker = actions.marker;
    let marker = (!spec.marker.is_empty()).then(|| {
        let marker = div()
            .id(spec.marker_id.clone())
            .test_support()
            .flex_none()
            .text_xs()
            .text_color(muted)
            .child(spec.marker.clone());
        if spec.toggles {
            marker
                .role(Role::Button)
                .aria_label("Toggle task")
                .cursor_pointer()
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_marker(event, window, cx);
                })
                .into_any_element()
        } else {
            marker.into_any_element()
        }
    });

    let title = div()
        .min_w_0()
        .truncate()
        .text_sm()
        .child(spec.title.clone());
    let meta_id = format!("{}-meta", spec.id);
    let row = div()
        .id(spec.id.clone())
        .role(Role::ListItem)
        .aria_selected(spec.selected)
        .aria_label(label)
        .test_support()
        .flex_shrink_0()
        .w_full()
        .flex()
        .gap_2()
        .h(rems(item_row_height(spec.stacked)))
        .px_3()
        .cursor_pointer()
        .overflow_hidden()
        .text_color(foreground)
        .when(spec.selected, |row| row.bg(selected_background))
        .when(!spec.selected, |row| {
            row.hover(|row| row.bg(hover_background))
        })
        .on_click(actions.open)
        .context_menu(actions.menu);
    if spec.stacked {
        // The marker stays on the title's line; the metadata takes the line below.
        row.items_start()
            .children(marker.map(|marker| {
                div()
                    .h(rems(scale::ROW))
                    .flex()
                    .items_center()
                    .child(marker)
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(rems(scale::ROW))
                            .flex()
                            .items_center()
                            .child(title.flex_1()),
                    )
                    .child(
                        div()
                            .id(meta_id)
                            .test_support()
                            .aria_label(meta.clone())
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(meta),
                    ),
            )
            .children(spec.trailing.map(|trailing| {
                div()
                    .h(rems(scale::ROW))
                    .flex_none()
                    .flex()
                    .items_center()
                    .child(trailing)
            }))
    } else {
        row.items_center()
            .children(marker)
            .child(title.flex_1())
            .when(!meta.is_empty(), |row| {
                row.child(
                    div()
                        .id(meta_id)
                        .test_support()
                        .aria_label(meta.clone())
                        .flex_none()
                        .text_xs()
                        .text_color(muted)
                        .child(meta),
                )
            })
            .children(spec.trailing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_joins_the_parts_that_exist() {
        assert_eq!(
            item_row_meta("Course - Week 3", "20 Nov"),
            "Course - Week 3 - 20 Nov"
        );
        assert_eq!(item_row_meta("", "20 Nov"), "20 Nov");
        assert_eq!(item_row_meta("Course", ""), "Course");
        assert_eq!(item_row_meta("", ""), "");
    }

    #[test]
    fn a_row_with_room_keeps_one_line_and_a_narrow_one_drops_the_metadata() {
        let title = "Write the tokenizer";
        let meta = "Compilers - Week 3 - 20 Nov";
        assert!(!item_row_stacked(title, meta, 60.));
        assert!(item_row_stacked(title, meta, 24.));
        // No metadata, nothing to drop; a long title is the row's to truncate.
        assert!(!item_row_stacked(&"x".repeat(200), "", 10.));
    }

    #[test]
    fn a_longer_title_stacks_sooner() {
        let meta = "Course - 20 Nov";
        assert!(!item_row_stacked("Call mom", meta, 32.));
        assert!(item_row_stacked(
            &"Call mom about the thing ".repeat(2),
            meta,
            32.
        ));
    }
}
