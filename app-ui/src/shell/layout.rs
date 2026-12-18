//! Window chrome: zoom, sidebar sizing and the panel layout.

use super::motion::ENTER;
use super::*;

impl Shell {
    /// The width in rems the main area has: the window less the rail and any sidebar.
    pub(super) fn main_measure(&self, window: &Window) -> f32 {
        let rem = f32::from(window.rem_size());
        let mut width = f32::from(window.viewport_size().width) / rem - scale::BAR;
        if self.layout.sidebar {
            width -= self.sidebar_width;
        }
        width
    }

    pub(super) fn editor_font_in(
        &mut self,
        _: &EditorFontIn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_editor_font_size(
            self.editor_font_size
                .saturating_add(app_runtime::Settings::EDITOR_FONT_SIZE_STEP),
            window,
            cx,
        );
    }

    pub(super) fn editor_font_out(
        &mut self,
        _: &EditorFontOut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_editor_font_size(
            self.editor_font_size
                .saturating_sub(app_runtime::Settings::EDITOR_FONT_SIZE_STEP),
            window,
            cx,
        );
    }

    pub(super) fn editor_font_reset(
        &mut self,
        _: &EditorFontReset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_editor_font_size(app_runtime::Settings::EDITOR_FONT_SIZE_DEFAULT, window, cx);
    }

    pub(super) fn set_editor_font_size(
        &mut self,
        size: u16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = clamp_editor_font_size(size);
        if size == self.editor_font_size {
            return;
        }
        self.editor_font_size = size;
        self.sync_editor_font(cx);
        window.refresh();
        let saved = self
            .app_paths
            .as_ref()
            .map(|paths| paths.save_editor_font_size(self.vault_root(), size));
        if let Some(Err(error)) = saved {
            tracing::warn!(%error, "editor font size changed, but settings.json was not updated");
            self.show_notice(
                Notice::danger(format!(
                    "Editor font size changed for now, but settings.json was not updated: {error}"
                )),
                cx,
            );
        }
        cx.notify();
    }

    /// Follow a vault's saved setting when switching vaults, without writing it back.
    pub(super) fn apply_editor_font_size(
        &mut self,
        size: u16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let size = clamp_editor_font_size(size);
        if size == self.editor_font_size {
            return;
        }
        self.editor_font_size = size;
        self.sync_editor_font(cx);
        window.refresh();
        cx.notify();
    }

