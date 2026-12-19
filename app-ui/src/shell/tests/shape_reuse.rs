//! A large note's shaping is reused by frames whose inputs did not change (caret blink,
//! scroll, hover elsewhere) and redone the moment an input does.

use super::*;
use gpui_kit::RenderImage;
use std::sync::Arc;

fn note_text() -> String {
    let mut text = String::new();
    for i in 0..1_200 {
        text.push_str(&format!("line {i}\n"));
        if i % 50 == 0 {
            // Heading, list and blank rows: their heights differ from a plain line's.
            text.push_str(&format!("# Heading {i}\n\n- item {i}\n"));
        }
        if i == 600 {
            text.push_str("\n![](pic.png)\n\n```rust\nlet x = 1;\n```\n");
        }
    }
    text
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle, n: usize) {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..n {
            window.render_frame(cx);
        }
    })
    .expect("frames");
}

fn reuse(cx: &mut TestAppContext, shell: &Entity<Shell>) -> u64 {
    cx.update(|cx| active_editor(shell.read(cx)).read(cx).shape_reuse_count())
}

fn open_large(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<Shell>, TempDir) {
    let temp = fixture_vault();
    write(&temp.path().join("big.md"), &note_text());
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open_note("big.md".to_owned(), OpenMode::NewTab, window, cx);
        });
    })
    .expect("open");
    cx.run_until_parked();
    (handle, shell, temp)
}

#[gpui_kit::test]
fn idle_frames_reuse_the_shaping_and_an_edit_redoes_it(cx: &mut TestAppContext) {
    let (handle, shell, _temp) = open_large(cx);
    frames(cx, handle, 2);
    let settled = reuse(cx, &shell);
    frames(cx, handle, 3);
    assert!(
        reuse(cx, &shell) >= settled + 3,
        "idle frames did not reuse the shaping"
    );

    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    let edited = format!("{}\nadded at the end\n", note_text());
    cx.update_window(handle, |_, _, cx| {
        editor.update(cx, |state, cx| state.set_text(edited.clone(), cx));
    })
    .expect("edit");
    // One frame later the appended row has a position; a stale reused shaping would
    // not know the row exists.
    let tail = edited.find("added at the end").expect("tail");
    frames(cx, handle, 1);
    assert!(
        cx.update(|cx| editor.read(cx).offset_screen_top(tail))
            .is_some(),
        "an edited note must be shaped again"
    );
    assert_eq!(cx.update(|cx| editor.read(cx).text().to_owned()), edited);
    let before = reuse(cx, &shell);
    frames(cx, handle, 2);
    assert!(
        reuse(cx, &shell) > before,
        "the new shaping is reused again"
    );
}

#[gpui_kit::test]
fn an_image_that_changes_between_frames_is_shaped_again(cx: &mut TestAppContext) {
    let (handle, shell, _temp) = open_large(cx);
    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    let pixels = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
    let picture = Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]));
    let ready = std::rc::Rc::new(std::cell::Cell::new(false));
    cx.update_window(handle, |_, _, cx| {
        let ready = ready.clone();
        editor.update(cx, |state, _| {
            state.set_block_image_provider(move |_| ready.get().then(|| picture.clone()));
        });
    })
    .expect("provider");
    frames(cx, handle, 3);
    let settled = reuse(cx, &shell);
    frames(cx, handle, 2);
    assert!(
        reuse(cx, &shell) > settled,
        "a pending image is reused while it stays pending"
    );

    // The provider changes without any setter call, like a decode finishing.
    ready.set(true);
    let before = reuse(cx, &shell);
    frames(cx, handle, 1);
    assert_eq!(
        reuse(cx, &shell),
        before,
        "a decoded image must be shaped again"
    );
    frames(cx, handle, 2);
    assert!(reuse(cx, &shell) > before);
}

#[gpui_kit::test]
fn a_chip_or_highlight_that_changes_between_frames_is_shaped_again(cx: &mut TestAppContext) {
    let (handle, shell, _temp) = open_large(cx);
    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    let label = std::rc::Rc::new(std::cell::Cell::new(false));
    let colour = std::rc::Rc::new(std::cell::Cell::new(0.0_f32));
    cx.update_window(handle, |_, _, cx| {
        let (label, colour) = (label.clone(), colour.clone());
        editor.update(cx, |state, _| {
            state.set_block_chip_provider(move |_| label.get().then(|| "Slides".into()));
            state.set_code_highlighter(move |_, _| {
                vec![(
                    0..3,
                    gpui_kit::HighlightStyle {
                        color: Some(gpui_kit::hsla(colour.get(), 1.0, 0.5, 1.0)),
                        ..Default::default()
                    },
                )]
            });
        });
    })
    .expect("providers");
    frames(cx, handle, 3);
    let settled = reuse(cx, &shell);
    frames(cx, handle, 2);
    assert!(
        reuse(cx, &shell) > settled,
        "unchanged providers are reused"
    );

    label.set(true);
    let before = reuse(cx, &shell);
    frames(cx, handle, 1);
    assert_eq!(
        reuse(cx, &shell),
        before,
        "a chip label that appears must be shaped again"
    );
    frames(cx, handle, 2);
    let before = reuse(cx, &shell);
    assert!(before > settled);

    colour.set(0.5);
    frames(cx, handle, 1);
    assert_eq!(
        reuse(cx, &shell),
        before,
        "a new highlight must be shaped again"
    );
}

/// The first frame of a large note drops the shaped lines far below the viewport
/// (`shape_document`'s provisional band) but must still measure every row: the rows' tops,
/// and with them the scroll extent, are identical to the frames that follow.
#[gpui_kit::test]
fn the_first_frame_of_a_large_note_measures_every_row(cx: &mut TestAppContext) {
    let (handle, shell, _temp) = open_large(cx);
    let editor = cx.update(|cx| active_editor(shell.read(cx)));
    let text = cx.update(|cx| editor.read(cx).text().to_owned());
    let picture_row = text.find("![](pic.png)").expect("picture row");
    let tail = text.find("line 1199").expect("last row");
    let tops = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let editor = editor.read(cx);
            (
                editor.offset_screen_top(picture_row),
                editor.offset_screen_top(tail),
            )
        })
    };
    frames(cx, handle, 1);
    let first = tops(cx);
    assert!(first.0.is_some() && first.1.is_some(), "rows are laid out");
    frames(cx, handle, 3);
    assert_eq!(first, tops(cx), "later frames move no row");
}
