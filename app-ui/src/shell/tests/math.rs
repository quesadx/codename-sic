use std::ops::Range;

use super::*;

const MARKED: &str = "Intro\n\n<!-- math:left -->\n$$\nx^2\n$$\n\nEnd\n";

fn math_note(text: &str) -> TempDir {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("math.md"), text);
    temp
}

fn open_math_note(
    text: &str,
    cx: &mut TestAppContext,
) -> (TempDir, AnyWindowHandle, Entity<Shell>) {
    let temp = math_note(text);
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("first frame");
    assert_eq!(cx.update(|cx| loaded_note(shell.read(cx)).0), "math.md");
    (temp, handle, shell)
}

fn note_text(shell: &Entity<Shell>, cx: &mut TestAppContext) -> String {
    cx.update(|cx| active_editor(shell.read(cx)).read(cx).text().to_owned())
}

fn form_source(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Option<String> {
    cx.update(|cx| {
        shell
            .read(cx)
            .math_form
            .as_ref()
            .map(|form| form.input.read(cx).value().to_string())
    })
}

fn form_caret(shell: &Entity<Shell>, cx: &mut TestAppContext) -> usize {
    cx.update(|cx| {
        let shell = shell.read(cx);
        let form = shell.math_form.as_ref().expect("form open");
        form.input.read(cx).selected_range().end
    })
}

fn type_in(handle: AnyWindowHandle, text: &str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.input(text, cx);
        window.render_frame(cx);
    })
    .expect("type");
    cx.run_until_parked();
}

fn press(handle: AnyWindowHandle, key: &str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.press(key, cx);
        window.render_frame(cx);
    })
    .expect("press");
    cx.run_until_parked();
}

fn click(handle: AnyWindowHandle, id: &'static str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
        window.render_frame(cx);
    })
    .expect("click");
    cx.run_until_parked();
}

fn label(handle: AnyWindowHandle, id: &'static str, cx: &mut TestAppContext) -> Option<String> {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window
            .try_find(id)
            .and_then(|node| node.label().map(str::to_owned))
    })
    .expect("label")
}

fn block_range(text: &str) -> Range<usize> {
    let start = text.find("$$").expect("open fence");
    let close = text[start + 2..].find("$$").expect("close fence") + start + 2;
    start..close + 2
}

fn edit_event(text: &str, pointer: bool) -> EditorEvent {
    EditorEvent::EditMath {
        range: block_range(text),
        source: "x^2".into(),
        at_end: true,
        inline: false,
        pointer,
    }
}

#[gpui_kit::test]
fn insert_types_a_fraction_with_a_live_preview_and_writes_a_block(cx: &mut TestAppContext) {
    let (temp, handle, shell) = open_math_note("Before\nAfter", cx);
    set_caret(&shell, 6, cx);
    emit_editor_event(&shell, EditorEvent::InsertMath, cx);
    assert_eq!(
        label(handle, "math-form", cx).as_deref(),
        Some("Math block")
    );
    assert_eq!(
        label(handle, "math-form-preview", cx).as_deref(),
        Some("Preview, empty")
    );

    type_in(handle, r"\frac{a}{b}", cx);
    assert_eq!(
        label(handle, "math-form-preview", cx).as_deref(),
        Some("Preview")
    );
    // An unfinished edit keeps the last good preview and says why.
    type_in(handle, r"+\frac{", cx);
    let preview = label(handle, "math-form-preview", cx).expect("preview label");
    assert!(preview.starts_with("Preview, not updated:"), "{preview}");
    assert!(label(handle, "math-form-status", cx).is_some_and(|text| text.ends_with('.')));
    press(handle, "backspace", cx);
    press(handle, "backspace", cx);
    press(handle, "backspace", cx);
    press(handle, "backspace", cx);
    press(handle, "backspace", cx);
    press(handle, "backspace", cx);
    press(handle, "backspace", cx);
    assert_eq!(
        label(handle, "math-form-preview", cx).as_deref(),
        Some("Preview")
    );

    press(handle, "ctrl-enter", cx);
    assert!(cx.update(|cx| shell.read(cx).math_form.is_none()));
    let text = note_text(&shell, cx);
    assert_eq!(text, "Before\n\n$$\n\\frac{a}{b}\n$$\n\nAfter");
    let caret = cx.update(|cx| active_editor(shell.read(cx)).read(cx).cursor());
    assert_eq!(&text[caret..], "\nAfter", "the caret lands after the block");

    // The note on disk is plain Markdown after a save.
    press(handle, "ctrl-s", cx);
    let saved = fs::read_to_string(temp.path().join("math.md")).expect("saved note");
    assert_eq!(saved, text);

    // One undo step removes the block.
    press(handle, "secondary-z", cx);
    assert_eq!(note_text(&shell, cx), "Before\nAfter");
}

