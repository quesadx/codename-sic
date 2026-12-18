//! The application theme: Zed-like editor chrome, one accent.
//!
//! Everything is square but the raised buttons: the pinned design language is a code editor's, where
//! panels are flat fills separated by hairlines and chrome never competes with
//! the text. Surfaces are solid (no blur, no translucency) and the single
//! accent is reserved for state: focus, unsaved, today, selection text.

use std::borrow::Cow;

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::{App, Hsla, font, px, rgb};

/// The bundled IBM Plex Sans faces, so the app does not depend on system fonts.
const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-Bold.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-Italic.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-BoldItalic.ttf"),
];

/// The single accent colour in the dark theme (PRODUCT: one accent).
const ACCENT: u32 = 0x5b9dff;
/// The accent in the light theme, darkened to keep text contrast on white.
const ACCENT_LIGHT: u32 = 0x2b63d9;

/// The accent as text or a thin indicator, resolved for the active mode.
pub(crate) fn accent(theme: &Theme) -> Hsla {
    if theme.is_dark() {
        rgb(ACCENT).into()
    } else {
        rgb(ACCENT_LIGHT).into()
    }
}

/// The raised edge of a filled button, as the logo's tile, lit from above:
/// `(top, sides, bottom)`. Strong enough to read on the accent and danger fills
/// in both modes.
pub(crate) fn bevel(theme: &Theme) -> (Hsla, Hsla, Hsla) {
    // The sides darken a little rather than lighten: the primary fill is near-white
    // in dark mode, where a white highlight alone would vanish.
    let (top, side, bottom) = if theme.is_dark() {
        (0.35, 0.16, 0.38)
    } else {
        (0.45, 0.14, 0.30)
    };
    let black = |alpha: f32| rgb(0x000000).opacity(alpha).into();
    (
        rgb(0xffffff).opacity(top).into(),
        black(side),
        black(bottom),
    )
}

/// The Live editor's Markdown palette, derived from the active theme.
///
/// Zorite stores the palette per editor, so the theme toggle reinstalls this on
/// every open tab's editor.
pub(crate) fn syntax_style(cx: &App) -> zorite_editor::SyntaxStyle {
    let theme = cx.theme();
    let colors = &theme.colors;
    let soft = |color: Hsla| color.opacity(0.35);
    zorite_editor::SyntaxStyle {
        marker: colors.muted_foreground,
        // Code reads on its tinted fill in both modes; a yellow text colour failed
        // contrast on the light fill and was a second accent.
        code: colors.foreground,
        code_bg: soft(colors.input),
        link: colors.link,
        tag: colors.success,
        quote: colors.muted_foreground,
        alert_note: colors.info,
        alert_tip: colors.success,
        alert_important: colors.link,
        alert_warning: colors.warning,
        alert_caution: colors.danger,
        alert_icons: None,
        rule: colors.border,
        mark_bg: soft(colors.warning),
        block_label: None,
        block_label_gen: 0,
        block_ref_count: None,
        popover_bg: colors.popover,
        popover_border: colors.border,
        popover_fg: colors.popover_foreground,
        popover_hover: soft(colors.accent),
        popover_divider: colors.border,
        popover_danger: colors.danger,
        mono: font(theme.mono_font_family.clone()),
        property_icon: None,
    }
}

pub fn init(cx: &mut App, preference: app_runtime::Theme) {
    let fonts = FONTS.iter().map(|font| Cow::Borrowed(*font)).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        tracing::warn!(%error, "could not load the bundled IBM Plex Sans fonts");
    }
    apply(cx, preference);
}

