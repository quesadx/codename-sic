//! The application theme: dark with one accent, on top of gpui-component.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, rgb};

/// The single accent colour (PRODUCT: one accent).
pub(crate) const ACCENT: u32 = 0x5b9dff;

pub fn init(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        let accent = rgb(ACCENT).into();
        theme.colors.primary = accent;
        theme.colors.accent = accent;
        theme.colors.sidebar_primary = accent;
    });
}