    /// Keep the kit's mono token and math typesetting on the editor's text size.
    fn sync_editor_font(&mut self, cx: &mut Context<Self>) {
        let mono = px(self.editor_font_size as f32 * self.zoom);
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.mono_font_size = mono;
        });
        self.refresh_math_look(cx);
    }

    /// Editor body size in rem, so the window zoom scales it with everything else.
    pub(super) fn editor_text_rems(&self) -> f32 {
        f32::from(self.editor_font_size) / scale::BASE_PX
    }

    pub(super) fn zoom_in(&mut self, _: &ZoomIn, window: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(self.zoom + 0.1, window, cx);
    }

    pub(super) fn zoom_out(&mut self, _: &ZoomOut, window: &mut Window, cx: &mut Context<Self>) {
        self.set_zoom(self.zoom - 0.1, window, cx);
    }

    pub(super) fn zoom_reset(
        &mut self,
        _: &ZoomReset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_zoom(1.0, window, cx);
    }

    pub(super) fn set_zoom(&mut self, zoom: f32, window: &mut Window, cx: &mut Context<Self>) {
        let zoom = clamp_zoom(zoom);
        if (zoom - self.zoom).abs() < 0.001 {
            return;
        }
        self.zoom = zoom;
        self.rebuild_tree();
        let mono = px(self.editor_font_size as f32 * zoom);
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = mono;
        });
        window.set_rem_size(px(BASE_FONT_SIZE * zoom));
        self.refresh_math_look(cx);
        // Zoom changes the strip's item widths; the kit does not reveal again on a
        // layout change, so ask before the next prepaint measures the new sizes.
        if let Some(index) = self.selected {
            self.tab_scroll.scroll_to_item(index);
        }
        window.refresh();
        if let Some(path) = &self.zoom_path
            && let Err(error) = app_core::fs::write(path, format!("{zoom:.2}\n"))
        {
            tracing::warn!(%error, path = %path.display(), "could not save zoom");
        }
        cx.notify();
    }

    /// Follow the pointer's window x; the handle sits on the sidebar's outer edge.
    pub(super) fn resize_sidebar(
        &mut self,
        event: &DragMoveEvent<SidebarResize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rem = f32::from(window.rem_size());
        if rem <= 0. {
            return;
        }
        let x = match self.layout.sidebar_side {
            SidebarSide::Left => {
                f32::from(event.event.position.x) - f32::from(event.bounds.origin.x)
            }
            SidebarSide::Right => {
                f32::from(window.viewport_size().width) - f32::from(event.event.position.x)
            }
        };
        self.set_sidebar_width(x / rem, cx);
    }

    pub(super) fn set_sidebar_width(&mut self, width: f32, cx: &mut Context<Self>) {
        let width = clamp_sidebar_width(width);
        if (width - self.sidebar_width).abs() < 0.01 {
            return;
        }
        self.sidebar_width = width;
        // shortcut: one small state write per drag step; debounce if a slow
        // state directory makes it visible.
        if let Some(path) = &self.sidebar_width_path
            && let Err(error) = app_core::fs::write(path, format!("{width:.2}\n"))
        {
            tracing::warn!(%error, path = %path.display(), "could not save sidebar width");
        }
        cx.notify();
    }
}

pub(super) fn clamp_editor_font_size(size: u16) -> u16 {
    size.clamp(
        app_runtime::Settings::EDITOR_FONT_SIZE_MIN,
        app_runtime::Settings::EDITOR_FONT_SIZE_MAX,
    )
}

pub(super) fn clamp_zoom(zoom: f32) -> f32 {
    if !zoom.is_finite() {
        return 1.0;
    }
    (zoom.clamp(0.5, 2.0) * 10.0).round() / 10.0
}

pub(super) fn load_zoom(path: &Path) -> f32 {
    app_core::fs::read_to_string(path)
        .ok()
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map_or(1.0, clamp_zoom)
}

pub(super) fn clamp_sidebar_width(width: f32) -> f32 {
    if !width.is_finite() {
        return SIDEBAR_WIDTH;
    }
    width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

pub(super) fn load_sidebar_width(path: &Path) -> f32 {
    app_core::fs::read_to_string(path)
        .ok()
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map_or(SIDEBAR_WIDTH, clamp_sidebar_width)
}

/// Which edge the sidebar occupies. The content keeps the other side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SidebarSide {
    #[default]
    Left,
    Right,
}

/// Chrome the user can arrange: the VS Code model of regions that can be
/// hidden or moved without touching the content pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) sidebar: bool,
    pub(super) sidebar_side: SidebarSide,
    pub(super) status_bar: bool,
    /// Center note text on a readable measure instead of the full pane width.
    pub(super) readable_width: bool,
    /// The right panel (Backlinks and Outline) is open; it still hides on a view tab.
    pub(super) right_panel: bool,
    /// The drawing tab's properties inspector is shown.
    pub(super) props_open: bool,
    /// Mouse-wheel steps glide instead of jumping.
    pub(super) smooth_scroll: bool,
    /// Show the Markdown and SVG suffixes that filename labels normally hide.
    pub(super) show_extensions: bool,
    /// The Garden sways in the day's wind; off, it stands still.
    pub(super) garden_wind: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            sidebar: true,
            sidebar_side: SidebarSide::Left,
            status_bar: true,
            readable_width: true,
            right_panel: false,
            props_open: true,
            smooth_scroll: true,
            show_extensions: false,
            garden_wind: true,
        }
    }
}

