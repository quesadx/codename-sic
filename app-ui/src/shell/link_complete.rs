//! `[[` completion: typing a wikilink lists matching notes under the brackets;
//! Up/Down pick, Enter or Tab writes the link, Escape leaves the text alone.

use super::*;
use gpui_kit::KeystrokeEvent;

/// Notes listed under an open `[[`.
const ROWS: usize = 8;

/// An open `[[` in the active editor and the notes it matches.
pub(super) struct LinkComplete {
    editor: Entity<EditorState>,
    /// Byte offset just after `[[`.
    start: usize,
    ranked: Vec<String>,
    selected: usize,
}

impl Shell {
    /// Keys reach the editor's own bindings first, so the list takes its keys here.
    pub(super) fn link_complete_intercept(cx: &mut Context<Self>) -> Subscription {
        let shell = cx.entity().downgrade();
        cx.intercept_keystrokes(move |event: &KeystrokeEvent, window, cx| {
            let _ = shell.update(cx, |shell, cx| shell.link_complete_key(event, window, cx));
        })
    }

    /// After an edit or caret move: open, refilter or close the list.
    pub(super) fn link_complete_update(
        &mut self,
        editor: &Entity<EditorState>,
        cx: &mut Context<Self>,
    ) {
        let active = matches!(
            self.active_tab().map(|tab| &tab.body),
            Some(NoteBody::Loaded { editor: active, .. }) if active == editor
        );
        let open = active.then(|| open_link(editor.read(cx))).flatten();
        if open.is_none() {
            self.link_dismissed = None;
        }
        let Some((start, query)) = open.filter(|(start, _)| self.link_dismissed != Some(*start))
        else {
            if self.link_complete.take().is_some() {
                cx.notify();
            }
            return;
        };
        let Some(vault) = &self.vault else {
            return;
        };
        let mut ranked = rank_paths(&vault.notes, &query);
        ranked.truncate(ROWS);
        if ranked.is_empty() {
            self.link_complete = None;
        } else {
            self.link_complete = Some(LinkComplete {
                editor: editor.clone(),
                start,
                ranked,
                selected: 0,
            });
        }
        cx.notify();
    }

    fn link_complete_key(
        &mut self,
        event: &KeystrokeEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(list) = &mut self.link_complete else {
            return;
        };
        if !list.editor.focus_handle(cx).is_focused(window) {
            return;
        }
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        match keystroke.key.as_str() {
            "down" => list.selected = (list.selected + 1) % list.ranked.len(),
            "up" => list.selected = (list.selected + list.ranked.len() - 1) % list.ranked.len(),
            "enter" | "tab" => {
                let index = list.selected;
                self.accept_link(index, cx);
            }
            "escape" => {
                self.link_dismissed = Some(list.start);
                self.link_complete = None;
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Write `[[name]]` over the typed query, and over the rest of a link the caret
    /// sits inside, then put the caret after it.
    fn accept_link(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(list) = self.link_complete.take() else {
            return;
        };
        let Some(path) = list.ranked.get(index) else {
            return;
        };
        let notes = self
            .vault
            .as_ref()
            .map_or(&[][..], |vault| &vault.notes[..]);
        let target = link_target(path, notes);
        list.editor.update(cx, |editor, cx| {
            let text = editor.text();
            let caret = editor.cursor();
            let line_end = text[caret..].find('\n').map_or(text.len(), |at| caret + at);
            let rest = &text[caret..line_end];
            // Completing inside `[[Wel|come]]` replaces the whole old target.
            let end = match (rest.find("]]"), rest.find("[[")) {
                (Some(close), open) if open.is_none_or(|open| close < open) => caret + close + 2,
                _ => caret,
            };
            let link = format!("{target}]]");
            editor.replace_range(list.start..end, &link, cx);
            editor.set_cursor(list.start + link.len(), cx);
        });
        cx.notify();
    }

    /// The list, hung under the `[[` it completes.
    pub(super) fn link_complete_overlay(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let list = self.link_complete.as_ref()?;
        // A list left on a tab that is no longer in front stays hidden.
        match self.active_tab().map(|tab| &tab.body) {
            Some(NoteBody::Loaded { editor, .. }) if *editor == list.editor => {}
            _ => return None,
        }
        let anchor = list
            .editor
            .read(cx)
            .bounds_for_offset(list.start.saturating_sub(2))?;
        let theme = cx.theme();
        let width = rems(scale::MENU).to_pixels(window.rem_size());
        let left = anchor
            .left()
            .min(window.viewport_size().width - width)
            .max(px(0.));
        let show_extensions = self.layout.show_extensions;
        let rows = list.ranked.iter().enumerate().map(|(index, path)| {
            let leaf = path.rsplit('/').next().unwrap_or(path);
            let name = super::tree::display_name(leaf, show_extensions).to_owned();
            let folder = path
                .strip_suffix(leaf)
                .unwrap_or("")
                .trim_end_matches('/')
                .to_owned();
            let selected = index == list.selected;
            div()
                .id(("link-option", index))
                .role(Role::ListBoxOption)
                .test_support()
                .aria_label(name.clone())
                .aria_selected(selected)
                .flex()
                .items_center()
                .gap_2()
                .h(rems(scale::ROW))
                .px_3()
                .cursor_pointer()
                .when(selected, |row| row.bg(theme.list_active))
                .hover(|row| row.bg(theme.list_active))
                .on_mouse_down(
                    gpui_kit::MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        // Down, not click: the editor must keep focus for the insert.
                        cx.stop_propagation();
                        this.accept_link(index, cx);
                    }),
                )
                .child(
                    div()
                        .flex_none()
                        .max_w(relative(0.6))
                        .truncate()
                        .child(name),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(folder),
                )
        });
        Some(
            div()
                .id("link-complete")
                .role(Role::ListBox)
                .test_support()
                .occlude()
                .absolute()
                .left(left)
                .top(anchor.bottom())
                .w(width)
                .py_1()
                .bg(theme.popover)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.popover_foreground)
                .children(rows)
                .into_any_element(),
        )
    }
}

/// The `[[` before the caret on its line that is still open, and the query typed
/// after it.
fn open_link(editor: &EditorState) -> Option<(usize, String)> {
    let text = editor.text();
    let caret = editor.cursor();
    let line_start = text[..caret].rfind('\n').map_or(0, |at| at + 1);
    let before = &text[line_start..caret];
    let open = before.rfind("[[")?;
    let query = &before[open + 2..];
    // An alias or heading part, or a closed link, is not a note name any more.
    if query.contains(['|', '#', ']']) {
        return None;
    }
    Some((line_start + open + 2, query.to_owned()))
}

/// The shortest name that resolves to `path`: its file name, unless another note
/// shares it, then the vault path. Both drop the Markdown suffix.
fn link_target(path: &str, notes: &[String]) -> String {
    let leaf = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let name = leaf(path);
    let unique = notes.iter().filter(|note| leaf(note) == name).count() == 1;
    let target = if unique { name.as_str() } else { path };
    target.strip_suffix(".md").unwrap_or(target).to_owned()
}

#[cfg(test)]
mod tests {
    use super::link_target;

    #[test]
    fn a_link_names_the_file_unless_another_note_shares_it() {
        let notes = [
            "a/Plan.md".to_owned(),
            "b/Plan.md".to_owned(),
            "Welcome.md".to_owned(),
        ];
        assert_eq!(link_target("Welcome.md", &notes), "Welcome");
        assert_eq!(link_target("a/Plan.md", &notes), "a/Plan");
    }
}
