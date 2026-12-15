//! The math form: type LaTeX or build it from the gallery, with a live typeset
//! preview. A pane-scoped form over the note (D-0060); it writes plain `$$…$$`
//! Markdown through the note's editor, so undo and saving work as for typing.

use std::ops::Range;

use gpui_kit::base::Disableable as _;
use gpui_kit::component::input::{IndentInline, InputEvent, Textarea, TextareaState};
use gpui_kit::{ClipboardItem, DismissEvent, ObjectFit, Point, anchored, deferred, img};
use zorite_editor::MathAlign;

use super::dialogs::dialog_footer;
use super::math::{self, Typeset};
use super::math_palette::{self, Category, Item};
use super::motion::{SETTLE_REMS, overlay_enter};
use super::*;

/// What the form commits to.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum MathTarget {
    /// A new `$$` block at this byte offset.
    Insert { at: usize },
    /// The formula at `range` whose LaTeX was `source` when the form opened.
    Edit {
        range: Range<usize>,
        source: String,
        inline: bool,
    },
}

pub(super) struct MathForm {
    /// The note editor the form writes into; the form shows only over its tab.
    pub(super) editor: Entity<EditorState>,
    pub(super) target: MathTarget,
    pub(super) input: Entity<TextareaState>,
    pub(super) category: Category,
    /// The last source that typeset, kept (dimmed) while the draft is invalid.
    pub(super) preview: Option<Typeset>,
    /// Why the draft does not typeset; it never blocks typing or saving.
    pub(super) error: Option<String>,
    /// Why the last commit failed; the draft stays.
    pub(super) message: Option<String>,
    _events: Vec<Subscription>,
}

/// The formula right-click menu (zorite's `MathMenu`), anchored at the click.
pub(super) struct MathMenu {
    pub(super) position: Point<Pixels>,
    pub(super) menu: Entity<PopupMenu>,
    _dismiss: Subscription,
}