#[gpui_kit::test]
fn the_gallery_inserts_slots_and_tab_walks_them(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note("", cx);
    emit_editor_event(&shell, EditorEvent::InsertMath, cx);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("math-tab-structures", 0usize), cx);
        window.render_frame(cx);
    })
    .expect("click fraction");
    cx.run_until_parked();
    assert_eq!(form_source(&shell, cx).as_deref(), Some(r"\frac{}{}"));
    assert_eq!(form_caret(&shell, cx), 6, "the caret is in the numerator");
    type_in(handle, "a", cx);
    press(handle, "tab", cx);
    assert_eq!(form_caret(&shell, cx), 9, "Tab goes to the denominator");
    type_in(handle, "b", cx);
    press(handle, "tab", cx);
    type_in(handle, "+", cx);
    assert_eq!(form_source(&shell, cx).as_deref(), Some(r"\frac{a}{b}+"));

    // A symbol tab inserts its control word.
    click(handle, "math-tab-greek", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click(("math-tab-greek", 0usize), cx);
    })
    .expect("click alpha");
    cx.run_until_parked();
    assert_eq!(
        form_source(&shell, cx).as_deref(),
        Some(r"\frac{a}{b}+\alpha")
    );
}

#[gpui_kit::test]
fn a_selection_is_wrapped_by_a_structure(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note("", cx);
    emit_editor_event(&shell, EditorEvent::InsertMath, cx);
    type_in(handle, "x+1", cx);
    press(handle, "secondary-a", cx);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Square root.
        window.click(("math-tab-structures", 1usize), cx);
    })
    .expect("click root");
    cx.run_until_parked();
    assert_eq!(form_source(&shell, cx).as_deref(), Some(r"\sqrt{x+1}"));
}

#[gpui_kit::test]
fn clicking_a_formula_edits_it_in_place_and_keeps_its_marker(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note(MARKED, cx);
    emit_editor_event(&shell, edit_event(MARKED, true), cx);
    assert_eq!(
        label(handle, "math-form", cx).as_deref(),
        Some("Edit math block")
    );
    assert_eq!(form_source(&shell, cx).as_deref(), Some("x^2"));

    press(handle, "secondary-a", cx);
    type_in(handle, "y^3", cx);
    click(handle, "math-form-save", cx);
    assert_eq!(
        note_text(&shell, cx),
        "Intro\n\n<!-- math:left -->\n$$\ny^3\n$$\n\nEnd\n"
    );
}

#[gpui_kit::test]
fn delete_removes_the_block_and_its_marker(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note(MARKED, cx);
    emit_editor_event(&shell, edit_event(MARKED, true), cx);
    click(handle, "math-form-delete", cx);
    assert!(cx.update(|cx| shell.read(cx).math_form.is_none()));
    assert_eq!(note_text(&shell, cx), "Intro\n\n\nEnd\n");
}

#[gpui_kit::test]
fn an_inline_formula_saves_back_as_one_dollar_span(cx: &mut TestAppContext) {
    let text = "Area is $r^2$ here.";
    let (_temp, handle, shell) = open_math_note(text, cx);
    emit_editor_event(
        &shell,
        EditorEvent::EditMath {
            range: 8..13,
            source: "r^2".into(),
            at_end: true,
            inline: true,
            pointer: true,
        },
        cx,
    );
    assert_eq!(
        label(handle, "math-form", cx).as_deref(),
        Some("Edit inline formula")
    );
    press(handle, "secondary-a", cx);
    type_in(handle, r"\pi r^2", cx);
    press(handle, "ctrl-enter", cx);
    assert_eq!(note_text(&shell, cx), r"Area is $\pi r^2$ here.");
}

#[gpui_kit::test]
fn a_formula_that_moved_keeps_the_draft(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note(MARKED, cx);
    emit_editor_event(&shell, edit_event(MARKED, true), cx);
    // Another edit removes the formula while the form is open.
    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    cx.update(|cx| editor.update(cx, |editor, cx| editor.set_text("gone", cx)));
    press(handle, "secondary-a", cx);
    type_in(handle, "z", cx);
    click(handle, "math-form-save", cx);
    assert_eq!(form_source(&shell, cx).as_deref(), Some("z"));
    let status = label(handle, "math-form-status", cx).expect("status");
    assert!(status.starts_with("The formula moved"), "{status}");
    assert_eq!(note_text(&shell, cx), "gone");
}

