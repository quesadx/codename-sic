//! The math form: build a formula in the typeset view (Word-style boxes) or type its
//! LaTeX, the two kept in sync, with a gallery of structures and symbols. A pane-scoped
//! form over the note (D-0060); it writes plain `$$…$$` Markdown through the note's
//! editor, so undo and saving work as for typing.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::Disableable as _;
use gpui_kit::component::input::{IndentInline, InputEvent, Textarea, TextareaState};
use gpui_kit::{
    Bounds, ClipboardItem, DismissEvent, MouseButton, MouseDownEvent, ObjectFit, Point, Rgba,
    anchored, canvas, deferred, img,
};
use zorite_editor::MathAlign;

use super::dialogs::dialog_footer;
use super::math::{self, Typeset};
use super::math_palette::{self, Category, Item};
use super::math_tree::{Formula, GridEdit};
use super::motion::{SETTLE_REMS, overlay_enter};
use super::*;

/// Key context of the visual editor, for its Tab bindings.
pub(super) const VISUAL_CONTEXT: &str = "MathVisual";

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
    /// The visual editor's tree; the source box is its LaTeX.
    pub(super) formula: Formula,
    pub(super) visual_focus: FocusHandle,
    /// The visual editor was used last, so it shows its caret and takes the gallery.
    pub(super) visual_active: bool,
    /// The source the tree last wrote, so its own echo is not parsed back.
    synced: String,
    /// Where the typeset image was painted and its scale, for mapping a click.
    image_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(super) image_fit: Rc<Cell<f32>>,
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
                .auto_grow(2, 8)
                .placeholder("Type a formula or use the boxes above")
                .default_value(source.clone())
        });
        let end = source.len();
        input.update(cx, |input, cx| input.set_selected_range(end..end, cx));
        let visual_focus = cx.focus_handle();
        window.focus(&visual_focus, cx);
        let events = vec![cx.subscribe_in(
            &input,
            window,
            |shell, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let value = input.read(cx).value().to_string();
                    if let Some(form) = &mut shell.math_form
                        && form.synced != value
                    {
                        form.formula = Formula::parse(&value);
                        form.synced = value;
                        form.visual_active = false;
                    }
                    shell.refresh_math_preview(cx);
                }
                InputEvent::Focus => {
                    if let Some(form) = &mut shell.math_form {
                        form.visual_active = false;
                    }
                    shell.refresh_math_preview(cx);
                }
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
            formula: Formula::parse(&source),
            visual_focus,
            visual_active: true,
            synced: source,
            image_bounds: Rc::default(),
            image_fit: Rc::new(Cell::new(1.0)),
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

    /// Retypeset the visual editor and check the source. A source that does not
    /// typeset keeps the last good picture, dimmed, with the reason under it.
    fn refresh_math_preview(&mut self, cx: &mut Context<Self>) {
        let store = math::store(cx);
        let renderer = cx.svg_renderer();
        let accent = hex(crate::theme::accent(cx.theme()));
        let muted = hex(cx.theme().muted_foreground);
        let Some(form) = &mut self.math_form else {
            return;
        };
        let source = form.input.read(cx).value();
        form.message = None;
        form.error = if source.trim().is_empty() {
            None
        } else {
            store.render(&source, &renderer).err()
        };
        let caret =
            format!(r"\mathrlap{{\textcolor{{{accent}}}{{\rule[-0.3em]{{0.07em}}{{1.25em}}}}}}");
        let empty = format!(r"\textcolor{{{muted}}}{{\square}}");
        let visual = form
            .formula
            .visual_latex(form.visual_active, &caret, &empty);
        if let Ok(typeset) = store.render(&visual, &renderer) {
            form.preview = Some(typeset);
        }
        cx.notify();
    }

    /// An edit in the visual editor: apply it, write the LaTeX into the source box.
    pub(super) fn math_visual(
        &mut self,
        edit: impl FnOnce(&mut Formula),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(form) = &mut self.math_form else {
            return;
        };
        edit(&mut form.formula);
        form.visual_active = true;
        let latex = form.formula.latex();
        if latex != form.synced {
            form.synced = latex.clone();
            let end = latex.len();
            form.input.update(cx, |input, cx| {
                input.replace_all(latex, window, cx);
                input.set_selected_range(end..end, cx);
            });
        }
        let focus = form.visual_focus.clone();
        window.focus(&focus, cx);
        self.refresh_math_preview(cx);
    }

    /// Keys in the visual editor. Returns whether the key was used.
    fn math_visual_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.alt {
            return false;
        }
        let in_grid = self
            .math_form
            .as_ref()
            .is_some_and(|form| form.formula.in_grid());
        match keystroke.key.as_str() {
            "home" => self.math_visual(|f| f.cursor.pos = 0, window, cx),
            "end" => self.math_visual(Formula::move_end, window, cx),
            "left" => self.math_visual(Formula::move_left, window, cx),
            "right" => self.math_visual(Formula::move_right, window, cx),
            "up" => self.math_visual(
                |f| {
                    f.move_vertical(false);
                },
                window,
                cx,
            ),
            "down" => self.math_visual(
                |f| {
                    f.move_vertical(true);
                },
                window,
                cx,
            ),
            "backspace" => self.math_visual(Formula::backspace, window, cx),
            "delete" => self.math_visual(Formula::delete, window, cx),
            "enter" if in_grid => self.math_visual(
                |f| {
                    f.grid_edit(GridEdit::AddRow);
                },
                window,
                cx,
            ),
            "escape" | "enter" => return false,
            _ => match keystroke.key_char.as_deref() {
                // shortcut: typed characters come from key events, not the platform's
                // input method, so dead keys and IME composition do not reach the
                // visual editor; upgrade by giving it an InputHandler when needed.
                Some(text) if !text.is_empty() => {
                    let text = text.to_owned();
                    self.math_visual(|f| text.chars().for_each(|ch| f.type_char(ch)), window, cx);
                }
                _ => return false,
            },
        }
        true
    }

    /// A click in the typeset formula puts the caret in the box or beside the atom
    /// under it.
    fn math_visual_click(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let em = math::store(cx).em();
        let Some(form) = &self.math_form else {
            return;
        };
        let Some(bounds) = form.image_bounds.get() else {
            self.math_visual(|_| {}, window, cx);
            return;
        };
        let fit = form.image_fit.get().max(0.01);
        let x = f32::from(position.x - bounds.origin.x) / fit;
        let y = f32::from(position.y - bounds.origin.y) / fit;
        let (latex, targets) = form.formula.hit_latex();
        let hit = math::hit_test(&latex, em, x, y);
        self.math_visual(
            |f| {
                if let Some((index, after)) = hit
                    && let Some(target) = targets.get(index)
                {
                    f.place(target, after);
                }
            },
            window,
            cx,
        );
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
        if form.visual_active {
            let latex = item.latex;
            self.math_visual(|f| f.insert_latex(latex), window, cx);
            return;
        }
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
            if form.visual_active {
                let focus = form.visual_focus.clone();
                window.focus(&focus, cx);
            } else {
                form.input.update(cx, |input, cx| input.focus(window, cx));
            }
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
            if let Some(form) = &mut self.math_form {
                form.message = Some("Type a formula.".to_owned());
            }
            cx.notify();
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
        let preview_max_w = rem * (scale::DIALOG - scale::X8);
        let preview_max_h = rem * scale::X32;
        // The visual editor: the typeset formula with its caret and boxes. It never
        // grows past the form; wide formulas shrink to fit.
        let focused = form.visual_focus.is_focused(window);
        let accent = crate::theme::accent(cx.theme());
        let bounds_cell = form.image_bounds.clone();
        let preview = div()
            .id("math-form-preview")
            .test_support()
            .role(Role::TextInput)
            .aria_label(match (&form.preview, &form.error) {
                (_, Some(error)) => format!("Formula (required), not updated: {error}"),
                _ if form.formula.root.is_empty() => "Formula (required), empty".to_owned(),
                _ => "Formula (required)".to_owned(),
            })
            .key_context(VISUAL_CONTEXT)
            .track_focus(&form.visual_focus)
            .on_action(cx.listener(|this, _: &MathNextBox, window, cx| {
                this.math_visual(
                    |f| {
                        f.next_box(false);
                    },
                    window,
                    cx,
                );
            }))
            .on_action(cx.listener(|this, _: &MathPreviousBox, window, cx| {
                this.math_visual(
                    |f| {
                        f.next_box(true);
                    },
                    window,
                    cx,
                );
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.math_visual_key(event, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.math_visual_click(event.position, window, cx);
                }),
            )
            .cursor_text()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .min_h(rems(scale::X10))
            .p_2()
            .overflow_hidden()
            .border_1()
            .border_color(if focused { accent } else { border })
            .bg(background)
            .map(|area| match &form.preview {
                Some(typeset) => {
                    let fit = (f32::from(preview_max_w) / typeset.width)
                        .min(f32::from(preview_max_h) / typeset.height)
                        .min(1.0);
                    form.image_fit.set(fit);
                    area.child(
                        div()
                            .relative()
                            .child(
                                img(typeset.image.clone())
                                    .id("math-form-preview-image")
                                    .w(px(typeset.width * fit))
                                    .h(px(typeset.height * fit))
                                    .object_fit(ObjectFit::Contain)
                                    .when(form.error.is_some(), |image| image.opacity(0.35))
                                    .test_support(),
                            )
                            .child(
                                canvas(
                                    move |bounds, _, _| bounds_cell.set(Some(bounds)),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            ),
                    )
                }
                None => area.child(
                    div()
                        .text_sm()
                        .text_color(muted)
                        .child("The typeset formula shows here."),
                ),
            });

        let commit_key = if cfg!(target_os = "macos") {
            "Cmd+Enter"
        } else {
            "Ctrl+Enter"
        };
        let commit_verb = if editing { "saves" } else { "inserts" };
        let (status_text, status_color, status_role) = match (&form.message, &form.error) {
            (Some(message), _) => (message.clone(), danger, Role::Alert),
            (None, Some(error)) => (error.clone(), danger, Role::Alert),
            (None, None) if form.visual_active => (
                "Type to fill the boxes: / fraction, ^ power, _ index, Tab next box.".to_owned(),
                muted,
                Role::Status,
            ),
            (None, None) => (
                format!("Tab moves to the next empty box. {commit_key} {commit_verb}."),
                muted,
                Role::Status,
            ),
        };
        let status_line = div()
            .id("math-form-status")
            .test_support()
            .role(status_role)
            .aria_label(status_text.clone())
            .flex_shrink_0()
            .min_h(rems(scale::ROW))
            .text_xs()
            .text_color(status_color)
            .child(status_text);

        let field_label = |label: &'static str, required_id: &'static str| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(muted)
                .child(label)
                .child(
                    div()
                        .id(required_id)
                        .test_support()
                        .aria_label("Required")
                        .text_color(danger)
                        .child("*"),
                )
        };

        // Rows and columns for the matrix, cases or aligned block the caret is in.
        let grid_bar = form.formula.in_grid().then(|| {
            let button = |id: &'static str, label: &'static str, edit: GridEdit| {
                Button::new(id)
                    .label(label)
                    .ghost()
                    .small()
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.math_visual(
                            |f| {
                                f.grid_edit(edit);
                            },
                            window,
                            cx,
                        );
                    }))
            };
            div()
                .id("math-form-grid")
                .test_support()
                .flex()
                .flex_wrap()
                .gap_1()
                .child(button("math-grid-add-row", "Add row", GridEdit::AddRow))
                .child(button(
                    "math-grid-add-column",
                    "Add column",
                    GridEdit::AddColumn,
                ))
                .child(button(
                    "math-grid-remove-row",
                    "Remove row",
                    GridEdit::RemoveRow,
                ))
                .child(button(
                    "math-grid-remove-column",
                    "Remove column",
                    GridEdit::RemoveColumn,
                ))
        });

        let tabs = div()
            .id("math-form-tabs")
            .flex_shrink_0()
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

        let face_h = rem * scale::X8;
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
                            .min_w(rems(scale::X10))
                            .h(rems(scale::X10))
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
                            None => button.child(div().text_sm().child(item.glyph)),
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
            let delete = Button::new("math-form-delete")
                .label("Delete")
                .danger()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.delete_math_formula(window, cx);
                }));
            format::raised(delete, false, cx)
        });
        let footer = dialog_footer(
            destructive,
            Button::new("math-form-cancel")
                .label("Cancel")
                .ghost()
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_math_form(window, cx);
                })),
            Some(format::raised(
                Button::new("math-form-save")
                    .label(if editing { "Save" } else { "Insert" })
                    .primary()
                    .disabled(empty)
                    .tooltip(commit_key)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.commit_math_form(window, cx);
                    })),
                empty,
                cx,
            )),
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
                                .role(Role::Dialog)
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
                                        .test_support()
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .child(DialogTitle::new().child(title))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(field_label(
                                                    "Formula",
                                                    "math-form-formula-required",
                                                ))
                                                .child(preview),
                                        )
                                        .children(grid_bar)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .child(field_label("LaTeX", "math-form-source-required"))
                                                .child(
                                                    div()
                                                        .id("math-form-source")
                                                        .test_support()
                                                        .flex_shrink_0()
                                                        // A click into the source makes it the
                                                        // gallery's target (the input's own focus
                                                        // event does not reach the form).
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            cx.listener(
                                                                |this, _: &MouseDownEvent, _, cx| {
                                                                    if let Some(form) =
                                                                        &mut this.math_form
                                                                    {
                                                                        form.visual_active = false;
                                                                    }
                                                                    this.refresh_math_preview(cx);
                                                                },
                                                            ),
                                                        )
                                                        .font_family(mono)
                                                        .child(
                                                            Textarea::new(&form.input)
                                                                .aria_label(
                                                                    "LaTeX source (required)",
                                                                )
                                                                .text_sm(),
                                                        ),
                                                ),
                                        )
                                        .child(tabs)
                                        .child(gallery),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .flex_shrink_0()
                                        .child(status_line)
                                        .child(footer),
                                ),
                            "math-form-panel",
                            rems(0.),
                            rems(SETTLE_REMS),
                            false,
                        )),
                ),
            "math-form-backdrop",
            rems(0.),
            rems(0.),
            false,
        )
        .into_any_element()
    }
}

/// `#rrggbb` for a theme colour, for `\textcolor`.
fn hex(color: Hsla) -> String {
    let rgba = Rgba::from(color);
    let byte = |channel: f32| (channel * 255.0).round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(rgba.r),
        byte(rgba.g),
        byte(rgba.b)
    )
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
