use super::*;

/// A valid PDF with simple vector and Helvetica text on `pages` pages.
pub(super) fn sample_pdf(pages: usize) -> Vec<u8> {
    let page_ids: Vec<usize> = (0..pages).map(|index| 4 + index * 2).collect();
    let stream_ids: Vec<usize> = (0..pages).map(|index| 5 + index * 2).collect();
    let mut objects: Vec<(usize, Vec<u8>)> = Vec::new();
    objects.push((1, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()));
    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    objects.push((
        2,
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>").into_bytes(),
    ));
    objects.push((
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ));
    for (index, (&page_id, &stream_id)) in page_ids.iter().zip(&stream_ids).enumerate() {
        objects.push((
            page_id,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {stream_id} 0 R >>"
            )
            .into_bytes(),
        ));
        let content = format!(
            "q 0.9 0.95 1 rg 40 40 200 120 re f Q\nBT /F1 28 Tf 72 720 Td (Page {}) Tj ET\nBT /F1 14 Tf 72 688 Td (ksic PDF viewer) Tj ET\n",
            index + 1
        );
        objects.push((
            stream_id,
            format!(
                "<< /Length {} >>\nstream\n{content}endstream",
                content.len()
            )
            .into_bytes(),
        ));
    }
    let max = objects.iter().map(|(id, _)| *id).max().unwrap_or(3);
    let mut offsets = vec![0usize; max + 1];
    let mut out = b"%PDF-1.4\n".to_vec();
    for (id, body) in objects {
        offsets[id] = out.len();
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(&body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n", max + 1).as_bytes());
    out.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets.iter().skip(1) {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            max + 1
        )
        .as_bytes(),
    );
    out
}

fn render_frame(handle: AnyWindowHandle, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
    })
    .expect("render frame");
}

/// Keep rendering and draining tasks until `done` holds, up to a bounded count.
fn pump_until(
    handle: AnyWindowHandle,
    cx: &mut TestAppContext,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    for _ in 0..40 {
        cx.run_until_parked();
        render_frame(handle, cx);
        cx.run_until_parked();
        if done(cx) {
            return;
        }
    }
    panic!("condition did not settle");
}

#[gpui_kit::test]
fn pdf_opens_renders_visible_pages_and_restores(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    fs::write(temp.path().join("report.pdf"), sample_pdf(3)).expect("PDF fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("file-report.pdf", cx);
    })
    .expect("open the PDF");
    cx.run_until_parked();

    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 0))
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("pdf-page-indicator").label(),
            Some("Page 1 of 3")
        );
        assert_eq!(window.find("pdf-zoom").label(), Some("100%"));
    })
    .expect("viewer chrome");

    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.pdf_selected());
        assert_eq!(shell.pdf.doc_count(), 1);
        assert_eq!(shell.pdf.page_count("report.pdf"), Some(3));
        assert_eq!(shell.pdf.visible_range("report.pdf"), Some(0..1));
        assert!(shell.pdf.has_image("report.pdf", 0));
        assert!(
            !shell.pdf.has_image("report.pdf", 1),
            "only the visible page is rasterised"
        );
        let (width, height) = shell.pdf.image_size("report.pdf", 0).expect("page raster");
        assert!(width > 0 && height > 0);
        assert!((height as f32 / width as f32 - 792.0 / 612.0).abs() < 0.02);
    });
    assert_eq!(
        Workspace::load(temp.path()).tabs,
        [
            TabEntry::note("alpha.md"),
            TabEntry::View(ViewEntry::File {
                path: "report.pdf".to_owned()
            }),
        ]
    );

    // Toolbar zoom changes layout and the percentage; Fit width resets it.
    cx.update_window(handle, |_, window, cx| {
        window.click("pdf-zoom-in", cx);
    })
    .expect("zoom in");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("pdf-zoom").label(), Some("125%"));
        assert!((shell.read(cx).pdf.zoom("report.pdf").unwrap_or(1.0) - 1.25).abs() < 0.001);
        window.click("pdf-zoom-fit", cx);
    })
    .expect("fit width");
    cx.run_until_parked();
    cx.update(|cx| {
        assert!((shell.read(cx).pdf.zoom("report.pdf").unwrap_or(0.0) - 1.0).abs() < 0.001);
    });

    // Keyboard End scrolls to the last page; only that page renders.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.pdf_key("end", window, cx));
    })
    .expect("jump to end");
    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 2))
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("pdf-page-indicator").label(),
            Some("Page 3 of 3")
        );
    })
    .expect("last page indicator");

    // A restored workspace reopens the same file tab and viewer.
    let (restored_handle, restored) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    pump_until(restored_handle, cx, |cx| {
        cx.update(|cx| restored.read(cx).pdf.has_image("report.pdf", 0))
    });
    cx.update(|cx| {
        assert_eq!(restored.read(cx).selected_file(), Some("report.pdf"));
    });

    // Closing the tab drops the document and its cache.
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            let index = shell.selected.expect("file tab selected");
            shell.close_tab(index, window, cx);
        });
    })
    .expect("close the PDF tab");
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(shell.read(cx).pdf.doc_count(), 0);
    });
}

