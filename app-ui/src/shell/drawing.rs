//! The drawing tab: opens a ksic `.svg` (D-0059), paints it on a canvas, routes the
//! pointer and keys to `app_draw::Editor`, and saves it automatically.
//!
//! Saving writes on the UI thread about a second after the last change, and again when
//! the tab closes or the app quits. A drawing therefore never holds unsaved work across
//! a close, so it has no Save/Discard/Cancel dialog. Every write first checks the file
//! on disk against the hash it was read with, like a note, and a mismatch raises a
//! banner instead of overwriting.

use std::cell::Cell;
use std::collections::BTreeSet;

use app_draw::{
    Align, FontFamily, PALETTE, ParseError, Pt, Rect, Request, Stencil, Tool, TRANSPARENT, TextAlign as DrawAlign, View,
};
use app_draw::{Cursor as DrawCursor, Editor, Element, Elements, Handle, Id as DrawId, Keyed, Kind, Mods};
use gpui_kit::ClipboardItem;
use gpui_kit::base::Disableable as _;
use gpui_kit::{
    Bounds, CursorStyle, LineCap, LineJoin, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PathBuilder, PathStyle, Point, StrokeOptions, TextAlign, TextRun, canvas, fill,
};
use image::ImageEncoder as _;

use super::drawing_tiles::{self, Tile, TileCache, TileKey};
use super::*;

/// Wait after the last change before the drawing is written.
pub(super) const SAVE_DELAY: Duration = Duration::from_millis(800);
/// What one wheel notch or pixel of trackpad scroll does to the zoom, per pixel.
const ZOOM_PER_PIXEL: f32 = 0.0025;
const HANDLE_SIZE_PX: f32 = 8.0;
/// Elements smaller than this on screen are not painted.
const MIN_VISIBLE_PX: f32 = 1.0;
/// Elements smaller than this on screen are painted as flat swatches, not outlines.
const SWATCH_PX: f32 = 12.0;
/// Polyline points nearer than this to the previous one are dropped when painting.
const MIN_SEGMENT_PX: f32 = 1.5;
/// Text with a smaller font than this on screen is not painted.
const MIN_TEXT_PX: f32 = 4.0;
const MESSAGE_NOT_OURS: &str = "This SVG was not made by ksic, so it is left alone.";
/// Outlined elements per frame at rest and while interacting; the rest are swatches.
const OUTLINE_BUDGET: usize = 1500;
const INTERACTION_OUTLINE_BUDGET: usize = 400;
/// Full detail returns this long after the last pan, zoom or drag.
const INTERACTION_SETTLE: Duration = Duration::from_millis(120);

/// One drawing tab.
pub(super) struct DrawingTab {
    pub(super) path: String,
    body: DrawingBody,
    /// Incremented per read so a stale result cannot populate this tab.
    load_id: u64,
}

enum DrawingBody {
    Loading,
    Error(String),
    Open(Box<OpenDrawing>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Conflict {
    /// The file was edited by another tool before we opened it.
    Outside,
    /// The file changed on disk while it was open.
    Disk,
}

struct TextEdit {
    id: DrawId,
    input: Entity<InputState>,
    _events: Subscription,
}

struct OpenDrawing {
    editor: Editor,
    /// Hash of the file as last read or written; the guard for the next write.
    hash: blake3::Hash,
    /// The `rev` that is on disk.
    saved_rev: u64,
    conflict: Option<Conflict>,
    /// Bumped per change; a delayed save runs only if it is still the latest.
    save_gen: u64,
    message: Option<String>,
    /// The canvas rectangle in window coordinates, set while painting.
    canvas: Rc<Cell<Option<Bounds<Pixels>>>>,
    text: Option<TextEdit>,
    /// The first fit to the window has happened.
    placed: bool,
    /// Space is held: the left button pans.
    panning: bool,
    /// The pointer, in canvas coordinates, for the cursor shape.
    pointer: Pt,
    /// The cursor shape last painted, so a plain hover repaints only when it changes.
    cursor: DrawCursor,
    /// A close failed once; the next close discards.
    close_armed: bool,
    /// Bumped by pan, zoom and drag; the renderer uses the smaller budget until
    /// `settled_gen` catches up.
    budget_gen: u64,
    settled_gen: u64,
    settle_running: bool,
    /// The shortcut help panel is open.
    help: bool,
    /// Cached raster tiles for heavy drawings, and the state that invalidates them.
    tiles: TileCache,
    tile_rev: u64,
    tile_ink: String,
}

impl OpenDrawing {
    fn new(scene: app_draw::Scene, hash: blake3::Hash, outside: bool) -> Self {
        Self {
            editor: Editor::new(scene),
            hash,
            saved_rev: 0,
            conflict: outside.then_some(Conflict::Outside),
            save_gen: 0,
            message: None,
            canvas: Rc::new(Cell::new(None)),
            text: None,
            placed: false,
            panning: false,
            pointer: Pt::default(),
            cursor: DrawCursor::Default,
            close_armed: false,
            budget_gen: 0,
            settled_gen: 0,
            settle_running: false,
            help: false,
            tiles: TileCache::new(),
            tile_rev: 0,
            tile_ink: String::new(),
        }
    }

    fn dirty(&self) -> bool {
        self.editor.doc.rev != self.saved_rev
    }

    fn local(&self, position: Point<Pixels>) -> Option<Pt> {
        let bounds = self.canvas.get()?;
        Some(Pt::new(
            f32::from(position.x - bounds.origin.x),
            f32::from(position.y - bounds.origin.y),
        ))
    }
}

impl DrawingTab {
    pub(super) fn loading(path: String) -> Self {
        Self {
            path,
            body: DrawingBody::Loading,
            load_id: 0,
        }
    }

    fn set_loaded(&mut self, result: Result<NoteContent, VaultError>) {
        self.body = match result {
            Err(error) => DrawingBody::Error(error.to_string()),
            Ok(content) => match app_draw::from_svg(&content.text) {
                Ok(parsed) => DrawingBody::Open(Box::new(OpenDrawing::new(
                    parsed.scene,
                    content.hash,
                    parsed.modified_elsewhere,
                ))),
                Err(ParseError::NotDrawing) => DrawingBody::Error(MESSAGE_NOT_OURS.to_owned()),
                Err(error) => DrawingBody::Error(error.to_string()),
            },
        };
    }

    /// Read it now, for a tab restored at startup.
    pub(super) fn read(path: String, vault: &Vault) -> Self {
        let mut tab = Self::loading(path);
        tab.set_loaded(vault.read_note(&tab.path));
        tab
    }

    fn open(&self) -> Option<&OpenDrawing> {
        match &self.body {
            DrawingBody::Open(open) => Some(open),
            _ => None,
        }
    }

    fn open_mut(&mut self) -> Option<&mut OpenDrawing> {
        match &mut self.body {
            DrawingBody::Open(open) => Some(open),
            _ => None,
        }
    }
}

/// The drawing rendered as PNG bytes: the SVG renderer draws it at 2x, so the picture is
/// twice the drawing's size and sharp on a HiDPI screen.
fn png_of(renderer: &gpui_kit::SvgRenderer, svg: &str) -> Result<Vec<u8>, String> {
    let image = renderer
        .render_single_frame(svg.as_bytes(), 1.0)
        .map_err(|error| error.to_string())?;
    let size = image.size(0);
    let (width, height) = (size.width.0 as u32, size.height.0 as u32);
    let mut rgba = image
        .as_bytes(0)
        .ok_or_else(|| "the drawing rendered to nothing".to_owned())?
        .to_vec();
    // The renderer's pixels are BGRA; PNG wants RGBA. The page is opaque white, so there
    // is no premultiplied alpha to undo.
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|error| error.to_string())?;
    Ok(out)
}

/// `{stem} copy.svg`, `{stem} copy 2.svg`… the first free sibling name.
fn copy_name(vault: &Vault, path: &str) -> String {
    let stem = path.strip_suffix(".svg").unwrap_or(path);
    let taken = |name: &str| app_core::fs::symlink_metadata(vault.root().join(name)).is_ok();
    let first = format!("{stem} copy.svg");
    if !taken(&first) {
        return first;
    }
    (2..1000)
        .map(|n| format!("{stem} copy {n}.svg"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| format!("{stem} copy {}.svg", jiff::Timestamp::now().as_second()))
}

/// How a palette index looks on screen: ink follows the theme, the rest are fixed.
fn ink_hex(color: Hsla) -> String {
    let rgb = color.to_rgb();
    format!(
        "#{:02x}{:02x}{:02x}",
        (rgb.r * 255.0).round() as u8,
        (rgb.g * 255.0).round() as u8,
        (rgb.b * 255.0).round() as u8
    )
}

fn color_of(index: u8, foreground: Hsla) -> Hsla {
    if index == TRANSPARENT {
        return foreground.opacity(0.0);
    }
    if index == 0 {
        return foreground;
    }
    let hex = PALETTE[usize::from(index).min(PALETTE.len() - 1)];
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    gpui_kit::rgb(value).into()
}

impl Shell {
    // ---- lookup -------------------------------------------------------------

    fn drawing_at(&self, index: usize) -> Option<&DrawingTab> {
        match self.tabs.get(index)? {
            Tab::Drawing(tab) => Some(tab),
            _ => None,
        }
    }

    fn drawing_at_mut(&mut self, index: usize) -> Option<&mut DrawingTab> {
        match self.tabs.get_mut(index)? {
            Tab::Drawing(tab) => Some(tab),
            _ => None,
        }
    }

    fn drawing_index(&self, path: &str) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| matches!(tab, Tab::Drawing(d) if d.path == path))
    }