#[gpui_kit::test]
fn arrowing_into_a_formula_opens_nothing(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note(MARKED, cx);
    emit_editor_event(&shell, edit_event(MARKED, false), cx);
    assert!(cx.update(|cx| shell.read(cx).math_form.is_none()));
    assert!(label(handle, "math-form", cx).is_none());
    let caret = cx.update(|cx| active_editor(shell.read(cx)).read(cx).cursor());
    assert_eq!(caret, block_range(MARKED).start, "the caret steps past");
}

#[gpui_kit::test]
fn escape_and_cancel_drop_the_draft_and_empty_source_cannot_commit(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note("Note", cx);
    emit_editor_event(&shell, EditorEvent::InsertMath, cx);
    press(handle, "ctrl-enter", cx);
    assert!(
        cx.update(|cx| shell.read(cx).math_form.is_some()),
        "an empty source does not insert"
    );
    press(handle, "escape", cx);
    assert!(cx.update(|cx| shell.read(cx).math_form.is_none()));

    emit_editor_event(&shell, EditorEvent::InsertMath, cx);
    type_in(handle, "x", cx);
    click(handle, "math-form-cancel", cx);
    assert!(cx.update(|cx| shell.read(cx).math_form.is_none()));
    assert_eq!(note_text(&shell, cx), "Note");
    cx.update_window(handle, |_, window, cx| {
        let editor = active_editor(shell.read(cx));
        assert!(
            editor.read(cx).focus_handle(cx).is_focused(window),
            "focus returns"
        );
    })
    .expect("focus");
}

#[gpui_kit::test]
fn insert_inside_a_code_block_is_refused(cx: &mut TestAppContext) {
    let text = "```\ncode\n```\n";
    let (_temp, handle, shell) = open_math_note(text, cx);
    set_caret(&shell, 6, cx);
    emit_editor_event(&shell, EditorEvent::InsertMath, cx);
    type_in(handle, "x", cx);
    press(handle, "ctrl-enter", cx);
    let status = label(handle, "math-form-status", cx).expect("status");
    assert_eq!(status, "Math cannot go inside a code block.");
    assert_eq!(note_text(&shell, cx), text);
}

#[gpui_kit::test]
fn the_palette_offers_insert_math_block(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note("Note", cx);
    let offered = cx.update(|cx| {
        shell
            .read(cx)
            .command_list()
            .iter()
            .any(|(label, id)| *label == "Insert math block" && *id == CommandId::InsertMath)
    });
    assert!(offered);
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.insert_math_command(window, cx));
    })
    .expect("command");
    assert_eq!(
        label(handle, "math-form", cx).as_deref(),
        Some("Math block")
    );
}

#[gpui_kit::test]
fn the_formula_menu_edits_and_copies(cx: &mut TestAppContext) {
    let (_temp, handle, shell) = open_math_note(MARKED, cx);
    let event = EditorEvent::MathMenu {
        range: block_range(MARKED),
        source: "x^2".into(),
        position: point(px(100.), px(100.)),
    };
    emit_editor_event(&shell, event.clone(), cx);
    let click_row = |row: &str, cx: &mut TestAppContext| {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(menu_rows(window), ["Edit math…", "Copy LaTeX"]);
            let target = window
                .find_all_by_role(Role::MenuItem)
                .into_iter()
                .find(|item| item.label() == Some(row))
                .and_then(|item| item.path().last().cloned())
                .expect("menu row");
            window.within("popup-menu").click(target, cx);
        })
        .expect("menu click");
        cx.run_until_parked();
    };
    click_row("Copy LaTeX", cx);
    let copied = cx.update(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("x^2"));

    emit_editor_event(&shell, event, cx);
    click_row("Edit math…", cx);
    assert_eq!(form_source(&shell, cx).as_deref(), Some("x^2"));
    assert_eq!(
        label(handle, "math-form", cx).as_deref(),
        Some("Edit math block")
    );
}

#[gpui_kit::test]
fn the_editor_typesets_formulas_through_the_store(cx: &mut TestAppContext) {
    let (_temp, _handle, _shell) = open_math_note(MARKED, cx);
    let typeset = cx.update(|cx| {
        let renderer = cx.svg_renderer();
        crate::shell::math::store(cx)
            .render(r"\frac{a}{b}", &renderer)
            .ok()
    });
    let typeset = typeset.expect("typeset");
    assert!(typeset.width > 0.0 && typeset.height > 0.0);
    // Every gallery face typesets, so no button falls back to its name.
    cx.update(|cx| {
        let renderer = cx.svg_renderer();
        let store = crate::shell::math::store(cx);
        for category in math_palette::Category::ALL {
            for item in category.items() {
                assert!(
                    store.render(&item.face(), &renderer).is_ok(),
                    "{} does not typeset: {}",
                    item.name,
                    item.face()
                );
            }
        }
    });
}