#[gpui_kit::test]
fn zooming_out_renders_every_visible_page(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    fs::write(temp.path().join("report.pdf"), sample_pdf(3)).expect("PDF fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.update(cx, |shell, cx| shell.open_file("report.pdf", window, cx)));
    })
    .expect("open PDF");
    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 0))
    });
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            shell.update(cx, |shell, cx| shell.pdf_key("-", window, cx));
        }
        window.render_frame(cx);
    })
    .expect("zoom out");
    let visible = cx
        .update(|cx| shell.read(cx).pdf.visible_range("report.pdf"))
        .expect("visible range");
    assert!(
        visible.len() > 1,
        "zoomed out shows more than one page: {visible:?}"
    );
    pump_until(handle, cx, |cx| {
        cx.update(|cx| {
            let pdf = &shell.read(cx).pdf;
            visible
                .clone()
                .all(|page| pdf.has_image("report.pdf", page))
        })
    });
}

#[gpui_kit::test]
fn zooming_back_before_a_page_finishes_drops_the_stale_result(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    fs::write(temp.path().join("report.pdf"), sample_pdf(3)).expect("PDF fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.update(cx, |shell, cx| shell.open_file("report.pdf", window, cx)));
    })
    .expect("open PDF");
    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 0))
    });
    let before = cx.update(|cx| {
        let pdf = &shell.read(cx).pdf;
        (
            pdf.image_size("report.pdf", 0).expect("page raster"),
            pdf.cache_bytes("report.pdf"),
        )
    });
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.pdf_key("=", window, cx));
        window.render_frame(cx);
        shell.update(cx, |shell, cx| shell.pdf_key("0", window, cx));
        window.render_frame(cx);
    })
    .expect("zoom out and back");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .expect("frame");
    cx.update(|cx| {
        let pdf = &shell.read(cx).pdf;
        assert_eq!(
            pdf.cache_bytes("report.pdf"),
            before.1,
            "the stale level result is dropped, not cached"
        );
        assert_eq!(
            pdf.image_size("report.pdf", 0),
            Some(before.0),
            "the original level stays on screen"
        );
    });
}

#[gpui_kit::test]
fn hiding_a_pdf_tab_releases_its_page_cache(cx: &mut TestAppContext) {
    let temp = fixture_vault();
    fs::write(temp.path().join("report.pdf"), sample_pdf(3)).expect("PDF fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(shell.update(cx, |shell, cx| shell.open_file("report.pdf", window, cx)));
    })
    .expect("open PDF");
    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 0))
    });
    cx.update(|cx| {
        assert!(shell.read(cx).pdf.cache_bytes("report.pdf") > 0);
    });

    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.activate_tab(0, window, cx));
        window.render_frame(cx);
    })
    .expect("hide PDF");
    cx.update(|cx| {
        assert_eq!(shell.read(cx).pdf.cache_bytes("report.pdf"), 0);
    });

    let index = cx.update(|cx| {
        shell
            .read(cx)
            .tab_index_file("report.pdf")
            .expect("PDF tab")
    });
    cx.update_window(handle, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.activate_tab(index, window, cx));
    })
    .expect("show PDF");
    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.has_image("report.pdf", 0))
    });
}

#[gpui_kit::test]
fn a_pdf_with_no_pages_shows_the_empty_state(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    fs::write(temp.path().join("empty.pdf"), sample_pdf(0)).expect("empty PDF fixture");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("file-empty.pdf", cx);
    })
    .expect("open the empty PDF");
    cx.run_until_parked();
    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.page_count("empty.pdf") == Some(0))
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("pdf-empty").label(), Some("No pages"));
        assert!(window.try_find("pdf-toolbar").is_none());
    })
    .expect("empty state");
}

#[gpui_kit::test]
fn broken_pdf_shows_an_error_and_retry_loads_the_fixed_file(cx: &mut TestAppContext) {
    let temp = tempfile::tempdir().expect("temp vault");
    write(&temp.path().join("alpha.md"), "# Alpha\n");
    fs::write(temp.path().join("broken.pdf"), b"not a pdf").expect("broken PDF");
    let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);
    cx.run_until_parked();

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("file-broken.pdf", cx);
    })
    .expect("open broken PDF");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let label = window
            .find("pdf-error")
            .label()
            .expect("error label")
            .to_owned();
        assert!(label.contains("Could not open the PDF"), "{label}");
        assert!(window.try_find("pdf-error-retry").is_some());
    })
    .expect("error state");

    fs::write(temp.path().join("broken.pdf"), sample_pdf(1)).expect("fixed PDF");
    cx.update_window(handle, |_, window, cx| {
        window.click("pdf-error-retry", cx);
    })
    .expect("retry");
    pump_until(handle, cx, |cx| {
        cx.update(|cx| shell.read(cx).pdf.has_image("broken.pdf", 0))
    });
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("pdf-page-indicator").label(),
            Some("Page 1 of 1")
        );
    })
    .expect("recovered viewer");
}