    /// A drawing is the tab on the content surface.
    pub(super) fn drawing_selected(&self) -> bool {
        self.selected
            .and_then(|index| self.drawing_at(index))
            .is_some()
    }

    fn selected_open(&mut self) -> Option<&mut OpenDrawing> {
        let index = self.selected?;
        self.drawing_at_mut(index)?.open_mut()
    }

    // ---- opening ------------------------------------------------------------

    /// Open a drawing from the tree, or select its tab.
    pub(super) fn open_drawing(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return false;
        }
        let existing = self.drawing_index(path);
        let listed = self.vault.as_ref().is_some_and(|view| {
            view.drawings
                .binary_search_by(|d| d.as_str().cmp(path))
                .is_ok()
        });
        if existing.is_none() && !listed {
            return false;
        }
        let index = existing.unwrap_or_else(|| {
            self.tabs
                .push(Tab::Drawing(DrawingTab::loading(path.to_owned())));
            self.tabs.len() - 1
        });
        self.show_drawing(index, window, cx);
        true
    }

    /// Bring a drawing tab to the content surface, reading it when it has not been.
    pub(super) fn show_drawing(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.select_tab(index);
        if self
            .drawing_at(index)
            .is_some_and(|tab| matches!(tab.body, DrawingBody::Loading))
        {
            self.start_drawing_load(index, window, cx);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn start_drawing_load(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        self.load_seq = self.load_seq.wrapping_add(1);
        let load_id = self.load_seq;
        let Some(tab) = self.drawing_at_mut(index) else {
            return;
        };
        tab.load_id = load_id;
        tab.body = DrawingBody::Loading;
        let path = tab.path.clone();
        let read_path = path.clone();
        self.spawn_guarded(
            window,
            cx,
            move || vault.read_note(&read_path),
            |_| true,
            move |shell, result, _, cx| {
                let Some(at) = shell.drawing_index(&path) else {
                    return;
                };
                if let Some(tab) = shell.drawing_at_mut(at)
                    && tab.load_id == load_id
                {
                    tab.set_loaded(result);
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    // ---- saving -------------------------------------------------------------

    /// Write the drawing now. `force` skips the disk check (the user chose Overwrite).
    pub(super) fn save_drawing(&mut self, index: usize, force: bool) -> Result<(), String> {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return Err("No vault is open.".to_owned());
        };
        let Some(tab) = self.drawing_at_mut(index) else {
            return Ok(());
        };
        let path = tab.path.clone();
        let Some(open) = tab.open_mut() else {
            return Ok(());
        };
        if open.conflict.is_some() && !force {
            return Err("The file changed outside ksic.".to_owned());
        }
        if !open.dirty() && !force {
            return Ok(());
        }
        if !force {
            match vault.read_note(&path) {
                Ok(disk) if disk.hash == open.hash => {}
                _ => {
                    open.conflict = Some(Conflict::Disk);
                    return Err("The file changed on disk.".to_owned());
                }
            }
        }
        let rev = open.editor.doc.rev;
        let svg = app_draw::to_svg(open.editor.scene());
        match vault.write_note(&path, &svg) {
            Ok(hash) => {
                open.hash = hash;
                open.saved_rev = rev;
                open.conflict = None;
                open.message = None;
                Ok(())
            }
            Err(error) => {
                let message = error.to_string();
                open.message = Some(message.clone());
                Err(message)
            }
        }
    }

    /// Commit a text box that is open, then write. Returns whether the file is safe.
    pub(super) fn flush_drawing(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        self.commit_drawing_text(index, cx);
        let saved = self.save_drawing(index, false).is_ok();
        cx.notify();
        saved
    }

    /// Flush every drawing for quit. A drawing that cannot be saved blocks the quit
    /// once, showing why; asking again discards its changes.
    pub(super) fn flush_all_drawings(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let indexes: Vec<usize> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| matches!(tab, Tab::Drawing(_)))
            .map(|(index, _)| index)
            .collect();
        for index in indexes {
            if self.flush_drawing(index, cx) {
                continue;
            }
            let armed = self
                .drawing_at_mut(index)
                .and_then(DrawingTab::open_mut)
                .is_some_and(|open| std::mem::replace(&mut open.close_armed, true));
            if !armed {
                self.show_drawing(index, window, cx);
                return false;
            }
        }
        true
    }

    /// Close a drawing tab, saving first. A failed save keeps the tab and says why;
    /// closing again discards.
    pub(super) fn close_drawing(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.flush_drawing(index, cx) {
            let armed = self
                .drawing_at_mut(index)
                .and_then(DrawingTab::open_mut)
                .is_some_and(|open| std::mem::replace(&mut open.close_armed, true));
            if !armed {
                self.show_drawing(index, window, cx);
                self.show_notice(
                    Notice::danger(
                        "This drawing has changes that could not be saved. Close the tab again to discard them."
                            .to_owned(),
                    ),
                    cx,
                );
                return;
            }
        }
        self.close_view_tab(index, window, cx);
    }

    /// Write the open drawing as a PNG next to it, never replacing an earlier export.
    pub(super) fn export_drawing_png(&mut self, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let renderer = cx.svg_renderer();
        let Some(index) = self.selected else {
            return;
        };
        let Some(tab) = self.drawing_at(index) else {
            return;
        };
        let (path, Some(open)) = (tab.path.clone(), tab.open()) else {
            return;
        };
        let stem = path.strip_suffix(".svg").unwrap_or(&path).to_owned();
        let notice = match png_of(&renderer, &app_draw::to_svg(open.editor.scene())) {
            Err(error) => Notice::danger(format!("Could not export the drawing: {error}")),
            Ok(bytes) => {
                let mut result = Err("Too many exports with the same name.".to_owned());
                for attempt in 1..=999 {
                    let name = if attempt == 1 {
                        format!("{stem}.png")
                    } else {
                        format!("{stem} {attempt}.png")
                    };
                    match vault.create_note_bytes(&name, &bytes) {
                        Ok(_) => {
                            result = Ok(name);
                            break;
                        }
                        Err(VaultError::AlreadyExists(_)) => continue,
                        Err(error) => {
                            result = Err(error.to_string());
                            break;
                        }
                    }
                }
                match result {
                    Ok(name) => Notice::info(format!("Exported {name}.")),
                    Err(error) => Notice::danger(format!("Could not export the drawing: {error}")),
                }
            }
        };
        self.show_notice(notice, cx);
        cx.notify();
    }

    /// Ctrl-S on a drawing: write at once.
    pub(super) fn save_selected_drawing(&mut self, cx: &mut Context<Self>) {
        if let Some(index) = self.selected {
            self.flush_drawing(index, cx);
        }
    }

    /// Something changed in the selected drawing: write it after a pause.
    pub(super) fn drawing_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else {
            return;
        };
        let Some(path) = self.drawing_at(index).map(|tab| tab.path.clone()) else {
            return;
        };
        let Some(open) = self.drawing_at_mut(index).and_then(DrawingTab::open_mut) else {
            return;
        };
        if !open.dirty() {
            return;
        }
        open.save_gen += 1;
        let generation = open.save_gen;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let _ = this.update_in(cx, |shell, window, cx| {
                shell.autosave_drawing(&path, generation, window, cx);
            });
        })
        .detach();
    }

    fn autosave_drawing(
        &mut self,
        path: &str,
        generation: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.drawing_index(path) else {
            return;
        };
        let Some(open) = self.drawing_at_mut(index).and_then(DrawingTab::open_mut) else {
            return;
        };
        if open.save_gen != generation || open.conflict.is_some() {
            return;
        }
        if open.editor.busy() {
            // A drag or a text box is open: try again after another pause.
            let selected = self.selected;
            self.selected = Some(index);
            self.drawing_changed(window, cx);
            self.selected = selected;
            return;
        }
        let _ = self.save_drawing(index, false);
        cx.notify();
    }

    /// Pan, zoom and drag switch to the smaller outline budget; full detail returns
    /// 120 ms after the last interaction.
    fn drawing_interacted(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else {
            return;
        };
        let Some(open) = self.drawing_at_mut(index).and_then(DrawingTab::open_mut) else {
            return;
        };
        open.budget_gen += 1;
        if open.settle_running {
            return;
        }
        open.settle_running = true;
        let mut generation = open.budget_gen;
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(INTERACTION_SETTLE).await;
                let next = this.update_in(cx, |shell, _window, cx| {
                    let open = shell.drawing_at_mut(index).and_then(DrawingTab::open_mut)?;
                    if open.budget_gen == generation {
                        open.settled_gen = generation;
                        open.settle_running = false;
                        cx.notify();
                        None
                    } else {
                        Some(open.budget_gen)
                    }
                });
                match next {
                    Ok(Some(next)) => generation = next,
                    _ => break,
                }
            }
        })
        .detach();
    }

    // ---- outside changes ----------------------------------------------------

    /// The watcher saw files change: follow the disk for clean drawings, flag the rest.
    pub(super) fn refresh_open_drawings(&mut self, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        for tab in &mut self.tabs {
            let Tab::Drawing(tab) = tab else {
                continue;
            };
            let path = tab.path.clone();
            let Some(open) = tab.open_mut() else {
                continue;
            };
            if open.editor.busy() {
                continue;
            }
            let Ok(disk) = vault.read_note(&path) else {
                continue;
            };
            if disk.hash == open.hash {
                continue;
            }
            if open.dirty() {
                open.conflict = Some(Conflict::Disk);
            } else {
                tab.set_loaded(Ok(disk));
            }
        }
        cx.notify();
    }

    fn reload_drawing(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        if let Some(tab) = self.drawing_at_mut(index) {
            let result = vault.read_note(&tab.path);
            tab.set_loaded(result);
        }
        cx.notify();
    }

    /// Keep the edits as a new drawing next to the original and carry on in it.
    fn save_drawing_copy(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(tab) = self.drawing_at_mut(index) else {
            return;
        };
        let copy = copy_name(&vault, &tab.path);
        let Some(open) = tab.open_mut() else {
            return;
        };
        let rev = open.editor.doc.rev;
        match vault.create_note(&copy, &app_draw::to_svg(open.editor.scene())) {
            Ok(hash) => {
                open.hash = hash;
                open.saved_rev = rev;
                open.conflict = None;
                open.message = None;
                tab.path = copy.clone();
                self.reload_tree();
                self.expand_to(&copy);
                self.save_workspace();
                self.show_notice(Notice::info(format!("Saved a copy as {copy}.")), cx);
            }
            Err(error) => {
                open.message = Some(error.to_string());
            }
        }
        let _ = window;
        cx.notify();
    }

    // ---- text ---------------------------------------------------------------

    fn begin_drawing_text(&mut self, id: DrawId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else {
            return;
        };
        let current = self
            .drawing_at(index)
            .and_then(DrawingTab::open)
            .and_then(|open| open.editor.text_of(id).map(str::to_owned))
            .unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Text"));
        input.update(cx, |state, cx| state.set_value(current, window, cx));
        // The click that opened the box is still being handled, and the shell takes
        // focus at the end of it; focus the input once that is over.
        let focus_input = input.clone();
        window.defer(cx, move |window, cx| {
            focus_input.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            });
        });
        let events = cx.subscribe_in(
            &input,
            window,
            |shell, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. })
                    && let Some(index) = shell.selected
                {
                    shell.commit_drawing_text(index, cx);
                    shell.drawing_changed(window, cx);
                    window.focus(&shell.focus, cx);
                }
            },
        );
        if let Some(open) = self.drawing_at_mut(index).and_then(DrawingTab::open_mut) {
            open.text = Some(TextEdit {
                id,
                input,
                _events: events,
            });
        }
        cx.notify();
    }

    /// Apply the open text box to the drawing, if there is one.
    fn commit_drawing_text(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(open) = self.drawing_at_mut(index).and_then(DrawingTab::open_mut) else {
            return;
        };
        if let Some(edit) = open.text.take() {
            let text = edit.input.read(cx).value().to_string();
            open.editor.finish_text(edit.id, &text);
        }
    }

    fn cancel_drawing_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.selected_open()
            && open.text.take().is_some()
        {
            open.editor.cancel_text();
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    // ---- input --------------------------------------------------------------

    fn handle_request(
        &mut self,
        request: Option<Request>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            Some(Request::EditText(id)) => self.begin_drawing_text(id, window, cx),
            Some(Request::Fit) => {
                self.fit_drawing();
                self.drawing_interacted(window, cx);
            }
            Some(Request::ZoomIn) => self.zoom_drawing(1.25, window, cx),
            Some(Request::ZoomOut) => self.zoom_drawing(0.8, window, cx),
            Some(Request::ZoomReset) => {
                if let Some(open) = self.selected_open() {
                    let factor = 1.0 / open.editor.view.zoom;
                    self.zoom_drawing(factor, window, cx);
                }
            }
            None => {}
        }
    }

    fn fit_drawing(&mut self) {
        if let Some(open) = self.selected_open()
            && let Some(bounds) = open.canvas.get()
        {
            open.editor.fit(Pt::new(
                f32::from(bounds.size.width),
                f32::from(bounds.size.height),
            ));
            open.placed = true;
        }
    }

    /// Fit a freshly opened drawing once its canvas has a size, then top up tiles.
    pub(super) fn settle_drawing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.selected_open()
            && !open.placed
            && open.canvas.get().is_some()
        {
            self.fit_drawing();
        }
        self.prepare_drawing_tiles(window, cx);
    }

    /// Invalidate stale tiles and launch background renders for missing visible ones,
    /// at most `MAX_IN_FLIGHT` at once, nearest to the view centre first.
    fn prepare_drawing_tiles(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected else {
            return;
        };
        let ink = ink_hex(cx.theme().foreground);
        let renderer = cx.svg_renderer();
        let mut jobs = Vec::new();
        {
            let Some(open) = self.drawing_at_mut(index).and_then(DrawingTab::open_mut) else {
                return;
            };
            let rev = open.editor.doc.rev;
            if open.tile_rev != rev || open.tile_ink != ink {
                open.tile_rev = rev;
                open.tile_ink.clone_from(&ink);
                open.tiles.bump();
            }
            if open.editor.busy() {
                return;
            }
            let Some(bounds) = open.canvas.get() else {
                return;
            };
            let zoom = open.editor.view.zoom;
            let visible = Rect::new(
                open.editor.view.origin.x,
                open.editor.view.origin.y,
                f32::from(bounds.size.width) / zoom,
                f32::from(bounds.size.height) / zoom,
            );
            if open.editor.scene().query(&visible).len() < drawing_tiles::LIVE_MIN_VISIBLE {
                return;
            }
            let level = drawing_tiles::level_for_zoom(zoom);
            let scale = drawing_tiles::scale_of_level(level);
            let ring = drawing_tiles::tile_world_size(level);
            let (tx0, tx1, ty0, ty1) =
                drawing_tiles::tile_range(level, &visible.inflate(ring));
            let generation = open.tiles.generation();
            let center = visible.center();
            let cx_tile = (center.x / ring).floor() as i64;
            let cy_tile = (center.y / ring).floor() as i64;
            let mut coords: Vec<(i64, i64)> = Vec::new();
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    if coords.len() >= 64 {
                        break;
                    }
                    coords.push((tx, ty));
                }
            }
            coords.sort_by_key(|&(tx, ty)| {
                let dx = tx - cx_tile;
                let dy = ty - cy_tile;
                dx * dx + dy * dy
            });
            for (tx, ty) in coords {
                let key = TileKey {
                    generation,
                    level,
                    tx,
                    ty,
                };
                if open.tiles.contains(key) {
                    continue;
                }
                if open.tiles.begin_in_flight(key) {
                    let region = drawing_tiles::tile_region(level, tx, ty);
                    let svg = app_draw::to_svg_region(open.editor.scene(), region, scale, &ink);
                    jobs.push((key, svg));
                }
            }
        }
        for (key, svg) in jobs {
            let renderer = renderer.clone();
            cx.spawn_in(window, async move |this, cx| {
                let image = cx
                    .background_spawn(async move {
                        // The renderer applies a 2x smoothing factor, so 0.5 gives one
                        // pixel per tile pixel.
                        renderer.render_single_frame(svg.as_bytes(), 0.5).ok()
                    })
                    .await;
                let _ = this.update_in(cx, |shell, _window, cx| {
                    if let Some(open) =
                        shell.drawing_at_mut(index).and_then(DrawingTab::open_mut)
                    {
                        open.tiles.complete(key, image);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    pub(super) fn drawing_key(
        &mut self,
        key: &str,
        shift: bool,
        ctrl: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = self.selected_open() else {
            return;
        };
        if key == "?" || (key == "/" && shift) {
            open.help = !open.help;
            cx.notify();
            return;
        }
        if open.help && key == "escape" {
            open.help = false;
            cx.notify();
            return;
        }
        if ctrl && matches!(key, "c" | "x" | "v") {
            match key {
                "c" => {
                    if let Some(text) = open.editor.copy_selection() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                    return;
                }
                "x" => {
                    if let Some(text) = open.editor.cut_selection() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                    self.drawing_changed(window, cx);
                    cx.notify();
                    return;
                }
                "v" => {
                    let text = cx.read_from_clipboard().and_then(|item| item.text());
                    if let Some(text) = text {
                        let at = open.editor.view.to_scene(open.pointer);
                        if open.editor.paste_text(&text, Some(at), shift) {
                            self.drawing_changed(window, cx);
                            cx.notify();
                        }
                    }
                    return;
                }
                _ => {}
            }
        }
        if key == "space" {
            open.panning = true;
            return;
        }
        let keyed = open.editor.key(key, Mods { shift, ctrl });
        let view_changed = matches!(
            keyed,
            Keyed::Request(Request::Fit | Request::ZoomIn | Request::ZoomOut | Request::ZoomReset)
        );
        match keyed {
            Keyed::Ignored => return,
            Keyed::Handled => {}
            Keyed::Request(request) => self.handle_request(Some(request), window, cx),
        }
        if view_changed {
            self.drawing_interacted(window, cx);
        }
        self.drawing_changed(window, cx);
        cx.notify();
    }

    pub(super) fn drawing_key_up(&mut self, key: &str) {
        if key == "space"
            && let Some(open) = self.selected_open()
        {
            open.panning = false;
        }
    }

    fn drawing_pointer_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        let Some(index) = self.selected else {
            return;
        };
        // Clicking away from a text box confirms it.
        self.commit_drawing_text(index, cx);
        let ctrl = event.modifiers.control || event.modifiers.platform;
        let shift = event.modifiers.shift;
        let Some(open) = self.selected_open() else {
            return;
        };
        let Some(at) = open.local(event.position) else {
            return;
        };
        if event.button == MouseButton::Middle || open.panning {
            open.editor.pan_start(at);
            self.drawing_interacted(window, cx);
            return;
        }
        let request = open
            .editor
            .pointer_down(at, Mods { shift, ctrl }, event.click_count as u32);
        if open.editor.dragging() {
            self.drawing_interacted(window, cx);
        }
        self.handle_request(request, window, cx);
        cx.notify();
    }

    fn drawing_pointer_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shift = event.modifiers.shift;
        let ctrl = event.modifiers.control || event.modifiers.platform;
        let pressed = event.pressed_button.is_some();
        let Some(open) = self.selected_open() else {
            return;
        };
        let Some(at) = open.local(event.position) else {
            return;
        };
        open.pointer = at;
        let mut changed = false;
        if open.editor.dragging() && !pressed {
            // The release happened outside the pane and never reached us.
            open.editor.pointer_up(at, Mods::default());
            changed = true;
        } else if pressed {
            changed = open.editor.pointer_move(at, Mods { shift, ctrl });
        }
        // A hover repaints the whole page, so it does so only when the cursor changes.
        let cursor = open.editor.hover(at);
        if changed || std::mem::replace(&mut open.cursor, cursor) != cursor {
            cx.notify();
        }
        if changed || pressed {
            self.drawing_interacted(window, cx);
        }
    }

    fn drawing_pointer_up(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shift = event.modifiers.shift;
        let ctrl = event.modifiers.control || event.modifiers.platform;
        let Some(open) = self.selected_open() else {
            return;
        };
        let Some(at) = open.local(event.position) else {
            return;
        };
        let request = open.editor.pointer_up(at, Mods { shift, ctrl });
        self.handle_request(request, window, cx);
        self.drawing_changed(window, cx);
        self.drawing_interacted(window, cx);
        cx.notify();
    }

    fn drawing_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(window.line_height());
        let zoom = event.modifiers.control || event.modifiers.platform;
        let Some(open) = self.selected_open() else {
            return;
        };
        if zoom {
            if let Some(at) = open.local(event.position) {
                open.editor
                    .zoom_at(at, (f32::from(delta.y) * ZOOM_PER_PIXEL).exp());
            }
        } else {
            open.editor.pan(f32::from(delta.x), f32::from(delta.y));
        }
        self.drawing_interacted(window, cx);
        cx.notify();
    }

    fn drawing_command(
        &mut self,
        run: impl FnOnce(&mut Editor),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.selected_open() {
            run(&mut open.editor);
        }
        self.drawing_changed(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    // ---- view ---------------------------------------------------------------

    pub(super) fn drawing_content(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let Some(tab) = self.selected.and_then(|index| self.drawing_at(index)) else {
            return div().into_any_element();
        };
        let open = match &tab.body {
            DrawingBody::Loading => {
                return centered_message("drawing-loading", "Loading drawing…".to_owned(), muted)
                    .into_any_element();
            }
            DrawingBody::Error(error) => {
                return view_error("drawing-error", error.clone(), cx, |this, window, cx| {
                    if let Some(index) = this.selected {
                        this.start_drawing_load(index, window, cx);
                    }
                });
            }
            DrawingBody::Open(open) => open,
        };
        let _ = window;
        let editor = &open.editor;
        let foreground = theme.foreground;
        let background = theme.background;
        let accent = crate::theme::accent(theme);
        let border = theme.border;
        let popover = theme.popover;
        let hover_bg = theme.list_hover;

        let snapshot = Snapshot {
            elements: editor.scene().elements.clone(),
            view: editor.view,
            marquee: editor.marquee,
            guides: editor.guides.clone(),
            handles: editor.handles().into_iter().map(|(_, p)| p).collect(),
            selection_box: (!editor.selection.is_empty())
                .then(|| editor.selection_bounds())
                .flatten(),
            foreground,
            background,
            accent,
            selected: editor.selection.clone(),
            erasing: editor.erasing.clone(),
            tiles: open.tiles.snapshot(),
            allow_tiles: !editor.busy(),
            budget: if open.budget_gen == open.settled_gen {
                OUTLINE_BUDGET
            } else {
                INTERACTION_OUTLINE_BUDGET
            },
        };
        let cell = open.canvas.clone();
        let cursor = match editor.hover(open.pointer) {
            _ if open.panning => CursorStyle::OpenHand,
            DrawCursor::Default => CursorStyle::Arrow,
            DrawCursor::Crosshair => CursorStyle::Crosshair,
            DrawCursor::Text => CursorStyle::IBeam,
            DrawCursor::Move => CursorStyle::ClosedHand,
            DrawCursor::Grab => CursorStyle::OpenHand,
            DrawCursor::Resize(handle) => match handle {
                Handle::N | Handle::S => CursorStyle::ResizeUpDown,
                Handle::E | Handle::W => CursorStyle::ResizeLeftRight,
                Handle::NE | Handle::SW => CursorStyle::ResizeUpRightDownLeft,
                Handle::NW | Handle::SE => CursorStyle::ResizeUpLeftDownRight,
                Handle::Point(_) => CursorStyle::Crosshair,
            },
        };

        let tool_button =
            |id: &'static str, icon: &'static str, label: &'static str, tool: Tool| {
                Button::new(id)
                    .ghost()
                    .small()
                    .icon(Icon::default().path(icon))
                    .tooltip(label)
                    .accessibility_label(label)
                    .selected(editor.tool == tool)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.drawing_command(move |ed| ed.set_tool(tool), window, cx);
                    }))
            };
        let action_button = |id: &'static str,
                             icon: &'static str,
                             label: &'static str,
                             enabled: bool,
                             run: fn(&mut Editor)| {
            Button::new(id)
                .ghost()
                .small()
                .icon(Icon::default().path(icon))
                .tooltip(label)
                .accessibility_label(label)
                .disabled(!enabled)
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.drawing_command(run, window, cx);
                }))
        };
        let divider = || {
            div()
                .w(px(scale::HAIRLINE_PX))
                .h(rems(scale::X4))
                .bg(border)
        };

        let toolbar = div()
            .id("drawing-tools")
            .test_support()
            .absolute()
            .top(rems(scale::X2))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .p_1()
                    .bg(popover)
                    .border_1()
                    .border_color(border)
                    .child(tool_button(
                        "tool-select",
                        "icons/mouse-pointer-2.svg",
                        "Select (V)",
                        Tool::Select,
                    ))
                    .child(tool_button(
                        "tool-hand",
                        "icons/hand.svg",
                        "Hand (H)",
                        Tool::Hand,
                    ))
                    .child(tool_button(
                        "tool-eraser",
                        "icons/eraser.svg",
                        "Eraser (E)",
                        Tool::Eraser,
                    ))
                    .child(tool_button(
                        "tool-rect",
                        "icons/square.svg",
                        "Rectangle (R)",
                        Tool::Rect,
                    ))
                    .child(tool_button(
                        "tool-diamond",
                        "icons/diamond.svg",
                        "Diamond (D)",
                        Tool::Diamond,
                    ))
                    .child(tool_button(
                        "tool-ellipse",
                        "icons/circle.svg",
                        "Ellipse (O)",
                        Tool::Ellipse,
                    ))
                    .child(tool_button(
                        "tool-arrow",
                        "icons/move-up-right.svg",
                        "Arrow (A)",
                        Tool::Arrow,
                    ))
                    .child(tool_button(
                        "tool-line",
                        "icons/minus.svg",
                        "Line (L)",
                        Tool::Line,
                    ))
                    .child(tool_button(
                        "tool-pen",
                        "icons/pencil.svg",
                        "Pen (P)",
                        Tool::Pen,
                    ))
                    .child(tool_button(
                        "tool-text",
                        "icons/type.svg",
                        "Text (T)",
                        Tool::Text,
                    ))
                    .child(divider())
                    .child(action_button(
                        "drawing-undo",
                        "icons/undo-2.svg",
                        "Undo (Ctrl+Z)",
                        editor.doc.can_undo(),
                        Editor::undo,
                    ))
                    .child(action_button(
                        "drawing-redo",
                        "icons/redo-2.svg",
                        "Redo (Ctrl+Shift+Z)",
                        editor.doc.can_redo(),
                        Editor::redo,
                    ))
                    .child(action_button(
                        "drawing-duplicate",
                        "icons/copy.svg",
                        "Duplicate (Ctrl+D)",
                        !editor.selection.is_empty(),
                        Editor::duplicate_selected,
                    ))
                    .child(action_button(
                        "drawing-delete",
                        "icons/trash.svg",
                        "Delete (Delete)",
                        !editor.selection.is_empty(),
                        Editor::delete_selected,
                    )),
            );

        let swatch = |index: u8| {
            let color = color_of(index, foreground);
            let selected = editor.style.color == index;
            div()
                .id(format!("color-{index}"))
                .test_support()
                .role(Role::Button)
                .aria_label(format!("Colour {}", index + 1))
                .size(rems(scale::X4))
                .bg(color)
                .border_1()
                .border_color(if selected { accent } else { border })
                .when(selected, |swatch| swatch.border_2())
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.drawing_command(move |ed| ed.set_color(index), window, cx);
                }))
        };
        let size_button = |index: u8, label: &'static str| {
            let selected = editor.style.size == index;
            div()
                .id(format!("size-{index}"))
                .test_support()
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .justify_center()
                .size(rems(scale::X6))
                .cursor_pointer()
                .when(selected, |button| button.bg(hover_bg))
                .hover(move |button| button.bg(hover_bg))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.drawing_command(move |ed| ed.set_size(index), window, cx);
                }))
                .child(
                    div()
                        .w(rems(scale::X4))
                        .h(px(1.0 + f32::from(index) * 1.5))
                        .bg(foreground),
                )
        };
        let style_bar = div()
            .id("drawing-style")
            .test_support()
            .absolute()
            .left(rems(scale::X2))
            .bottom(rems(scale::X2))
            .flex()
            .items_center()
            .gap_2()
            .p_1()
            .bg(popover)
            .border_1()
            .border_color(border)
            .children((0..6u8).map(swatch))
            .child(divider())
            .child(size_button(0, "Thin"))
            .child(size_button(1, "Medium"))
            .child(size_button(2, "Thick"))
            .child(divider())
            .child(
                Button::new("drawing-round")
                    .ghost()
                    .small()
                    .label("Round")
                    .tooltip("Round the corners of boxes")
                    .selected(editor.style.round)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.drawing_command(Editor::toggle_round, window, cx);
                    })),
            )
            .child(
                Button::new("drawing-fill")
                    .ghost()
                    .small()
                    .label("Fill")
                    .tooltip("Fill shapes")
                    .selected(editor.style.fill)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.drawing_command(Editor::toggle_fill, window, cx);
                    })),
            );

        let zoom_percent = (editor.view.zoom * 100.0).round() as i32;
        let zoom_bar = div()
            .id("drawing-zoom")
            .test_support()
            .absolute()
            .right(rems(scale::X2))
            .bottom(rems(scale::X2))
            .flex()
            .items_center()
            .p_1()
            .bg(popover)
            .border_1()
            .border_color(border)
            .child(
                Button::new("zoom-out")
                    .ghost()
                    .small()
                    .icon(Icon::default().path("icons/minus.svg"))
                    .tooltip("Zoom out (Ctrl+-)")
                    .accessibility_label("Zoom out")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.zoom_drawing(0.8, window, cx);
                    })),
            )
            .child(
                Button::new("zoom-reset")
                    .ghost()
                    .small()
                    .label(format!("{zoom_percent}%"))
                    .tooltip("Back to 100%")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        if let Some(open) = this.selected_open() {
                            let factor = 1.0 / open.editor.view.zoom;
                            let centre = open.canvas.get().map_or(Pt::default(), |b| {
                                Pt::new(
                                    f32::from(b.size.width) / 2.0,
                                    f32::from(b.size.height) / 2.0,
                                )
                            });
                            open.editor.zoom_at(centre, factor);
                        }
                        window.focus(&this.focus, cx);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("zoom-in")
                    .ghost()
                    .small()
                    .icon(Icon::new(IconName::Plus))
                    .tooltip("Zoom in (Ctrl+=)")
                    .accessibility_label("Zoom in")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.zoom_drawing(1.25, window, cx);
                    })),
            )
            .child(
                Button::new("zoom-fit")
                    .ghost()
                    .small()
                    .label("Fit")
                    .tooltip("Fit the drawing (Shift+1)")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.fit_drawing();
                        window.focus(&this.focus, cx);
                        cx.notify();
                    })),
            );

        let mut surface = div()
            .id("drawing-surface")
            .test_support()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .cursor(cursor)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.drawing_pointer_down(event, window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.drawing_pointer_down(event, window, cx);
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.drawing_pointer_move(event, window, cx);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.drawing_pointer_up(event, window, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|this, event: &MouseUpEvent, window, cx| {
                    this.drawing_pointer_up(event, window, cx);
                }),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                this.drawing_scroll(event, window, cx);
            }))
            .context_menu({
                let shell = cx.entity().downgrade();
                move |menu, _, cx| {
                    let state = shell
                        .update(cx, |this, _| this.drawing_menu_state())
                        .unwrap_or_default();
                    drawing_menu(menu, shell.clone(), state)
                }
            })
            .child(
                canvas(
                    move |bounds, window, _| {
                        // The first fit and any resize need one more frame.
                        if cell.get().map(|old| old.size) != Some(bounds.size) {
                            window.refresh();
                        }
                        cell.set(Some(bounds));
                    },
                    move |bounds, _, window, cx| paint_drawing(&snapshot, bounds, window, cx),
                )
                .absolute()
                .size_full(),
            )
            .child(toolbar)
            .child(style_bar)
            .child(zoom_bar);

        if editor.scene().is_empty() {
            surface = surface.child(
                div()
                    .id("drawing-empty-hint")
                    .test_support()
                    .absolute()
                    .top(rems(scale::X18))
                    .left(rems(scale::X2))
                    .right(rems(scale::X2))
                    .flex()
                    .justify_center()
                    .text_color(muted)
                    .child("Pick a tool, or press R"),
            );
        }
        if open.help {
            let lines = [
                "V / 1  Select      H  Hand",
                "R / 2  Rectangle   D / 3  Diamond",
                "O / 4  Ellipse     A / 5  Arrow",
                "L / 6  Line        P / 7  Pen",
                "T / 8  Text        E / 0  Eraser",
                "Space drag / middle drag: pan",
                "Ctrl+C / X / V: copy, cut, paste; Shift+V in place",
                "Ctrl+A, D, Z, Shift+Z, G, Shift+G",
                "Delete / Backspace: delete; arrows nudge",
                "Enter: edit label; Esc: cancel",
                "= / -: zoom; Shift+0: 100%; Shift+1: fit",
                "? : close this help",
            ];
            let mut panel = div()
                .id("drawing-help")
                .test_support()
                .absolute()
                .top(rems(scale::X18))
                .right(rems(scale::X2))
                .p_3()
                .bg(popover)
                .border_1()
                .border_color(border)
                .text_xs()
                .occlude()
                .flex()
                .flex_col()
                .gap_1();
            for line in lines {
                panel = panel.child(line);
            }
            surface = surface.child(panel);
        }

        if let Some(edit) = &open.text
            && let Some(bounds) = editor.bounds_of(edit.id)
        {
            // A shape's label is typed at its centre; free text where it will sit.
            let boxy = editor.scene().get(edit.id).is_some_and(Element::is_boxy);
            let anchor = if boxy {
                let c = bounds.center();
                Pt::new(c.x, c.y)
            } else {
                Pt::new(bounds.x, bounds.y)
            };
            let mut at = editor.view.to_screen(anchor);
            if boxy {
                at.x -= f32::from(rems(scale::X32).to_pixels(window.rem_size())) / 2.0;
            }
            surface = surface.child(
                div()
                    .id("drawing-text-input")
                    .test_support()
                    .absolute()
                    .left(px(at.x))
                    .top(px(at.y))
                    .w(rems(scale::X32))
                    .bg(popover)
                    .border_1()
                    .border_color(accent)
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            this.cancel_drawing_text(window, cx);
                        }
                    }))
                    .child(Input::new(&edit.input).appearance(false).small()),
            );
        }

        let mut pane = div().flex().flex_col().flex_1().min_h_0();
        if let Some(conflict) = open.conflict {
            let text = match conflict {
                Conflict::Outside => {
                    "This drawing was edited outside ksic. Saving would replace those edits."
                }
                Conflict::Disk => "This drawing changed on disk.",
            };
            let banner_button = |id: &'static str, label: &'static str| {
                div()
                    .id(id)
                    .test_support()
                    .aria_label(label)
                    .role(Role::Button)
                    .flex()
                    .items_center()
                    .h(rems(scale::ROW))
                    .px_2()
                    .cursor_pointer()
                    .hover(move |button| button.bg(hover_bg))
                    .child(label)
            };
            pane =
                pane.child(
                    div()
                        .id("drawing-conflict")
                        .test_support()
                        .aria_label(text)
                        .flex()
                        .items_center()
                        .gap_1()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(border)
                        .text_xs()
                        .text_color(theme.danger_foreground)
                        .child(text)
                        .when(conflict == Conflict::Disk, |row| {
                            row.child(banner_button("drawing-reload", "Reload").on_click(
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    if let Some(index) = this.selected {
                                        this.reload_drawing(index, cx);
                                    }
                                }),
                            ))
                        })
                        .child(
                            banner_button("drawing-copy", "Save as copy").on_click(cx.listener(
                                |this, _: &ClickEvent, window, cx| {
                                    if let Some(index) = this.selected {
                                        this.save_drawing_copy(index, window, cx);
                                    }
                                },
                            )),
                        )
                        .child(banner_button("drawing-overwrite", "Overwrite").on_click(
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let Some(index) = this.selected {
                                    let _ = this.save_drawing(index, true);
                                    cx.notify();
                                }
                            }),
                        )),
                );
        }
        if let Some(message) = open.message.clone() {
            pane = pane.child(
                div()
                    .id("drawing-message")
                    .role(Role::Alert)
                    .test_support()
                    .aria_label(message.clone())
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(theme.danger_foreground)
                    .child(message),
            );
        }
        pane.child(surface).into_any_element()
    }

    fn zoom_drawing(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.selected_open() {
            let centre = open.canvas.get().map_or(Pt::default(), |b| {
                Pt::new(
                    f32::from(b.size.width) / 2.0,
                    f32::from(b.size.height) / 2.0,
                )
            });
            open.editor.zoom_at(centre, factor);
        }
        self.drawing_interacted(window, cx);
        window.focus(&self.focus, cx);
        cx.notify();
    }
}