/// Switch the mode and reinstall ksic's palette for it.
pub fn apply(cx: &mut App, preference: app_runtime::Theme) {
    let mode = match preference {
        app_runtime::Theme::Dark => ThemeMode::Dark,
        app_runtime::Theme::Light => ThemeMode::Light,
    };
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        // One family everywhere; bundle version 1.3.6 (OFL-1.1, see app-ui/assets/fonts).
        theme.font_family = "IBM Plex Sans".into();
        theme.mono_font_family = "IBM Plex Sans".into();
        // The shell rescales both sizes for zoom and the editor font setting.
        theme.mono_font_size = px(crate::scale::BASE_MONO_PX);
        // Sharp corners everywhere; only `format::raised` buttons round, by hand.
        theme.radius = px(0.);
        theme.radius_lg = px(0.);
        theme.window_radius = px(0.);
        theme.shadow = false;
        // Focus is a tinted border; an outside ring would double it.
        theme.focus_ring = false;

        let accent = accent(theme);
        if mode.is_dark() {
            // A dark gray, not near-black: each layer steps up from the tab and
            // status bars, so panels read as separate surfaces and the hairlines
            // between them stay visible.
            let text = rgb(0xe4e6ec).into();
            let hairline = rgb(0x3d414a);
            let colors = &mut theme.colors;
            colors.background = rgb(0x24272e).into();
            colors.foreground = text;
            colors.sidebar = rgb(0x1b1e24).into();
            colors.sidebar_foreground = text;
            colors.sidebar_border = hairline.into();
            colors.sidebar_accent = rgb(0x2b2e35).into();
            colors.sidebar_accent_foreground = text;
            colors.border = hairline.into();
            colors.input = rgb(0x4d515b).into();
            colors.muted = rgb(0x2b2e35).into();
            colors.muted_foreground = rgb(0xa6acb8).into();
            colors.list = rgb(0x24272e).into();
            colors.list_hover = rgb(0x2b2e35).into();
            colors.list_active = rgb(0x363a43).into();
            colors.list_active_border = accent;
            colors.list_highlight_foreground = accent;
            colors.popover = rgb(0x2e3139).into();
            colors.popover_foreground = text;
            // `accent` is a background token in this kit (selected rows); the
            // bright blue stays on `ring`, `caret` and explicit indicators.
            colors.accent = rgb(0x363a43).into();
            colors.accent_foreground = text;
            colors.selection = rgb(0x35547f).into();
            colors.caret = accent;
            colors.ring = accent;
            colors.link = rgb(0x8ab8ff).into();
            colors.danger_foreground = rgb(0xf07178).into();
            colors.scrollbar = rgb(0x24272e).into();
            colors.scrollbar_thumb = rgb(0x444852).into();
            colors.scrollbar_thumb_hover = rgb(0x5b606b).into();
            colors.tab_bar = rgb(0x15171b).into();
            colors.tab = rgb(0x15171b).into();
            colors.tab_active = rgb(0x24272e).into();
            colors.tab_active_foreground = text;
            colors.title_bar = rgb(0x15171b).into();
            colors.title_bar_border = hairline.into();
            colors.status_bar = rgb(0x15171b).into();
            colors.status_bar_border = hairline.into();
            colors.window_border = hairline.into();
            colors.overlay = gpui_kit::hsla(0., 0., 0., 0.45);
        } else {
            let text = rgb(0x21242a).into();
            let colors = &mut theme.colors;
            colors.background = rgb(0xfcfcfd).into();
            colors.foreground = text;
            colors.sidebar = rgb(0xf2f2f4).into();
            colors.sidebar_foreground = text;
            colors.sidebar_border = rgb(0xd9dbe0).into();
            colors.sidebar_accent = rgb(0xe6e8ec).into();
            colors.sidebar_accent_foreground = text;
            colors.border = rgb(0xd9dbe0).into();
            colors.input = rgb(0xc9ccd2).into();
            colors.muted = rgb(0xeceef1).into();
            colors.muted_foreground = rgb(0x646a74).into();
            colors.list = rgb(0xfcfcfd).into();
            colors.list_hover = rgb(0xeceef1).into();
            colors.list_active = rgb(0xe4e7ec).into();
            colors.list_active_border = accent;
            colors.list_highlight_foreground = accent;
            colors.popover = rgb(0xffffff).into();
            colors.popover_foreground = text;
            colors.accent = rgb(0xe4e7ec).into();
            colors.accent_foreground = text;
            colors.selection = rgb(0xbcd4f7).into();
            colors.caret = accent;
            colors.ring = accent;
            colors.link = accent;
            colors.danger_foreground = rgb(0xc0392b).into();
            colors.scrollbar = rgb(0xfcfcfd).into();
            colors.scrollbar_thumb = rgb(0xc3c6cc).into();
            colors.scrollbar_thumb_hover = rgb(0xa8acb4).into();
            colors.tab_bar = rgb(0xf2f2f4).into();
            colors.tab = rgb(0xf2f2f4).into();
            colors.tab_active = rgb(0xfcfcfd).into();
            colors.tab_active_foreground = text;
            colors.title_bar = rgb(0xf2f2f4).into();
            colors.title_bar_border = rgb(0xd9dbe0).into();
            colors.status_bar = rgb(0xf2f2f4).into();
            colors.status_bar_border = rgb(0xd9dbe0).into();
            colors.window_border = rgb(0xd9dbe0).into();
            colors.overlay = gpui_kit::hsla(0., 0., 0., 0.2);
        }
        // Ghost buttons (the pane rail, menus) hover and select in the palette's
        // row fills; the kit's neutral defaults leave the gray ramp.
        theme.tokens.secondary_hover = theme.colors.list_hover.into();
        theme.tokens.secondary_active = theme.colors.list_active.into();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn one_bundled_font_and_the_editor_match_the_ui_size(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx, app_runtime::Theme::Dark);
            let theme = cx.theme();
            assert_eq!(theme.font_family.as_ref(), "IBM Plex Sans");
            assert_eq!(theme.mono_font_family.as_ref(), "IBM Plex Sans");
            // The rem base is 16; the UI roles step down to 14 and 12 through
            // `text_sm` / `text_xs`, and the editor reads at the same 14.
            assert_eq!(theme.font_size, px(crate::scale::BASE_PX));
            assert_eq!(theme.mono_font_size, px(crate::scale::BASE_MONO_PX));
            assert_eq!(
                crate::scale::BASE_MONO_PX,
                crate::scale::BASE_PX * crate::scale::NOTE_TEXT
            );
        });
    }
}
