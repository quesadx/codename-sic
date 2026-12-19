//! The application theme: Zed-like editor chrome, one accent.
//!
//! Everything is square but the raised buttons: the pinned design language is a code editor's, where
//! panels are flat fills separated by hairlines and chrome never competes with
//! the text. Surfaces are solid (no blur, no translucency) and the single
//! accent is reserved for state: focus, unsaved, today, selection text.

pub(crate) mod scheme;
pub(crate) mod user;

use std::borrow::Cow;
use std::path::PathBuf;

use gpui_kit::component::{ActiveTheme as _, Theme, ThemeMode};
use gpui_kit::{App, Global, Hsla, font, px, rgb};

use scheme::{Palette, Rgb, Scheme};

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

/// The accent as text or a thin indicator. Every theme, built in or a scheme, paints
/// its focus ring in it, so the ring is the one place to read it.
pub(crate) fn accent(theme: &Theme) -> Hsla {
    theme.colors.ring
}

/// The built-in themes' accent for a mode.
pub(crate) fn builtin_accent(dark: bool) -> Hsla {
    rgb(if dark { ACCENT } else { ACCENT_LIGHT }).into()
}

/// ksic's own two themes as schemes, for the picker's swatches and as the starting
/// point of a theme file. The themes themselves are hand-tuned in `install_builtin`;
/// these are their hues, not a rule that rebuilds them.
pub(crate) fn builtin_scheme(dark: bool) -> Scheme {
    let hex = |value: u32| [(value >> 16) as u8, (value >> 8) as u8, value as u8];
    // Page, chrome, selection, quiet text, text, red, yellow, green, cyan, blue, magenta.
    let colors = if dark {
        [
            0x24272e, 0x1b1e24, 0x35547f, 0xa6acb8, 0xe4e6ec, 0xf07178, 0xe5c07b, 0x98c379,
            0x56b6c2, ACCENT, 0xc792ea,
        ]
    } else {
        [
            0xfcfcfd,
            0xf2f2f4,
            0xbcd4f7,
            0x646a74,
            0x21242a,
            0xc0392b,
            0xb7791f,
            0x2f855a,
            0x0f7c8a,
            ACCENT_LIGHT,
            0x8e44ad,
        ]
    };
    Scheme {
        id: if dark { "dark" } else { "light" }.to_owned(),
        name: if dark { "ksic dark" } else { "ksic light" }.to_owned(),
        colors: colors.map(hex),
    }
}

/// The theme in force, so a menu can check it and a preview can put it back.
struct ActiveChoice(app_runtime::Theme);

impl Global for ActiveChoice {}

pub(crate) fn active(cx: &App) -> app_runtime::Theme {
    cx.try_global::<ActiveChoice>()
        .map(|active| active.0.clone())
        .unwrap_or_default()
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

/// Register the bundled IBM Plex Sans faces. Before `gpui_kit::init`, whose monospace
/// probe resolves a family and needs one font to fall back on.
pub(crate) fn load_fonts(cx: &mut App) {
    let fonts = FONTS.iter().map(|font| Cow::Borrowed(*font)).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        tracing::warn!(%error, "could not load the bundled IBM Plex Sans fonts");
    }
}

/// Apply the saved theme. A named theme looks first in the
/// user's folders (`dirs`), then in the bundled set; one found nowhere is `dark`.
pub(crate) fn init(cx: &mut App, preference: &app_runtime::Theme, dirs: &[PathBuf]) {
    let user = match preference {
        app_runtime::Theme::Named(id) => user::find(dirs, id),
        _ => None,
    };
    apply(cx, preference, user.as_ref());
}

/// Switch the theme and reinstall ksic's palette for it. `user` is the scheme a
/// `Named` choice stands for when it is a user's file; without it the bundled set is
/// searched. Returns what is now in force, which is `Dark` for a name nobody knows.
pub(crate) fn apply(
    cx: &mut App,
    preference: &app_runtime::Theme,
    user: Option<&Scheme>,
) -> app_runtime::Theme {
    let found = match preference {
        app_runtime::Theme::Named(id) => user
            .cloned()
            .or_else(|| scheme::find_bundled(id))
            .or_else(|| {
                tracing::warn!(theme = %id, "unknown theme; using dark");
                None
            }),
        _ => None,
    };
    let chosen = match (&found, preference) {
        (None, app_runtime::Theme::Named(_)) => app_runtime::Theme::Dark,
        _ => preference.clone(),
    };
    match found {
        Some(scheme) => install_scheme(cx, &scheme),
        None => install_builtin(cx, chosen == app_runtime::Theme::Dark),
    }
    cx.set_global(ActiveChoice(chosen.clone()));
    chosen
}