/// What the right-click menu needs to know when it opens.
#[derive(Clone, Copy, Default)]
struct MenuState {
    /// Where the click was, in scene units: stencils land here.
    at: Pt,
    selected: usize,
}

impl Shell {
    fn drawing_menu_state(&mut self) -> MenuState {
        self.selected_open()
            .map_or_else(MenuState::default, |open| MenuState {
                at: open.editor.view.to_scene(open.pointer),
                selected: open.editor.selection.len(),
            })
    }
}

fn drawing_menu(menu: PopupMenu, shell: WeakEntity<Shell>, state: MenuState) -> PopupMenu {
    let run = |label: &'static str, shell: &WeakEntity<Shell>, run: fn(&mut Editor, Pt)| {
        let shell = shell.clone();
        PopupMenuItem::new(label).on_click(move |_, window, cx| {
            let _ = shell.update(cx, |this, cx| {
                this.drawing_command(|ed| run(ed, state.at), window, cx);
            });
        })
    };
    let mut menu = menu
        .item(run("Insert start", &shell, |ed, at| {
            ed.insert_stencil(Stencil::Start, at);
        }))
        .item(run("Insert step", &shell, |ed, at| {
            ed.insert_stencil(Stencil::Step, at);
        }))
        .item(run("Insert decision", &shell, |ed, at| {
            ed.insert_stencil(Stencil::Decision, at);
        }))
        .item(run("Insert class box", &shell, |ed, at| {
            ed.insert_stencil(Stencil::Class, at);
        }))
        .item(run("Insert actor", &shell, |ed, at| {
            ed.insert_stencil(Stencil::Actor, at);
        }))
        .separator();
    if state.selected >= 2 {
        menu = menu
            .item(run("Align left", &shell, |ed, _| ed.align(Align::Left)))
            .item(run("Align centre", &shell, |ed, _| {
                ed.align(Align::CenterX)
            }))
            .item(run("Align right", &shell, |ed, _| ed.align(Align::Right)))
            .item(run("Align top", &shell, |ed, _| ed.align(Align::Top)))
            .item(run("Align middle", &shell, |ed, _| {
                ed.align(Align::CenterY)
            }))
            .item(run("Align bottom", &shell, |ed, _| ed.align(Align::Bottom)));
    }
    if state.selected >= 3 {
        menu = menu
            .item(run("Distribute horizontally", &shell, |ed, _| {
                ed.distribute(true)
            }))
            .item(run("Distribute vertically", &shell, |ed, _| {
                ed.distribute(false)
            }));
    }
    if state.selected >= 2 {
        menu = menu
            .item(run("Group", &shell, |ed, _| ed.group_selected()))
            .item(run("Ungroup", &shell, |ed, _| ed.ungroup_selected()))
            .separator();
    }
    menu.item(PopupMenuItem::new("Export as PNG").on_click({
        let shell = shell.clone();
        move |_, _, cx| {
            let _ = shell.update(cx, |this, cx| this.export_drawing_png(cx));
        }
    }))
    .separator()
    .item(run("Select all", &shell, |ed, _| ed.select_all()))
    .item(PopupMenuItem::new("Fit to window").on_click({
        let shell = shell.clone();
        move |_, window, cx| {
            let _ = shell.update(cx, |this, cx| {
                this.fit_drawing();
                window.focus(&this.focus, cx);
                cx.notify();
            });
        }
    }))
}

