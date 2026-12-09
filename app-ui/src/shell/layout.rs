//! Window chrome: zoom, sidebar sizing and the panel layout.

use super::*;

impl Shell {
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
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = px(BASE_MONO_SIZE * zoom);
        });
        window.set_rem_size(px(BASE_FONT_SIZE * zoom));
        window.refresh();
        if let Some(path) = &self.zoom_path
            && let Err(error) = std::fs::write(path, format!("{zoom:.2}\n"))
        {
            tracing::warn!(%error, path = %path.display(), "could not save zoom");
        }
        cx.notify();
    }

    /// Follow the pointer's window x; the sidebar starts at the left edge.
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
        let x = f32::from(event.event.position.x) - f32::from(event.bounds.origin.x);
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
            && let Err(error) = std::fs::write(path, format!("{width:.2}\n"))
        {
            tracing::warn!(%error, path = %path.display(), "could not save sidebar width");
        }
        cx.notify();
    }
}

pub(super) fn clamp_zoom(zoom: f32) -> f32 {
    if !zoom.is_finite() {
        return 1.0;
    }
    (zoom.clamp(0.5, 2.0) * 10.0).round() / 10.0
}

pub(super) fn load_zoom(path: &Path) -> f32 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map(clamp_zoom)
        .unwrap_or(1.0)
}

pub(super) fn clamp_sidebar_width(width: f32) -> f32 {
    if !width.is_finite() {
        return SIDEBAR_WIDTH;
    }
    width.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

pub(super) fn load_sidebar_width(path: &Path) -> f32 {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map(clamp_sidebar_width)
        .unwrap_or(SIDEBAR_WIDTH)
}