impl Shell {
    /// Open the form for `editor`: empty to insert at the caret, or seeded to edit.
    pub(super) fn open_math_form(
        &mut self,
        editor: Entity<EditorState>,
        target: MathTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() {
            return;
        }
        self.math_menu = None;
        let source = match &target {
            MathTarget::Edit { source, .. } => source.trim().to_owned(),
            MathTarget::Insert { .. } => String::new(),
        };
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 10)
                .placeholder(r"\frac{a}{b}")
                .default_value(source.clone())
        });
        let end = source.len();
        input.update(cx, |input, cx| {
            input.set_selected_range(end..end, cx);
            input.focus(window, cx);
        });
        let events = vec![cx.subscribe_in(
            &input,
            window,
            |shell, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => shell.refresh_math_preview(cx),
                InputEvent::PressEnter {
                    secondary: true, ..
                } => shell.commit_math_form(window, cx),
                _ => {}
            },
        )];
        self.math_form = Some(MathForm {
            editor,
            target,
            input,
            category: Category::default(),
            preview: None,
            error: None,
            message: None,
            _events: events,
        });
        self.refresh_math_preview(cx);
        cx.notify();
    }

    /// The right-click row and the palette command: a new block at the caret.
    pub(super) fn open_math_insert(
        &mut self,
        editor: Entity<EditorState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = editor.read(cx).cursor();
        self.open_math_form(editor, MathTarget::Insert { at }, window, cx);
    }

    /// The palette's "Insert math block": the open note, in editing view.
    pub(super) fn insert_math_command(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = match self.active_tab() {
            Some(note) if !note.preview => match &note.body {
                NoteBody::Loaded { editor, .. } => editor.clone(),
                _ => return,
            },
            _ => return,
        };
        self.open_math_insert(editor, window, cx);
    }

    /// The form is open over the note in front, so focus belongs to it.
    pub(super) fn math_form_visible(&self) -> bool {
        let Some(form) = &self.math_form else {
            return false;
        };
        !self.view_selected() && self.active_tab().is_some_and(|note| {
            !note.preview
                && matches!(&note.body, NoteBody::Loaded { editor, .. } if *editor == form.editor)
        })
    }

    /// Retypeset in the current theme colour and zoomed size: every editor's
    /// inline scale and the open form's preview follow.
    pub(super) fn refresh_math_look(&mut self, cx: &mut Context<Self>) {
        let em = math::sync_look(cx);
        let editors: Vec<_> = self
            .notes()
            .filter_map(|note| match &note.body {
                NoteBody::Loaded { editor, .. } => Some(editor.clone()),
                _ => None,
            })
            .collect();
        for editor in editors {
            editor.update(cx, |editor, cx| {
                editor.set_block_math_em(em);
                cx.notify();
            });
        }
        self.refresh_math_preview(cx);
    }

    fn refresh_math_preview(&mut self, cx: &mut Context<Self>) {
        let store = math::store(cx);
        let renderer = cx.svg_renderer();
        let Some(form) = &mut self.math_form else {
            return;
        };
        let source = form.input.read(cx).value();
        form.message = None;
        if source.trim().is_empty() {
            form.preview = None;
            form.error = None;
        } else {
            match store.render(&source, &renderer) {
                Ok(typeset) => {
                    form.preview = Some(typeset);
                    form.error = None;
                }
                Err(error) => form.error = Some(error),
            }
        }
        cx.notify();
    }

    /// Put a gallery item into the source at its caret or over its selection.
    pub(super) fn math_snippet(
        &mut self,
        item: &Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = &self.math_form else {
            return;
        };
        form.input.update(cx, |input, cx| {
            let text = input.value();
            let (next, caret) =
                math_palette::apply_snippet(&text, input.selected_range(), item.latex);
            input.replace_all(next, window, cx);
            input.set_selected_range(caret..caret, cx);
            input.focus(window, cx);
        });
    }

    /// Tab in the source: the next empty slot, else the input's own Tab.
    fn math_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(form) = &self.math_form else {
            return false;
        };
        form.input.update(cx, |input, cx| {
            let caret = input.selected_range().end;
            let Some(next) = math_palette::next_slot(&input.value(), caret) else {
                return false;
            };
            input.set_selected_range(next..next, cx);
            input.focus(window, cx);
            true
        })
    }

    fn set_math_category(
        &mut self,
        category: Category,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(form) = &mut self.math_form {
            form.category = category;
            form.input.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    /// Escape, Cancel: drop the draft and give the note its caret back.
    pub(super) fn close_math_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = self.math_form.take() else {
            return;
        };
        form.editor
            .update(cx, |editor, cx| editor.focus(window, cx));
        cx.notify();
    }

    /// Insert or Save. A formula another edit moved is re-found by its source;
    /// one that is gone keeps the form open with the draft.
    pub(super) fn commit_math_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.math_form else {
            return;
        };
        let latex = form.input.read(cx).value().to_string();
        if latex.trim().is_empty() {
            return;
        }
        let editor = form.editor.clone();
        let splice = match &form.target {
            MathTarget::Insert { at } => math::insert_block(editor.read(cx).text(), *at, &latex),
            MathTarget::Edit {
                range,
                source,
                inline,
            } => match locate_formula(editor.read(cx), range, source, *inline) {
                Some(range) => math::edit_formula(range, &latex, *inline),
                None => Err(FORMULA_MOVED.to_owned()),
            },
        };
        self.apply_math_splice(editor, splice, window, cx);
    }

    /// Delete: remove the formula and, for a block, its alignment marker.
    pub(super) fn delete_math_formula(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &self.math_form else {
            return;
        };
        let MathTarget::Edit {
            range,
            source,
            inline,
        } = &form.target
        else {
            return;
        };
        let editor = form.editor.clone();
        let splice = {
            let state = editor.read(cx);
            match locate_formula(state, range, source, *inline) {
                Some(range) if *inline => Ok(math::Splice {
                    caret: range.start,
                    range,
                    text: String::new(),
                }),
                Some(range) => {
                    let (whole, _) = state.math_marker_edit(range, MathAlign::Center);
                    Ok(math::delete_formula(state.text(), whole))
                }
                None => Err(FORMULA_MOVED.to_owned()),
            }
        };
        self.apply_math_splice(editor, splice, window, cx);
    }

    fn apply_math_splice(
        &mut self,
        editor: Entity<EditorState>,
        splice: Result<math::Splice, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match splice {
            Ok(splice) => {
                self.math_form = None;
                editor.update(cx, |editor, cx| {
                    editor.replace_range(splice.range, &splice.text, cx);
                    editor.set_cursor(splice.caret, cx);
                    editor.focus(window, cx);
                });
                if let Some(note) = self.active_tab_mut() {
                    note.reveal_caret = true;
                }
            }
            Err(message) => {
                if let Some(form) = &mut self.math_form {
                    form.message = Some(message);
                }
            }
        }
        cx.notify();
    }

    /// Right-click on a formula: Edit math… and Copy LaTeX.
    pub(super) fn open_math_menu(
        &mut self,
        editor: Entity<EditorState>,
        range: Range<usize>,
        source: SharedString,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shell = cx.entity().downgrade();
        let copy = source.clone();
        let menu = PopupMenu::build(window, cx, move |menu, _, _| {
            let shell = shell.clone();
            let editor = editor.clone();
            let range = range.clone();
            let source = source.clone();
            let copy = copy.clone();
            menu.item(
                PopupMenuItem::new("Edit math…").on_click(move |_, window, cx| {
                    let target = MathTarget::Edit {
                        range: range.clone(),
                        source: source.to_string(),
                        inline: false,
                    };
                    let editor = editor.clone();
                    let _ = shell.update(cx, |shell, cx| {
                        shell.open_math_form(editor, target, window, cx);
                    });
                }),
            )
            .item(PopupMenuItem::new("Copy LaTeX").on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy.to_string()));
            }))
        });
        let dismiss = cx.subscribe_in(&menu, window, |shell, _, _: &DismissEvent, window, cx| {
            shell.math_menu = None;
            if !shell.math_form_visible() {
                shell.focus_editor(window, cx);
            }
            cx.notify();
        });
        menu.update(cx, |menu, cx| menu.focus_handle(cx).focus(window, cx));
        self.math_menu = Some(MathMenu {
            position,
            menu,
            _dismiss: dismiss,
        });
        cx.notify();
    }

    pub(super) fn math_menu_view(&self) -> Option<AnyElement> {
        let menu = self.math_menu.as_ref()?;
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .snap_to_window()
                    .child(menu.menu.clone()),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    /// The pane-scoped form over the note: title, source, preview, gallery, footer.
    pub(super) fn math_form_view(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(form) = &self.math_form else {
            return div().into_any_element();
        };
        let store = math::store(cx);
        let renderer = cx.svg_renderer();
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let overlay = theme.overlay;
        let popover = theme.popover;
        let foreground = theme.foreground;
        let background = theme.background;
        let mono = theme.mono_font_family.clone();
        let rem = window.rem_size();

        let editing = matches!(form.target, MathTarget::Edit { .. });
        let inline = matches!(form.target, MathTarget::Edit { inline: true, .. });
        let title = match (editing, inline) {
            (_, true) => "Edit inline formula",
            (true, false) => "Edit math block",
            (false, false) => "Math block",
        };
        let empty = form.input.read(cx).value().trim().is_empty();

        // The preview never grows past the form: wide formulas shrink to fit.
        let preview_max_w = rem * (scale::DIALOG - 2.0);
        let preview_max_h = rem * 8.0;
        let preview = div()
            .id("math-form-preview")
            .test_support()
            .aria_label(match (&form.preview, &form.error) {
                (_, Some(error)) => format!("Preview, not updated: {error}"),
                (Some(_), None) => "Preview".to_owned(),
                (None, None) => "Preview, empty".to_owned(),
            })
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .min_h(rems(4.5))
            .p_2()
            .overflow_hidden()
            .border_1()
            .border_color(border)
            .bg(background)
            .map(|area| match &form.preview {
                Some(typeset) => {
                    let fit = (f32::from(preview_max_w) / typeset.width)
                        .min(f32::from(preview_max_h) / typeset.height)
                        .min(1.0);
                    area.child(
                        img(typeset.image.clone())
                            .id("math-form-preview-image")
                            .w(px(typeset.width * fit))
                            .h(px(typeset.height * fit))
                            .object_fit(ObjectFit::Contain)
                            .when(form.error.is_some(), |image| image.opacity(0.35)),
                    )
                }
                None => area.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child("The typeset formula shows here."),
                ),
            });

        let status = match (&form.message, &form.error) {
            (Some(message), _) => Some((message.clone(), danger)),
            (None, Some(error)) => Some((error.clone(), danger)),
            (None, None) => None,
        };
        let commit_key = if cfg!(target_os = "macos") {
            "Cmd+Enter"
        } else {
            "Ctrl+Enter"
        };
        let status_line = div()
            .id("math-form-status")
            .test_support()
            .min_h(rems(scale::ROW))
            .text_xs()
            .map(|line| match status {
                Some((text, color)) => line
                    .role(Role::Alert)
                    .aria_label(text.clone())
                    .text_color(color)
                    .child(text),
                None => line.text_color(muted).child(format!(
                    "Tab moves to the next empty box. {commit_key} saves."
                )),
            });

        let tabs = div()
            .id("math-form-tabs")
            .flex()
            .flex_wrap()
            .gap_1()
            .children(Category::ALL.into_iter().map(|category| {
                let active = category == form.category;
                text_button(
                    category_id(category),
                    category.label(),
                    active,
                    cx,
                    move |this, window, cx| this.set_math_category(category, window, cx),
                )
            }));

        let face_h = rem * 2.0;
        let gallery = div()
            .id("math-form-gallery")
            .test_support()
            .flex()
            .flex_wrap()
            .flex_shrink_0()
            .gap_1()
            .children(
                form.category
                    .items()
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        let face = item
                            .has_slots()
                            .then(|| store.render(&item.face(), &renderer).ok())
                            .flatten();
                        let button = Button::new((category_id(form.category), index))
                            .ghost()
                            .small()
                            .min_w(rems(2.0))
                            .h(rems(2.5))
                            .accessibility_label(item.name)
                            .tooltip(format!("{} - {}", item.name, item.latex.replace('\n', " ")));
                        let button = match face {
                            Some(face) => {
                                let fit = (f32::from(face_h) / face.height).min(1.0);
                                button.child(
                                    img(face.image)
                                        .w(px(face.width * fit))
                                        .h(px(face.height * fit))
                                        .object_fit(ObjectFit::Contain),
                                )
                            }
                            // A face that did not typeset still has its name.
                            None if item.glyph.is_empty() => button.label(item.name),
                            None => button.child(div().text_base().child(item.glyph)),
                        };
                        button
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                let item = &this
                                    .math_form
                                    .as_ref()
                                    .map(|form| form.category)
                                    .unwrap_or_default()
                                    .items()[index];
                                this.math_snippet(item, window, cx);
                            }))
                            .into_any_element()
                    }),
            );

        let destructive = editing.then(|| {
            Button::new("math-form-delete")
                .label("Delete")
                .danger()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.delete_math_formula(window, cx);
                }))
                .into_any_element()
        });
        let footer = dialog_footer(
            destructive,
            Button::new("math-form-cancel")
                .label("Cancel")
                .ghost()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_math_form(window, cx);
                })),
            Button::new("math-form-save")
                .label(if editing { "Save" } else { "Insert" })
                .primary()
                .disabled(empty)
                .tooltip(commit_key)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.commit_math_form(window, cx);
                })),
        );

        overlay_enter(
            div()
                .id("math-form-overlay")
                .test_support()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .flex_col()
                .pt(rems(scale::PANEL_TOP))
                .pb_3()
                .bg(overlay)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        this.close_math_form(window, cx);
                        cx.stop_propagation();
                    }
                }))
                // Ctrl+Enter is also the shell's follow-link key; inside the form it
                // commits. (Cmd+Enter on macOS arrives as the input's PressEnter.)
                .on_action(cx.listener(|this, _: &OpenLink, window, cx| {
                    this.commit_math_form(window, cx);
                }))
                .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                    if this.math_tab(window, cx) {
                        cx.stop_propagation();
                    }
                }))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .justify_center()
                        .items_start()
                        .child(overlay_enter(
                            div()
                                .id("math-form")
                                .test_support()
                                .aria_label(title)
                                .w(rems(scale::DIALOG))
                                .max_w_full()
                                .max_h_full()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .p_4()
                                .border_1()
                                .border_color(border)
                                .bg(popover)
                                .text_color(foreground)
                                .child(
                                    div()
                                        .id("math-form-fields")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .child(DialogTitle::new().child(title))
                                        .child(
                                            div()
                                                .id("math-form-source")
                                                .test_support()
                                                .flex_shrink_0()
                                                .font_family(mono)
                                                .child(
                                                    Textarea::new(&form.input)
                                                        .aria_label("LaTeX source")
                                                        .text_sm(),
                                                ),
                                        )
                                        .child(preview)
                                        .child(status_line)
                                        .child(tabs)
                                        .child(gallery),
                                )
                                .child(footer),
                            "math-form-panel",
                            rems(0.),
                            rems(SETTLE_REMS),
                        )),
                ),
            "math-form-backdrop",
            rems(0.),
            rems(0.),
        )
        .into_any_element()
    }
}

/// Shown when the formula being edited is no longer in the note.
const FORMULA_MOVED: &str = "The formula moved. Copy your draft, then reopen it.";

/// The formula's current range: the one the form opened on while it still holds a
/// formula, else the nearest formula with the same source.
fn locate_formula(
    editor: &EditorState,
    range: &Range<usize>,
    source: &str,
    inline: bool,
) -> Option<Range<usize>> {
    if inline {
        if editor.is_inline_math_range(range)
            && editor.text().get(range.start + 1..range.end - 1) == Some(source)
        {
            return Some(range.clone());
        }
        editor.find_inline_math(source, range.start)
    } else if editor.is_math_block_range(range) {
        Some(range.clone())
    } else {
        editor.find_math_block(source, range.start)
    }
}

fn category_id(category: Category) -> &'static str {
    match category {
        Category::Structures => "math-tab-structures",
        Category::Greek => "math-tab-greek",
        Category::Operators => "math-tab-operators",
        Category::Relations => "math-tab-relations",
        Category::Arrows => "math-tab-arrows",
        Category::Accents => "math-tab-accents",
    }
}