impl Layout {
    pub(super) fn load(path: &Path) -> Self {
        app_core::fs::read_to_string(path)
            .ok()
            .map(|raw| Self::parse(&raw))
            .unwrap_or_default()
    }

    fn parse(raw: &str) -> Self {
        let mut layout = Self::default();
        for line in raw.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            match (key.trim(), value.trim()) {
                ("sidebar", value) => layout.sidebar = value != "0",
                ("status_bar", value) => layout.status_bar = value != "0",
                ("readable_width", value) => layout.readable_width = value != "0",
                ("right_panel", value) => layout.right_panel = value == "1",
                ("props_open", value) => layout.props_open = value != "0",
                ("smooth_scroll", value) => layout.smooth_scroll = value != "0",
                ("show_extensions", value) => layout.show_extensions = value == "1",
                ("garden_wind", value) => layout.garden_wind = value != "0",
                ("sidebar_side", "right") => layout.sidebar_side = SidebarSide::Right,
                ("sidebar_side", "left") => layout.sidebar_side = SidebarSide::Left,
                _ => {}
            }
        }
        layout
    }

    fn encode(self) -> String {
        let side = match self.sidebar_side {
            SidebarSide::Left => "left",
            SidebarSide::Right => "right",
        };
        format!(
            "sidebar={}\nstatus_bar={}\nreadable_width={}\nright_panel={}\nprops_open={}\nsmooth_scroll={}\nshow_extensions={}\ngarden_wind={}\nsidebar_side={side}\n",
            u8::from(self.sidebar),
            u8::from(self.status_bar),
            u8::from(self.readable_width),
            u8::from(self.right_panel),
            u8::from(self.props_open),
            u8::from(self.smooth_scroll),
            u8::from(self.show_extensions),
            u8::from(self.garden_wind),
        )
    }

    fn save(self, path: Option<&Path>) {
        let Some(path) = path else {
            return;
        };
        if let Err(error) = app_core::fs::write(path, self.encode()) {
            tracing::warn!(%error, path = %path.display(), "could not save layout");
        }
    }
}