/// The settings every theme shares: one font family, square corners, no shadow.
fn common(theme: &mut Theme) {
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
}

/// Ghost buttons (the pane rail, menus) hover and select in the palette's row fills;
/// the kit's neutral defaults leave the gray ramp.
fn ghost_fills(theme: &mut Theme) {
    theme.tokens.secondary_hover = theme.colors.list_hover.into();
    theme.tokens.secondary_active = theme.colors.list_active.into();
}

fn color(color: Rgb) -> Hsla {
    rgb((u32::from(color[0]) << 16) | (u32::from(color[1]) << 8) | u32::from(color[2])).into()
}

/// A scheme's palette, written into every colour role the UI or the kit's components
/// read. Nothing is left to the kit's neutral defaults, so no stock gray or blue
/// shows through on any scheme.
fn install_scheme(cx: &mut App, scheme: &Scheme) {
    let p = scheme::derive(scheme);
    Theme::change(
        if p.dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    Theme::update(cx, |theme| {
        common(theme);
        paint(&mut theme.colors, &p);
        ghost_fills(theme);
    });
}

fn paint(colors: &mut gpui_kit::component::ThemeColor, p: &Palette) {
    use scheme::mix;
    let (bg, text, accent) = (p.background, p.text, p.accent);
    let toward_bg = |c: Rgb, t: f32| color(mix(c, bg, t));
    let alpha = |c: Rgb, a: f32| color(c).opacity(a);

    colors.background = color(bg);
    colors.foreground = color(text);
    colors.border = color(p.border);
    colors.input = color(p.input);
    colors.muted = color(p.hover);
    colors.muted_foreground = color(p.muted_text);
    colors.accordion = color(bg);
    colors.group_box = color(p.hover);
    colors.group_box_foreground = color(text);
    colors.skeleton = color(p.hover);
    colors.description_list_label = color(p.hover);
    colors.description_list_label_foreground = color(p.muted_text);

    // Rows and lists.
    colors.list = color(bg);
    colors.list_even = color(bg);
    colors.list_head = color(p.chrome);
    colors.list_hover = color(p.hover);
    colors.list_active = color(p.active);
    colors.list_active_border = color(accent);
    colors.list_highlight_foreground = color(accent);
    // `accent` is a background token in this kit (selected rows); the colour
    // accent stays on `ring`, `caret` and explicit indicators.
    colors.accent = color(p.active);
    colors.accent_foreground = color(text);
    colors.popover = color(p.popover);
    colors.popover_foreground = color(text);
    colors.selection = color(p.selection);
    colors.caret = color(accent);
    colors.ring = color(accent);
    colors.link = color(accent);
    colors.link_hover = color(accent);
    colors.link_active = color(accent);
    colors.drag_border = alpha(accent, 0.65);
    colors.drop_target = alpha(accent, 0.2);

    // Chrome.
    colors.sidebar = color(p.chrome);
    colors.sidebar_foreground = color(text);
    colors.sidebar_border = color(p.border);
    colors.sidebar_accent = color(p.chrome_hover);
    colors.sidebar_accent_foreground = color(text);
    colors.sidebar_primary = color(p.primary);
    colors.sidebar_primary_foreground = color(p.on_primary);
    colors.tab_bar = color(p.chrome);
    colors.tab_bar_segmented = color(p.chrome);
    colors.tab = color(p.chrome);
    colors.tab_active = color(bg);
    colors.tab_active_foreground = color(text);
    colors.tab_foreground = color(p.muted_text);
    colors.title_bar = color(p.chrome);
    colors.title_bar_border = color(p.border);
    colors.status_bar = color(p.chrome);
    colors.status_bar_border = color(p.border);
    colors.window_border = color(p.border);
    colors.scrollbar = color(bg);
    colors.scrollbar_thumb = color(p.thumb);
    colors.scrollbar_thumb_hover = color(p.thumb_hover);
    colors.overlay = gpui_kit::hsla(0., 0., 0., if p.dark { 0.45 } else { 0.2 });

    // The filled button is the text colour with the page colour on it, as in the
    // built-in themes.
    colors.primary = color(p.primary);
    colors.primary_foreground = color(p.on_primary);
    colors.primary_hover = toward_bg(p.primary, 0.1);
    colors.primary_active = toward_bg(p.primary, 0.2);
    colors.button_primary = colors.primary;
    colors.button_primary_foreground = colors.primary_foreground;
    colors.button_primary_hover = colors.primary_hover;
    colors.button_primary_active = colors.primary_active;
    colors.progress_bar = color(p.primary);
    colors.slider_bar = color(p.primary);
    colors.slider_thumb = color(bg);
    colors.switch = color(p.input);
    colors.switch_thumb = color(bg);
    colors.secondary = color(p.hover);
    colors.secondary_hover = color(p.active);
    colors.secondary_active = color(p.active);
    colors.secondary_foreground = color(text);
    colors.button_secondary = colors.secondary;
    colors.button_secondary_hover = colors.secondary_hover;
    colors.button_secondary_active = colors.secondary_active;
    colors.button_secondary_foreground = colors.secondary_foreground;
    colors.button = color(p.hover);
    colors.button_hover = color(p.active);
    colors.button_active = color(p.active);
    colors.button_foreground = color(text);

    // Status colours: text-safe, with the kit's tinted-fill buttons over them.
    for (fill, c) in [
        (&mut colors.danger, p.danger),
        (&mut colors.success, p.success),
        (&mut colors.warning, p.warning),
        (&mut colors.info, p.info),
    ] {
        *fill = color(c);
    }
    colors.danger_foreground = color(p.danger);
    colors.danger_hover = toward_bg(p.danger, 0.1);
    colors.danger_active = toward_bg(p.danger, 0.2);
    colors.success_foreground = color(p.on_primary);
    colors.success_hover = toward_bg(p.success, 0.1);
    colors.success_active = toward_bg(p.success, 0.2);
    colors.warning_foreground = color(p.on_primary);
    colors.warning_hover = toward_bg(p.warning, 0.1);
    colors.warning_active = toward_bg(p.warning, 0.2);
    colors.info_foreground = color(p.on_primary);
    colors.info_hover = toward_bg(p.info, 0.1);
    colors.info_active = toward_bg(p.info, 0.2);
    colors.button_danger = alpha(p.danger, 0.2);
    colors.button_danger_hover = alpha(p.danger, 0.3);
    colors.button_danger_active = alpha(p.danger, 0.4);
    colors.button_danger_foreground = color(p.danger);
    colors.button_success = alpha(p.success, 0.2);
    colors.button_success_hover = alpha(p.success, 0.3);
    colors.button_success_active = alpha(p.success, 0.4);
    colors.button_success_foreground = color(p.success);
    colors.button_warning = alpha(p.warning, 0.2);
    colors.button_warning_hover = alpha(p.warning, 0.3);
    colors.button_warning_active = alpha(p.warning, 0.4);
    colors.button_warning_foreground = color(p.warning);
    colors.button_info = alpha(p.info, 0.2);
    colors.button_info_hover = alpha(p.info, 0.3);
    colors.button_info_active = alpha(p.info, 0.4);
    colors.button_info_foreground = color(p.info);

    // The scheme's own hues: the Garden's flowers and foliage, charts.
    colors.red = color(p.red);
    colors.red_light = color(Palette::light(p.red));
    colors.green = color(p.green);
    colors.green_light = color(Palette::light(p.green));
    colors.blue = color(p.blue);
    colors.blue_light = color(Palette::light(p.blue));
    colors.yellow = color(p.yellow);
    colors.yellow_light = color(Palette::light(p.yellow));
    colors.magenta = color(p.magenta);
    colors.magenta_light = color(Palette::light(p.magenta));
    colors.cyan = color(p.cyan);
    colors.cyan_light = color(Palette::light(p.cyan));
    colors.chart_1 = color(mix(p.blue, [255, 255, 255], 0.4));
    colors.chart_2 = color(mix(p.blue, [255, 255, 255], 0.2));
    colors.chart_3 = color(p.blue);
    colors.chart_4 = color(mix(p.blue, [0, 0, 0], 0.2));
    colors.chart_5 = color(mix(p.blue, [0, 0, 0], 0.4));
    colors.chart_bullish = color(p.green);
    colors.chart_bearish = color(p.red);
    colors.chart_grid = alpha(p.border, 0.6);

    // Tables.
    colors.table = color(bg);
    colors.table_even = color(bg);
    colors.table_head = color(p.chrome);
    colors.table_head_foreground = color(p.muted_text);
    colors.table_foot = color(p.chrome);
    colors.table_foot_foreground = color(p.muted_text);
    colors.table_hover = color(p.hover);
    colors.table_active = color(p.active);
    colors.table_active_border = color(accent);
    colors.table_row_border = alpha(p.border, 0.7);
}

/// ksic's own two themes, hand-tuned.
fn install_builtin(cx: &mut App, dark: bool) {
    let mode = if dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        common(theme);

        let accent = builtin_accent(dark);
        if dark {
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
        ghost_fills(theme);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn one_bundled_font_and_the_editor_match_the_ui_size(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx, &app_runtime::Theme::Dark, &[]);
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