/// Everything the paint closure needs, copied out of the tab so it owns it.
struct Snapshot {
    elements: Elements,
    view: View,
    marquee: Option<Rect>,
    guides: Vec<app_draw::Guide>,
    handles: Vec<Pt>,
    selection_box: Option<Rect>,
    foreground: Hsla,
    background: Hsla,
    accent: Hsla,
    selected: BTreeSet<DrawId>,
    erasing: BTreeSet<DrawId>,
    tiles: Vec<Tile>,
    allow_tiles: bool,
    budget: usize,
}

fn stroke(width: f32) -> PathBuilder {
    PathBuilder::stroke(px(width)).with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        miter_limit: 4.0,
    }))
}

// shortcut: no path cache, so an outlined element costs about 8 us a frame (about 1,500
// outlined elements per 60 fps frame); elements under 12 px are swatches and cost little.
// Upgrade by caching tessellated paths per zoom when real drawings reach that size.
fn paint_drawing(snap: &Snapshot, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let zoom = snap.view.zoom;
    let to = |p: Pt| {
        point(
            bounds.origin.x + px((p.x - snap.view.origin.x) * zoom),
            bounds.origin.y + px((p.y - snap.view.origin.y) * zoom),
        )
    };
    let visible = Rect::new(
        snap.view.origin.x,
        snap.view.origin.y,
        f32::from(bounds.size.width) / zoom,
        f32::from(bounds.size.height) / zoom,
    );
    let indices = snap.elements.query(&visible);
    let tiled = snap.allow_tiles && indices.len() >= drawing_tiles::LIVE_MIN_VISIBLE;
    if tiled {
        let level = drawing_tiles::level_for_zoom(zoom);
        let (tx0, tx1, ty0, ty1) = drawing_tiles::tile_range(level, &visible);
        let target_count = ((tx1 - tx0 + 1).max(0) * (ty1 - ty0 + 1).max(0)) as usize;
        let target_tiles: Vec<&Tile> = snap
            .tiles
            .iter()
            .filter(|t| {
                t.key.level == level
                    && t.key.tx >= tx0
                    && t.key.tx <= tx1
                    && t.key.ty >= ty0
                    && t.key.ty <= ty1
            })
            .collect();
        let full = target_tiles.len() >= target_count;
        if !full {
            // A neighbouring level's tile, scaled, covers the gap while the right one
            // renders; live vectors are painted on top for anything still missing.
            for tile in &snap.tiles {
                if tile.key.level != level && (tile.key.level - level).abs() <= 2 {
                    let world = drawing_tiles::tile_rect(tile.key.level, tile.key.tx, tile.key.ty);
                    if world.intersects(&visible) {
                        paint_tile(tile, &world, &to, zoom, window);
                    }
                }
            }
        }
        for tile in &target_tiles {
            let world = drawing_tiles::tile_rect(level, tile.key.tx, tile.key.ty);
            paint_tile(tile, &world, &to, zoom, window);
        }
        let mut missing = Vec::new();
        if !full {
            for ty in ty0..=ty1 {
                for tx in tx0..=tx1 {
                    if !target_tiles.iter().any(|t| t.key.tx == tx && t.key.ty == ty) {
                        missing.push(drawing_tiles::tile_rect(level, tx, ty));
                    }
                }
            }
        }
        if full {
            // Tiles cover the screen: only selected elements and live text/labels remain.
            for &i in &indices {
                let element = &snap.elements[i];
                if snap.selected.contains(&element.id) {
                    paint_element(element, snap, &to, true, window, cx);
                }
            }
            for &i in &indices {
                let element = &snap.elements[i];
                if element.kind == Kind::Text {
                    let color = color_of(element.stroke_index(), snap.foreground);
                    paint_text(
                        element, element.x, element.y, false, color, zoom, &to, window, cx,
                    );
                } else if element.has_label() {
                    let c = element.bounds().center();
                    let color = color_of(element.stroke_index(), snap.foreground);
                    paint_text(element, c.x, c.y, true, color, zoom, &to, window, cx);
                }
            }
        } else {
            let live: Vec<usize> = indices
                .iter()
                .copied()
                .filter(|&i| {
                    let e = &snap.elements[i];
                    e.kind == Kind::Text
                        || snap.selected.contains(&e.id)
                        || {
                            let b = e.painted_bounds();
                            missing.iter().any(|m| b.intersects(m))
                        }
                })
                .collect();
            let outlined = app_draw::select_outlined(
                &snap.elements,
                &live,
                zoom,
                &snap.selected,
                snap.budget,
            );
            for (pos, &i) in live.iter().enumerate() {
                paint_element(&snap.elements[i], snap, &to, outlined[pos], window, cx);
            }
            // Labels stay live on top of tiles (resvg glyphs differ from GPUI's).
            for &i in &indices {
                let element = &snap.elements[i];
                if element.has_label() {
                    let c = element.bounds().center();
                    let color = color_of(element.stroke_index(), snap.foreground);
                    paint_text(element, c.x, c.y, true, color, zoom, &to, window, cx);
                }
            }
        }
    } else {
        let outlined = app_draw::select_outlined(
            &snap.elements,
            &indices,
            zoom,
            &snap.selected,
            snap.budget,
        );
        for (pos, &i) in indices.iter().enumerate() {
            let element = &snap.elements[i];
            let detailed = outlined[pos];
            paint_element(element, snap, &to, detailed, window, cx);
            if detailed && element.has_label() {
                let c = element.bounds().center();
                let color = color_of(element.stroke_index(), snap.foreground);
                paint_text(element, c.x, c.y, true, color, zoom, &to, window, cx);
            }
        }
    }

    // The eraser tints what it is about to delete.
    for id in &snap.erasing {
        if let Some(element) = snap.elements.iter().find(|e| e.id == *id) {
            let b = element.painted_bounds();
            let corners = [
                to(Pt::new(b.x, b.y)),
                to(Pt::new(b.right(), b.y)),
                to(Pt::new(b.right(), b.bottom())),
                to(Pt::new(b.x, b.bottom())),
            ];
            let mut band = PathBuilder::fill();
            band.add_polygon(&corners, true);
            if let Ok(path) = band.build() {
                window.paint_path(path, snap.accent.opacity(0.18));
            }
            let mut edge = stroke(scale::HAIRLINE_PX);
            edge.add_polygon(&corners, true);
            if let Ok(path) = edge.build() {
                window.paint_path(path, snap.accent);
            }
        }
    }

    // Alignment guides run the length of the page while a drag is snapped.
    for guide in &snap.guides {
        let (from, to) = if guide.vertical {
            let x = (guide.at - snap.view.origin.x) * zoom;
            ((x, 0.0), (x, f32::from(bounds.size.height)))
        } else {
            let y = (guide.at - snap.view.origin.y) * zoom;
            ((0.0, y), (f32::from(bounds.size.width), y))
        };
        let mut line = stroke(scale::HAIRLINE_PX);
        line.add_polygon(
            &[
                point(bounds.origin.x + px(from.0), bounds.origin.y + px(from.1)),
                point(bounds.origin.x + px(to.0), bounds.origin.y + px(to.1)),
            ],
            false,
        );
        if let Ok(path) = line.build() {
            window.paint_path(path, snap.accent.opacity(0.7));
        }
    }

    // Selection: one box around everything, with a grip at each handle.
    if let Some(b) = snap.selection_box {
        let corners = [
            to(Pt::new(b.x, b.y)),
            to(Pt::new(b.right(), b.y)),
            to(Pt::new(b.right(), b.bottom())),
            to(Pt::new(b.x, b.bottom())),
        ];
        let mut outline = stroke(scale::HAIRLINE_PX);
        outline.add_polygon(&corners, true);
        if let Ok(path) = outline.build() {
            window.paint_path(path, snap.accent);
        }
    }
    for handle in &snap.handles {
        let centre = to(*handle);
        let half = px(HANDLE_SIZE_PX / 2.0);
        let outer = Bounds::new(
            point(centre.x - half, centre.y - half),
            gpui_kit::size(half * 2.0, half * 2.0),
        );
        window.paint_quad(fill(outer, snap.accent));
        let inner = Bounds::new(
            point(centre.x - half + px(1.5), centre.y - half + px(1.5)),
            gpui_kit::size(half * 2.0 - px(3.0), half * 2.0 - px(3.0)),
        );
        window.paint_quad(fill(inner, snap.background));
    }
    if let Some(m) = snap.marquee {
        let corners = [
            to(Pt::new(m.x, m.y)),
            to(Pt::new(m.right(), m.y)),
            to(Pt::new(m.right(), m.bottom())),
            to(Pt::new(m.x, m.bottom())),
        ];
        let mut band = PathBuilder::fill();
        band.add_polygon(&corners, true);
        if let Ok(path) = band.build() {
            window.paint_path(path, snap.accent.opacity(0.1));
        }
        let mut edge = stroke(scale::HAIRLINE_PX);
        edge.add_polygon(&corners, true);
        if let Ok(path) = edge.build() {
            window.paint_path(path, snap.accent);
        }
    }
}

