//! ctrl-f: find in the active note. A bar under the tab strip drives zorite's
//! host-side match highlights; the caret follows the current match.

use std::ops::Range;

use gpui_kit::base::Disableable as _;

use super::*;

/// The find bar of one note editor. It stays with that editor, so switching tabs
/// hides it and coming back shows it again.
// shortcut: closing the tab keeps its editor alive until find closes or reopens on
// another note; one buffer at most, drop it in close_tab if that ever matters.
pub(super) struct Find {
    pub(super) input: Entity<InputState>,
    pub(super) editor: Entity<EditorState>,
    matches: Vec<Range<usize>>,
    active: usize,
    _events: Subscription,
}

impl Shell {
    pub(super) fn open_find(
        &mut self,
        _: &FindInNote,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.calendar_editor.is_some() || self.view_selected() {
            return;
        }
        // Find works on the buffer, so it leaves the reading view.
        if self.active_tab().is_some_and(|tab| tab.preview) {
            self.toggle_preview(&TogglePreview, window, cx);
        }
        let Some(NoteView {
            body: NoteBody::Loaded { editor, .. },
            ..
        }) = self.active_tab()
        else {
            return;
        };
        let editor = editor.clone();
        if let Some(find) = self.find.as_ref().filter(|find| find.editor == editor) {
            let input = find.input.clone();
            input.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            });
            return;
        }
        self.close_find(window, cx);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in note"));
        let events =
            cx.subscribe_in(
                &input,
                window,
                |shell, _, event: &InputEvent, _, cx| match event {
                    InputEvent::Change => shell.find_from_caret(cx),
                    InputEvent::PressEnter { shift, .. } => {
                        shell.find_step(if *shift { -1 } else { 1 }, cx)
                    }
                    _ => {}
                },
            );
        input.update(cx, |state, cx| state.focus(window, cx));
        self.find = Some(Find {
            input,
            editor,
            matches: Vec::new(),
            active: 0,
            _events: events,
        });
        cx.notify();
    }

    /// Escape or the close button: drop the highlights and hand the keys back to
    /// the note, its caret on the last match.
    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(find) = self.find.take() else {
            return;
        };
        find.editor
            .update(cx, |editor, cx| editor.set_search(Vec::new(), None, cx));
        self.focus_active_note(window, cx);
        cx.notify();
    }

    /// The query changed: match again and jump to the first match at or after the caret.
    fn find_from_caret(&mut self, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else {
            return;
        };
        let caret = find.editor.read(cx).cursor();
        find.matches = matches(find, cx);
        find.active = find
            .matches
            .iter()
            .position(|range| range.start >= caret)
            .unwrap_or(0);
        self.show_find_match(true, cx);
    }

    /// Enter and shift-Enter: the next or previous match, wrapping at either end.
    pub(super) fn find_step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(find) = &mut self.find else {
            return;
        };
        // The buffer may have changed since the last keystroke in the bar.
        find.matches = matches(find, cx);
        let count = find.matches.len() as isize;
        if count == 0 {
            self.show_find_match(false, cx);
            return;
        }
        find.active = (find.active as isize + delta).rem_euclid(count) as usize;
        self.show_find_match(true, cx);
    }

    /// An edit in the found note moves the ranges; repaint them without moving the caret.
    pub(super) fn find_buffer_changed(
        &mut self,
        editor: &Entity<EditorState>,
        cx: &mut Context<Self>,
    ) {
        let Some(find) = self.find.as_mut().filter(|find| &find.editor == editor) else {
            return;
        };
        find.matches = matches(find, cx);
        find.active = find.active.min(find.matches.len().saturating_sub(1));
        self.show_find_match(false, cx);
    }

    fn show_find_match(&mut self, move_caret: bool, cx: &mut Context<Self>) {
        let Some(find) = &self.find else {
            return;
        };
        let active = (!find.matches.is_empty()).then_some(find.active);
        let start = active.map(|index| find.matches[index].start);
        let matches = find.matches.clone();
        find.editor.update(cx, |editor, cx| {
            editor.set_search(matches, active, cx);
            if let Some(start) = start.filter(|_| move_caret) {
                editor.set_cursor(start, cx);
            }
        });
        cx.notify();
    }

    /// The bar over the active note, when it belongs to that note's editor.
    pub(super) fn find_bar(
        &self,
        editor: &Entity<EditorState>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let find = self.find.as_ref().filter(|find| &find.editor == editor)?;
        let theme = cx.theme();
        let has_query = !find.input.read(cx).value().is_empty();
        let count = match find.matches.len() {
            0 if has_query => "No matches".to_owned(),
            0 => String::new(),
            total => format!("{} of {total}", find.active + 1),
        };
        let step = |id: &'static str, icon: IconName, label: &'static str, delta: isize| {
            Button::new(id)
                .ghost()
                .small()
                .icon(Icon::new(icon))
                .accessibility_label(label)
                .tooltip(label)
                .disabled(find.matches.is_empty())
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.find_step(delta, cx)))
        };
        Some(
            div()
                .id("find-bar")
                .test_support()
                .flex()
                .items_center()
                .gap_1()
                .h(rems(scale::BAR))
                .flex_shrink_0()
                .pr_2()
                .bg(theme.sidebar)
                .border_b_1()
                .border_color(theme.border)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        this.close_find(window, cx);
                    }
                }))
                .child(
                    div().flex_1().min_w_0().child(
                        Input::new(&find.input)
                            .appearance(false)
                            .small()
                            .prefix(Icon::new(IconName::Search).text_color(theme.muted_foreground)),
                    ),
                )
                .child(
                    div()
                        .id("find-count")
                        .test_support()
                        .aria_label(count.clone())
                        .flex_none()
                        .px_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(count),
                )
                .child(step(
                    "find-previous",
                    IconName::ChevronUp,
                    "Previous match",
                    -1,
                ))
                .child(step("find-next", IconName::ChevronDown, "Next match", 1))
                .child(
                    Button::new("find-close")
                        .ghost()
                        .small()
                        .icon(Icon::new(IconName::Close))
                        .accessibility_label("Close find")
                        .tooltip("Close find")
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.close_find(window, cx);
                        })),
                )
                .into_any_element(),
        )
    }
}

fn matches(find: &Find, cx: &App) -> Vec<Range<usize>> {
    let query = find.input.read(cx).value();
    zorite_editor::find_in_source(find.editor.read(cx).text(), &query)
}
