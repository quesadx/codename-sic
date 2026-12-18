//! The app's one size scale.
//!
//! Every dimension the UI draws comes from this table, so spacing, chrome and
//! controls stay consistent and the whole app scales with the rem size. Lengths
//! are rem at the 16px base; the 4px rhythm is `X1` (4px) through `X8` (32px).

// The 4px rhythm.
pub(crate) const X1: f32 = 0.25;
pub(crate) const X2: f32 = 0.5;
pub(crate) const X3: f32 = 0.75;
pub(crate) const X4: f32 = 1.0;
pub(crate) const X5: f32 = 1.25;
pub(crate) const X6: f32 = 1.5;
pub(crate) const X8: f32 = 2.0;
pub(crate) const X10: f32 = 2.5;
pub(crate) const X12: f32 = 3.0;
pub(crate) const X18: f32 = 4.5;
pub(crate) const X32: f32 = 8.0;

// The two component heights: a list row and a chrome bar.
pub(crate) const ROW: f32 = X6;
pub(crate) const BAR: f32 = X8;

// Icons match their text: 14px beside 14px labels, 12px beside metadata.
pub(crate) const ICON: f32 = 0.875;
pub(crate) const ICON_SM: f32 = 0.75;

// Marks: accent squares, state dots and the draining notice bar.
pub(crate) const MARK: f32 = X1;

// The Garden's 2:1 dimetric pitch: one plant tile is DX half-wide and DY half-tall
// on screen. Close enough that plants crowd like a bed, not a ruled grid.
pub(crate) const ISO_DX: f32 = X12;
pub(crate) const ISO_DY: f32 = X6;

// A device hairline is one physical pixel, so it never thickens with zoom.
pub(crate) const HAIRLINE_PX: f32 = 1.0;

/// The only rounded corner in the app: a raised button's, as the logo's tile.
pub(crate) const BUTTON_RADIUS_PX: f32 = 3.0;

// Panel and content measures.
pub(crate) const SIDEBAR: f32 = 15.5;
pub(crate) const SIDEBAR_MIN: f32 = 10.0;
pub(crate) const SIDEBAR_MAX: f32 = 30.0;
/// The Calendar's Day panel: a right column, or a strip under the grid below the
/// measure at which the grid still has room for seven columns beside it.
pub(crate) const DAY_PANEL: f32 = 20.0;
pub(crate) const DAY_PANEL_STACKED_H: f32 = 16.0;
pub(crate) const DAY_PANEL_BESIDE_MIN: f32 = 52.0;
pub(crate) const MENU: f32 = 15.0;
pub(crate) const MENU_WIDE: f32 = 24.0;
pub(crate) const MENU_MAX_H: f32 = 14.0;
pub(crate) const DIALOG: f32 = 32.0;
pub(crate) const PALETTE: f32 = 37.5;
pub(crate) const PALETTE_MAX_H: f32 = 20.0;
pub(crate) const TOAST: f32 = 20.0;
pub(crate) const FIELD: f32 = 14.5;
pub(crate) const TAB_MAX: f32 = 15.0;
/// The prose measure: 14px IBM Plex Sans at 75 characters per line. Home shares
/// it so the column does not change width between tabs.
pub(crate) const NOTE_MEASURE: f32 = 32.0;
pub(crate) const NOTE_PAD: f32 = X6;
pub(crate) const NOTE_TEXT: f32 = 0.875;
/// The reading view's leading, looser than the editor's 1.45 because a note is
/// scanned line by line instead of typed with a caret.
pub(crate) const READING_LEADING: f32 = 1.6;
pub(crate) const PANEL_TOP: f32 = X18;
/// The drawing properties inspector's snapped width.
pub(crate) const DRAWING_PANEL: f32 = 14.0;
/// The drawing export popover's width: room for the three Background labels
/// with breathing room on each side.
pub(crate) const DRAWING_EXPORT: f32 = 18.0;
pub(crate) const LOGO: f32 = 8.0;
pub(crate) const TREE_INDENT: f32 = X3;
pub(crate) const MENU_FILE: f32 = 3.0;
pub(crate) const MENU_VIEW: f32 = 3.5;
pub(crate) const MENU_SETTINGS: f32 = 5.5;
pub(crate) const MENU_HELP: f32 = 3.5;
pub(crate) const MENU_STRIP: f32 = MENU_FILE + MENU_VIEW + MENU_SETTINGS + MENU_HELP;
/// The Garden's Legend card: a 3.5rem picture, a gap and the longest meaning.
pub(crate) const GARDEN_LEGEND: f32 = 16.0;
/// The welcome guide's live stage height, stable across its four steps.
pub(crate) const WELCOME_STAGE: f32 = 14.5;

// The rem base the theme and zoom start from.
pub(crate) const BASE_PX: f32 = 16.0;
/// Marks and chrome bars as raw pixels, for the kit components that size in px.
pub(crate) const BAR_PX: f32 = BAR * BASE_PX;
/// The kit input's medium text inset, for a field drawn beside a kit input.
pub(crate) const INPUT_PAD_PX: f32 = 10.0;
pub(crate) const SIDEBAR_PX: f32 = SIDEBAR * BASE_PX;
pub(crate) const LOGO_PX: f32 = LOGO * BASE_PX;
/// The kit's mono token, at the one size the app reads text at: the editor's
/// 14px body, not the kit's 13px default.
pub(crate) const BASE_MONO_PX: f32 = BASE_PX * NOTE_TEXT;
/// Editor scroll margin, in pixels like the caret bounds it corrects.
pub(crate) const SCROLL_MARGIN_PX: f32 = 48.0;

// Window bounds, in pixels.
pub(crate) const WORKSPACE_W: f32 = 1200.0;
pub(crate) const WORKSPACE_H: f32 = 800.0;
pub(crate) const WORKSPACE_MIN_W: f32 = 640.0;
pub(crate) const WORKSPACE_MIN_H: f32 = 480.0;
pub(crate) const SETUP_W: f32 = 720.0;
pub(crate) const SETUP_H: f32 = 600.0;
pub(crate) const SETUP_MIN_W: f32 = 560.0;
pub(crate) const SETUP_MIN_H: f32 = 480.0;
/// The setup form's column, so a wider window adds background, not wider fields.
pub(crate) const SETUP_COLUMN: f32 = 30.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_size_is_on_the_four_pixel_rhythm() {
        for size in [
            X1,
            X2,
            X3,
            X4,
            X5,
            X6,
            X8,
            X10,
            X12,
            X18,
            X32,
            ROW,
            BAR,
            MARK,
            ISO_DX,
            ISO_DY,
            SIDEBAR,
            SIDEBAR_MIN,
            SIDEBAR_MAX,
            DAY_PANEL,
            DAY_PANEL_STACKED_H,
            DAY_PANEL_BESIDE_MIN,
            MENU,
            MENU_WIDE,
            MENU_MAX_H,
            DIALOG,
            PALETTE,
            PALETTE_MAX_H,
            TOAST,
            FIELD,
            TAB_MAX,
            NOTE_MEASURE,
            NOTE_PAD,
            PANEL_TOP,
            DRAWING_PANEL,
            DRAWING_EXPORT,
            TREE_INDENT,
            MENU_FILE,
            MENU_VIEW,
            MENU_SETTINGS,
            MENU_HELP,
            WELCOME_STAGE,
            GARDEN_LEGEND,
        ] {
            assert!((size / X1).fract() == 0., "{size} rem is not a 4px step");
        }
    }
}