fn paint_tile(
    tile: &Tile,
    world: &Rect,
    to: &impl Fn(Pt) -> Point<Pixels>,
    zoom: f32,
    window: &mut Window,
) {
    let px_size = world.w * zoom;
    let bounds = Bounds::new(
        to(Pt::new(world.x, world.y)),
        gpui_kit::size(px(px_size), px(px_size)),
    );
    let pad = drawing_tiles::OVERLAP_PX as f32 / drawing_tiles::scale_of_level(tile.key.level);
    let region = world.inflate(pad);
    let image_size = region.w * zoom;
    let image_bounds = Bounds::new(
        to(Pt::new(region.x, region.y)),
        gpui_kit::size(px(image_size), px(image_size)),
    );
    let _ = window.paint_image(
        bounds,
        image_bounds,
        gpui_kit::Corners::default(),
        std::sync::Arc::clone(&tile.image),
        0,
        false,
    );
}

fn stroke_for(e: &Element, zoom: f32) -> PathBuilder {
    let width = (e.stroke() * zoom).max(1.0);
    let builder = stroke(width);
    if let Some((a, b)) = e.dash_pattern() {
        builder.dash_array(&[px(a * zoom), px(b * zoom)])
    } else {
        builder
    }
}

fn paint_hatch(
    e: &Element,
    zoom: f32,
    to: &impl Fn(Pt) -> Point<Pixels>,
    color: Hsla,
    window: &mut Window,
) {
    let segs = app_draw::hatch_segments(e);
    if segs.is_empty() {
        return;
    }
    let mut path = stroke(zoom.max(1.0));
    for (a, b) in segs {
        path.add_polygon(&[to(a), to(b)], false);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn paint_head(
    shape: app_draw::HeadShape,
    color: Hsla,
    width: f32,
    to: &impl Fn(Pt) -> Point<Pixels>,
    window: &mut Window,
) {
    match shape {
        app_draw::HeadShape::Open([a, tip, b]) => {
            let mut line = stroke(width);
            line.add_polygon(&[to(a), to(tip), to(b)], false);
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
        }
        app_draw::HeadShape::Triangle([tip, a, b]) => {
            let mut area = PathBuilder::fill();
            area.add_polygon(&[to(tip), to(a), to(b)], true);
            if let Ok(path) = area.build() {
                window.paint_path(path, color);
            }
        }
        app_draw::HeadShape::Dot(c, r) => {
            let steps = 16;
            let ring: Vec<Point<Pixels>> = (0..steps)
                .map(|k| {
                    let a = k as f32 / steps as f32 * std::f32::consts::TAU;
                    to(Pt::new(c.x + r * a.cos(), c.y + r * a.sin()))
                })
                .collect();
            let mut area = PathBuilder::fill();
            area.add_polygon(&ring, true);
            if let Ok(path) = area.build() {
                window.paint_path(path, color);
            }
        }
        app_draw::HeadShape::Bar([a, b]) => {
            let mut line = stroke(width);
            line.add_polygon(&[to(a), to(b)], false);
            if let Ok(path) = line.build() {
                window.paint_path(path, color);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_element(
    e: &Element,
    snap: &Snapshot,
    to: &impl Fn(Pt) -> Point<Pixels>,
    detailed: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let zoom = snap.view.zoom;
    let stroke_idx = e.stroke_index();
    let bg_idx = e.bg_index();
    let color = color_of(stroke_idx, snap.foreground);
    let bg = color_of(bg_idx, snap.foreground);
    let opacity = e.opacity_alpha();
    let width = (e.stroke() * zoom).max(1.0);
    let b = e.bounds();
    // Level of detail: below a pixel there is nothing to see, and tessellating thousands
    // of specks is what makes a fully zoomed-out page slow.
    let extent = b.w.max(b.h) * zoom;
    if e.kind != Kind::Text {
        if extent < MIN_VISIBLE_PX {
            return;
        }
        // Zoomed far out, a shape is a speck; over the outline budget the rest of the
        // visible shapes become swatches too. Both cost a quad instead of a tessellated
        // path (whose vertices GPUI keeps for the frame, most of a big page's memory).
        if extent < SWATCH_PX || !detailed {
            let top_left = to(Pt::new(b.x, b.y));
            let swatch = Bounds::new(
                top_left,
                gpui_kit::size(px((b.w * zoom).max(1.0)), px((b.h * zoom).max(1.0))),
            );
            let base = if stroke_idx == TRANSPARENT { bg } else { color };
            let alpha = if e.fill { 0.55 } else { 0.4 } * opacity;
            window.paint_quad(fill(swatch, base.opacity(alpha)));
            return;
        }
    }
    match e.kind {
        Kind::Rect | Kind::Diamond | Kind::Ellipse => {
            let ring: Vec<Point<Pixels>> = match e.kind {
                Kind::Rect if e.corner_radius() > 0.0 => {
                    let r = e.corner_radius();
                    // Four quarter circles, a few segments each, going round the box.
                    let corners = [
                        (b.right() - r, b.y + r, -90.0_f32),
                        (b.right() - r, b.bottom() - r, 0.0),
                        (b.x + r, b.bottom() - r, 90.0),
                        (b.x + r, b.y + r, 180.0),
                    ];
                    corners
                        .iter()
                        .flat_map(|&(cx, cy, start)| {
                            (0..=6).map(move |k| {
                                let a = (start + k as f32 * 15.0).to_radians();
                                (cx + r * a.cos(), cy + r * a.sin())
                            })
                        })
                        .map(|(x, y)| to(Pt::new(x, y)))
                        .collect()
                }
                Kind::Rect => vec![
                    to(Pt::new(b.x, b.y)),
                    to(Pt::new(b.right(), b.y)),
                    to(Pt::new(b.right(), b.bottom())),
                    to(Pt::new(b.x, b.bottom())),
                ],
                Kind::Diamond => {
                    let c = b.center();
                    vec![
                        to(Pt::new(c.x, b.y)),
                        to(Pt::new(b.right(), c.y)),
                        to(Pt::new(c.x, b.bottom())),
                        to(Pt::new(b.x, c.y)),
                    ]
                }
                _ => {
                    let c = b.center();
                    let (rx, ry) = (b.w / 2.0, b.h / 2.0);
                    let steps = (((rx + ry) * zoom / 4.0) as usize).clamp(8, 96);
                    (0..steps)
                        .map(|k| {
                            let a = k as f32 / steps as f32 * std::f32::consts::TAU;
                            to(Pt::new(c.x + rx * a.cos(), c.y + ry * a.sin()))
                        })
                        .collect()
                }
            };
            if e.fill && !e.is_hatched() && bg_idx != TRANSPARENT {
                let mut area = PathBuilder::fill();
                area.add_polygon(&ring, true);
                if let Ok(path) = area.build() {
                    window.paint_path(path, bg.opacity(app_draw::FILL_ALPHA * opacity));
                }
            }
            if e.is_hatched() && bg_idx != TRANSPARENT {
                paint_hatch(e, zoom, to, bg.opacity(opacity), window);
            }
            if stroke_idx != TRANSPARENT {
                let mut outline = stroke_for(e, zoom);
                outline.add_polygon(&ring, true);
                if let Ok(path) = outline.build() {
                    window.paint_path(path, color.opacity(opacity));
                }
            }
        }
        Kind::Line | Kind::Arrow | Kind::Path => {
            if stroke_idx == TRANSPARENT {
                return;
            }
            // Points closer than a pixel to the last kept one draw the same line.
            let mut points: Vec<Point<Pixels>> = Vec::with_capacity(e.pts.len().min(64));
            for (i, p) in e.pts.iter().enumerate() {
                let at = to(*p);
                let last = i + 1 == e.pts.len();
                let far = points.last().is_none_or(|prev: &Point<Pixels>| {
                    f32::from((at.x - prev.x).abs() + (at.y - prev.y).abs()) >= MIN_SEGMENT_PX
                });
                if far || last {
                    points.push(at);
                }
            }
            let paint = color.opacity(opacity);
            if let [only] = points.as_slice() {
                // A dot: a short stroke with round caps.
                let mut dot = stroke_for(e, zoom);
                dot.add_polygon(&[*only, *only + point(px(0.01), px(0.0))], false);
                if let Ok(path) = dot.build() {
                    window.paint_path(path, paint);
                }
                return;
            }
            let legacy_heads = e.kind == Kind::Arrow && e.head_start.is_none() && e.head_end.is_none();
            let mut line = stroke_for(e, zoom);
            line.add_polygon(&points, false);
            if legacy_heads
                && let [.., from, tip] = e.pts.as_slice()
            {
                let [a, c] = app_draw::arrow_head(*from, *tip, e.stroke());
                line.add_polygon(&[to(a), to(*tip), to(c)], false);
            }
            if let Ok(path) = line.build() {
                window.paint_path(path, paint);
            }
            if e.kind == Kind::Arrow && !legacy_heads && e.pts.len() >= 2 {
                let n = e.pts.len();
                if let Some(shape) = app_draw::head_shape(
                    e.pts[n - 2],
                    e.pts[n - 1],
                    e.stroke(),
                    e.head_end_kind(),
                ) {
                    paint_head(shape, paint, width, to, window);
                }
                if let Some(shape) =
                    app_draw::head_shape(e.pts[1], e.pts[0], e.stroke(), e.head_start_kind())
                {
                    paint_head(shape, paint, width, to, window);
                }
            }
        }
        Kind::Text => paint_text(e, e.x, e.y, false, color, zoom, to, window, cx),
    }
}

/// Draw `e.text` line by line. A free text box starts at (`x`, `y`); a shape's label is
/// centred on that point.
#[allow(clippy::too_many_arguments)]
fn paint_text(
    e: &Element,
    x: f32,
    y: f32,
    centred: bool,
    color: Hsla,
    zoom: f32,
    to: &impl Fn(Pt) -> Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let font_px = e.font();
    // Text too small to read is skipped.
    if font_px * zoom < MIN_TEXT_PX {
        return;
    }
    let color = color.opacity(e.opacity_alpha());
    let font_size = px(font_px * zoom);
    let line_height = px(font_px * 1.25 * zoom);
    let theme = cx.theme();
    let font = match e.font_family.unwrap_or(FontFamily::Sans) {
        FontFamily::Sans => window.text_style().font(),
        FontFamily::Mono => gpui_kit::font(theme.mono_font_family.clone()),
        FontFamily::Serif => gpui_kit::font("serif"),
    };
    let lines: Vec<&str> = e.text.split('\n').collect();
    let top = if centred {
        y - lines.len() as f32 * font_px * 1.25 / 2.0
    } else {
        y
    };
    let align = e
        .text_align
        .unwrap_or(if centred { DrawAlign::Center } else { DrawAlign::Left });
    let anchor_x = if centred {
        let b = e.bounds();
        match align {
            DrawAlign::Left => b.x,
            DrawAlign::Center => x,
            DrawAlign::Right => b.right(),
        }
    } else {
        let w = app_draw::text_size(&e.text, font_px).0;
        match align {
            DrawAlign::Left => x,
            DrawAlign::Center => x + w / 2.0,
            DrawAlign::Right => x + w,
        }
    };
    for (i, text) in lines.into_iter().enumerate() {
        if text.is_empty() {
            continue;
        }
        let run = TextRun {
            len: text.len(),
            font: font.clone(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().shape_line(
            SharedString::from(text.to_owned()),
            font_size,
            &[run],
            None,
        );
        let mut origin = to(Pt::new(anchor_x, top + i as f32 * font_px * 1.25));
        match align {
            DrawAlign::Left => {}
            DrawAlign::Center => origin.x -= line.width() / 2.0,
            DrawAlign::Right => origin.x -= line.width(),
        }
        let _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
    }
}

/// What the shell tests read and drive; the tab's state is private to this module.
#[cfg(test)]
impl Shell {
    pub(super) fn drawing_editor(&mut self) -> Option<&mut Editor> {
        self.selected_open().map(|open| &mut open.editor)
    }

    pub(super) fn drawing_conflict(&self) -> Option<&'static str> {
        let open = self.selected.and_then(|i| self.drawing_at(i))?.open()?;
        open.conflict.map(|conflict| match conflict {
            Conflict::Outside => "outside",
            Conflict::Disk => "disk",
        })
    }

    pub(super) fn drawing_dirty(&self) -> bool {
        self.selected
            .and_then(|i| self.drawing_at(i))
            .and_then(DrawingTab::open)
            .is_some_and(OpenDrawing::dirty)
    }

    /// Confirm the open label box with `text`, as Enter in it does.
    pub(super) fn drawing_set_label_for_test(
        &mut self,
        id: DrawId,
        text: &str,
        cx: &mut Context<Self>,
    ) {
        if let Some(open) = self.selected_open() {
            if let Some(edit) = open.text.take() {
                let _ = edit;
            }
            open.editor.finish_text(id, text);
        }
        cx.notify();
    }

    pub(super) fn drawing_paths(&self) -> Vec<String> {
        self.tabs
            .iter()
            .filter_map(|tab| match tab {
                Tab::Drawing(d) => Some(d.path.clone()),
                _ => None,
            })
            .collect()
    }
}