impl Shell {
    /// Show or hide the sidebar from the View menu or the rail.
    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.layout.sidebar = !self.layout.sidebar;
        let seq = self.sidebar_motion.unwrap_or(0).wrapping_add(1);
        self.sidebar_motion = Some(seq);
        self.layout.save(self.layout_path.as_deref());
        if !self.layout.sidebar {
            // Keep the panel mounted at zero width until the collapse ends;
            // a reveal during it bumps the sequence and wins.
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(ENTER).await;
                this.update(cx, |this, cx| {
                    if this.sidebar_motion == Some(seq) {
                        this.sidebar_motion = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        cx.notify();
    }

    /// Show or hide the status bar from the View menu.
    pub(super) fn toggle_status_bar(&mut self, cx: &mut Context<Self>) {
        self.layout.status_bar = !self.layout.status_bar;
        self.layout.save(self.layout_path.as_deref());
        cx.notify();
    }

    /// Move the sidebar between the left and right edges.
    pub(super) fn toggle_sidebar_side(&mut self, cx: &mut Context<Self>) {
        self.layout.sidebar_side = match self.layout.sidebar_side {
            SidebarSide::Left => SidebarSide::Right,
            SidebarSide::Right => SidebarSide::Left,
        };
        self.layout.save(self.layout_path.as_deref());
        cx.notify();
    }

    /// Open or close the right panel. It loads what it shows when it opens.
    pub(super) fn toggle_right_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.layout.right_panel && !self.panel_fits(window) {
            self.show_notice(
                Notice::info("Widen the window to show the right panel."),
                cx,
            );
            return;
        }
        let fits = self.panel_fits(window);
        let was_visible = self.panel_visible() && fits;
        self.layout.right_panel = !self.layout.right_panel;
        self.layout.save(self.layout_path.as_deref());
        let now_visible = self.panel_visible() && fits;
        if was_visible || now_visible {
            let seq = self.right_panel_motion.unwrap_or(0).wrapping_add(1);
            self.right_panel_motion = Some(seq);
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(ENTER).await;
                this.update(cx, |this, cx| {
                    if this.right_panel_motion == Some(seq) {
                        this.right_panel_motion = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
        if self.panel == PanelTab::Backlinks {
            self.load_panel_backlinks(window, cx);
        }
        cx.notify();
    }

    /// Show or hide the drawing properties inspector from its header button or
    /// the palette. The choice persists for every drawing.
    pub(super) fn toggle_drawing_props(&mut self, cx: &mut Context<Self>) {
        self.layout.props_open = !self.layout.props_open;
        let seq = self.props_motion.unwrap_or(0).wrapping_add(1);
        self.props_motion = Some(seq);
        self.layout.save(self.layout_path.as_deref());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(ENTER).await;
            this.update(cx, |this, cx| {
                if this.props_motion == Some(seq) {
                    this.props_motion = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// Center note text on a readable measure, or use the full pane width.
    ///
    /// The measure changes line wrapping and scroll height, so the next frame
    /// must bring the active caret back into view.
    pub(super) fn toggle_readable_width(&mut self, cx: &mut Context<Self>) {
        self.layout.readable_width = !self.layout.readable_width;
        for tab in self.notes_mut() {
            tab.reveal_caret = true;
        }
        self.layout.save(self.layout_path.as_deref());
        cx.notify();
    }

    /// Glide mouse-wheel steps, or let them jump.
    pub(super) fn toggle_smooth_scroll(&mut self, cx: &mut Context<Self>) {
        self.layout.smooth_scroll = !self.layout.smooth_scroll;
        self.layout.save(self.layout_path.as_deref());
        cx.notify();
    }

    /// The Garden's wind on or off.
    pub(super) fn toggle_garden_wind(&mut self, cx: &mut Context<Self>) {
        self.layout.garden_wind = !self.layout.garden_wind;
        self.layout.save(self.layout_path.as_deref());
        cx.notify();
    }

    /// Show or hide the Markdown and SVG suffixes on filename labels.
    pub(super) fn toggle_show_extensions(&mut self, cx: &mut Context<Self>) {
        self.layout.show_extensions = !self.layout.show_extensions;
        self.rebuild_tree();
        self.layout.save(self.layout_path.as_deref());
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_round_trips_and_ignores_unknown_lines() {
        let layout = Layout {
            sidebar: false,
            sidebar_side: SidebarSide::Right,
            status_bar: false,
            readable_width: false,
            right_panel: true,
            props_open: false,
            smooth_scroll: false,
            show_extensions: true,
            garden_wind: false,
        };
        assert_eq!(Layout::parse(&layout.encode()), layout);
        assert_eq!(Layout::parse("nonsense\nsidebar=1\n"), Layout::default());
        // A file written before the readable-width key keeps the default.
        assert!(Layout::parse("sidebar=1\nstatus_bar=1\nsidebar_side=left\n").readable_width);
        assert!(!Layout::parse("readable_width=0\n").readable_width);
        // The panel is opt-in: a file from before it keeps it closed.
        assert!(!Layout::parse("sidebar=1\n").right_panel);
        // The drawing inspector is opt-out: an older file keeps it shown.
        assert!(Layout::parse("sidebar=1\n").props_open);
        assert!(!Layout::parse("props_open=0\n").props_open);
        // Smooth scrolling is opt-out: an older file keeps it on.
        assert!(Layout::parse("sidebar=1\n").smooth_scroll);
        // Showing extensions is opt-in: an older file keeps them hidden.
        assert!(!Layout::parse("sidebar=1\n").show_extensions);
        assert!(Layout::parse("show_extensions=1\n").show_extensions);
        // The Garden's wind is opt-out: an older file keeps it blowing.
        assert!(Layout::parse("sidebar=1\n").garden_wind);
        assert!(!Layout::parse("garden_wind=0\n").garden_wind);
    }
}
