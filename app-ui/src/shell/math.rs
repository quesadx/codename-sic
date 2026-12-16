//! Typeset LaTeX for the Live editor: `ratex` lays a formula out as SVG, and the
//! `resvg` gpui already links rasterises it (D-0060). One cache, shared by every
//! tab's editor and the math form through a global.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{App, Global, RenderImage, Rgba, SvgRenderer};
use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_svg::{SvgOptions, render_to_svg};
use ratex_types::color::Color;
use ratex_types::display_item::{DisplayItem, DisplayList};
use ratex_types::math_style::MathStyle;
use zorite_editor::EditorState;

/// Longer sources are refused rather than laid out on the UI thread.
pub(super) const MAX_SOURCE: usize = 4096;
/// Display math is set a little larger than the note text, as TeX and KaTeX do.
const DISPLAY_SCALE: f32 = 1.21;
/// Breathing room around the ink, in logical px, so descenders and accents are not clipped.
const PAD: f64 = 2.0;
/// Entries kept before the cache starts over; a note rarely holds more than a few dozen.
const MAX_CACHED: usize = 512;

/// A typeset formula: the bitmap and its logical (display) size in px.
#[derive(Clone)]
pub(super) struct Typeset {
    pub image: Arc<RenderImage>,
    pub width: f32,
    pub height: f32,
}

/// The colour and em size formulas are typeset at, from the theme and zoom.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    rgba: [f32; 4],
    em: f32,
}

pub(super) struct MathStore {
    look: Cell<Look>,
    // shortcut: renders synchronously on the UI thread on first sight; upgrade to a
    // background pre-render when a note holds hundreds of formulas.
    cache: RefCell<HashMap<String, Result<Typeset, String>>>,
}

impl Default for MathStore {
    fn default() -> Self {
        Self {
            look: Cell::new(Look {
                rgba: [0.0, 0.0, 0.0, 1.0],
                em: crate::scale::BASE_MONO_PX * DISPLAY_SCALE,
            }),
            cache: RefCell::default(),
        }
    }
}

#[derive(Clone, Default)]
struct Maths(Rc<MathStore>);

impl Global for Maths {}

pub(super) fn store(cx: &mut App) -> Rc<MathStore> {
    cx.default_global::<Maths>().0.clone()
}

/// Follow the theme's text colour and the effective editor size. Returns the em
/// the store now typesets at, for `EditorState::set_block_math_em`.
pub(super) fn sync_look(cx: &mut App) -> f32 {
    let theme = cx.theme();
    let color = Rgba::from(theme.colors.foreground);
    let look = Look {
        rgba: [color.r, color.g, color.b, color.a],
        em: f32::from(theme.mono_font_size) * DISPLAY_SCALE,
    };
    let store = store(cx);
    if store.look.get() != look {
        store.look.set(look);
        store.cache.borrow_mut().clear();
    }
    look.em
}

/// Give `editor` the math provider and turn on inline `$…$` rendering.
pub(super) fn install_math_provider(editor: &mut EditorState, cx: &mut App) {
    let em = sync_look(cx);
    let store = store(cx);
    let renderer = cx.svg_renderer();
    editor.set_block_math_provider(move |latex| {
        store
            .render(latex, &renderer)
            .ok()
            .map(|t| (t.image, t.width, t.height))
    });
    editor.set_block_math_em(em);
}

impl MathStore {
    /// The em formulas are typeset at, in logical px.
    pub(super) fn em(&self) -> f32 {
        self.look.get().em
    }

    /// The typeset formula, or the reason it cannot be typeset (for the form).
    pub(super) fn render(&self, latex: &str, renderer: &SvgRenderer) -> Result<Typeset, String> {
        if let Some(hit) = self.cache.borrow().get(latex) {
            return hit.clone();
        }
        let look = self.look.get();
        let result = typeset_svg(latex, look.rgba, look.em).and_then(|(svg, width, height)| {
            // render_single_frame rasterises at 2x, so formulas stay sharp on HiDPI.
            let image = renderer
                .render_single_frame(svg.as_bytes(), 1.0)
                .map_err(|error| format!("Could not draw the formula: {error}"))?;
            Ok(Typeset {
                image,
                width,
                height,
            })
        });
        let mut cache = self.cache.borrow_mut();
        if cache.len() >= MAX_CACHED {
            cache.clear();
        }
        cache.insert(latex.to_owned(), result.clone());
        result
    }
}

/// Lay `latex` out as display math in `rgba` at `em` px per em: the SVG and its
/// logical width and height in px. Errors are short sentences for the form.
pub(super) fn typeset_svg(
    latex: &str,
    rgba: [f32; 4],
    em: f32,
) -> Result<(String, f32, f32), String> {
    let latex = latex.trim();
    if latex.is_empty() {
        return Err("Type a formula.".to_owned());
    }
    if latex.len() > MAX_SOURCE {
        return Err(format!(
            "The formula is longer than {} KB.",
            MAX_SOURCE / 1024
        ));
    }
    let list = display_list(latex, rgba)?;
    let em = f64::from(em);
    let width = list.width * em + 2.0 * PAD;
    let height = (list.height + list.depth) * em + 2.0 * PAD;
    if !(width.is_finite() && height.is_finite()) || width < 1.0 || height < 1.0 {
        return Err("The formula has nothing to draw.".to_owned());
    }
    let svg = render_to_svg(
        &list,
        &SvgOptions {
            font_size: em,
            padding: PAD,
            stroke_width: em / 25.0,
            embed_glyphs: true,
            font_dir: String::new(),
        },
    );
    // ratex sizes the document in `pt`, which resvg reads as 4/3 px; size it in px.
    let svg = svg.replacen("pt\"", "\"", 2);
    Ok((svg, width as f32, height as f32))
}

/// `{}` in each empty cell that ends a row (`& \\` or `& \end`): ratex drops a last
/// row whose final cell is empty, which KaTeX draws. Render-only; the note is untouched.
fn pad_empty_cells(latex: &str) -> std::borrow::Cow<'_, str> {
    let mut out = String::new();
    let mut last = 0;
    for (at, _) in latex.match_indices('&') {
        let rest = latex[at + 1..].trim_start();
        if rest.starts_with(r"\\") || rest.starts_with(r"\end") {
            out.push_str(&latex[last..=at]);
            out.push_str("{}");
            last = at + 1;
        }
    }
    if last == 0 {
        return latex.into();
    }
    out.push_str(&latex[last..]);
    out.into()
}

/// Lay `latex` out as display math in `rgba`.
fn display_list(latex: &str, rgba: [f32; 4]) -> Result<DisplayList, String> {
    let latex = pad_empty_cells(latex);
    let ast = ratex_parser::parser::parse(&latex).map_err(|error| sentence(&error.message))?;
    let [r, g, b, a] = rgba;
    let options = LayoutOptions::default()
        .with_style(MathStyle::Display)
        .with_color(Color::new(r, g, b, a));
    let laid_out = layout(&ast, &options);
    validate_layout(&laid_out).map_err(|error| sentence(&error))?;
    Ok(to_display_list(&laid_out))
}

/// Which atom of a hit-test layout (see `math_tree::Formula::hit_latex`, atom `n` drawn
/// in colour `#n`) is nearest the point `(x, y)`, in logical px of a formula typeset at
/// `em`; and whether the point is right of the atom's middle.
pub(super) fn hit_test(latex: &str, em: f32, x: f32, y: f32) -> Option<(usize, bool)> {
    let list = display_list(latex, [0.0, 0.0, 0.0, 1.0]).ok()?;
    let em = f64::from(em);
    let (x, y) = ((f64::from(x) - PAD) / em, (f64::from(y) - PAD) / em);
    // shortcut: glyph boxes are estimated from the origin and scale, not the font's
    // metrics, which is close enough to pick the nearest atom; upgrade if clicks between
    // wide glyphs land on the wrong one.
    let boxes = list.items.iter().map(|item| match item {
        DisplayItem::GlyphPath {
            x, y, scale, color, ..
        } => (
            *color,
            *x,
            *y - 0.7 * scale,
            *x + 0.55 * scale,
            *y + 0.2 * scale,
        ),
        DisplayItem::Line {
            x,
            y,
            width,
            thickness,
            color,
            ..
        } => (
            *color,
            *x,
            *y - thickness - 0.15,
            *x + width,
            *y + thickness + 0.15,
        ),
        DisplayItem::Rect {
            x,
            y,
            width,
            height,
            color,
        } => (*color, *x, *y, *x + width, *y + height),
        DisplayItem::Path { x, y, color, .. } => (*color, *x, *y - 0.8, *x + 0.5, *y + 0.2),
    });
    let mut best: Option<(f64, f64, usize, bool)> = None;
    for (color, x0, y0, x1, y1) in boxes {
        let byte = |channel: f32| (channel * 255.0).round().clamp(0.0, 255.0) as usize;
        let id = (byte(color.r) << 16) | (byte(color.g) << 8) | byte(color.b);
        if id == 0 {
            continue;
        }
        let dx = (x0 - x).max(x - x1).max(0.0);
        let dy = (y0 - y).max(y - y1).max(0.0);
        let distance = dx.hypot(dy);
        let area = (x1 - x0) * (y1 - y0);
        let after = x > (x0 + x1) / 2.0;
        if best.is_none_or(|(d, a, _, _)| distance < d || (distance == d && area < a)) {
            best = Some((distance, area, id - 1, after));
        }
    }
    best.map(|(_, _, index, after)| (index, after))
}

/// A note edit: replace `range` with `text`, then put the caret at `caret`.
#[derive(Debug, PartialEq)]
pub(super) struct Splice {
    pub range: Range<usize>,
    pub text: String,
    pub caret: usize,
}

/// The `$$` block for `latex`, refusing a source that would end the block early.
fn block_text(latex: &str) -> Result<String, String> {
    let latex = latex.trim_matches(['\n', '\r']).trim_end();
    if latex.contains("$$") {
        return Err("A formula cannot contain $$.".to_owned());
    }
    Ok(format!("$$\n{latex}\n$$"))
}

/// The inline `$…$` span for `latex`: one line, no bare `$`.
fn inline_text(latex: &str) -> Result<String, String> {
    if latex.contains('$') {
        return Err("An inline formula cannot contain $.".to_owned());
    }
    let one_line = latex.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(format!("${one_line}$"))
}

/// Insert a new `$$` block for `latex` at `caret`, on its own lines with a blank
/// line on each side; text either side of a mid-line caret is split around it.
/// The caret lands on the line after the block.
pub(super) fn insert_block(text: &str, caret: usize, latex: &str) -> Result<Splice, String> {
    let caret = caret.min(text.len());
    if in_code_fence(text, caret) {
        return Err("Math cannot go inside a code block.".to_owned());
    }
    let block = block_text(latex)?;
    let line_start = text[..caret].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[caret..].find('\n').map_or(text.len(), |i| caret + i);
    let before_blank = text[line_start..caret].trim().is_empty();
    let after_blank = text[caret..line_end].trim().is_empty();
    let start = if before_blank { line_start } else { caret };
    let end = if after_blank { line_end } else { caret };
    let previous_blank = line_start == 0 || {
        let previous = &text[..line_start - 1];
        let from = previous.rfind('\n').map_or(0, |i| i + 1);
        previous[from..].trim().is_empty()
    };
    let lead = if !before_blank {
        "\n\n"
    } else if previous_blank {
        ""
    } else {
        "\n"
    };
    let next_blank = text[line_end..].strip_prefix('\n').is_some_and(|rest| {
        rest.split('\n')
            .next()
            .is_some_and(|line| line.trim().is_empty())
    });
    let trail = if !after_blank {
        "\n\n"
    } else if line_end == text.len() {
        "\n"
    } else if next_blank {
        ""
    } else {
        "\n"
    };
    let replacement = format!("{lead}{block}{trail}");
    // The line after the closing `$$`: past our own newline, or past the note's.
    let caret = start + lead.len() + block.len() + 1;
    Ok(Splice {
        range: start..end,
        text: replacement,
        caret,
    })
}

/// Rewrite an existing formula at `range` with `latex`; alignment markers sit
/// outside the block range and survive.
pub(super) fn edit_formula(
    range: Range<usize>,
    latex: &str,
    inline: bool,
) -> Result<Splice, String> {
    let text = if inline {
        inline_text(latex)?
    } else {
        block_text(latex)?
    };
    // A block's caret goes past its closing fence's newline, so the block shows typeset
    // (the editor clamps it at the end of the note).
    let caret = range.start + text.len() + usize::from(!inline);
    Ok(Splice { range, text, caret })
}

/// Remove the formula at `range` (a block's range already widened over its
/// alignment marker), with the newline that ended its last line.
pub(super) fn delete_formula(text: &str, range: Range<usize>) -> Splice {
    let end = range.end.min(text.len());
    let end = if text[end..].starts_with('\n') {
        end + 1
    } else {
        end
    };
    Splice {
        range: range.start..end,
        text: String::new(),
        caret: range.start,
    }
}

/// Whether `offset` sits inside a fenced code block (``` or ~~~).
fn in_code_fence(text: &str, offset: usize) -> bool {
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let mut fence: Option<&str> = None;
    for line in text[..line_start].lines() {
        let trimmed = line.trim_start();
        match fence {
            None => {
                if trimmed.starts_with("```") {
                    fence = Some("```");
                } else if trimmed.starts_with("~~~") {
                    fence = Some("~~~");
                }
            }
            Some(open) if trimmed.starts_with(open) => fence = None,
            Some(_) => {}
        }
    }
    fence.is_some()
}

/// A parser message as a sentence: capitalised, ending in a full stop.
fn sentence(message: &str) -> String {
    let message = message.trim().trim_end_matches('.');
    let mut chars = message.chars();
    match chars.next() {
        Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
        None => "The formula is not valid LaTeX.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: [f32; 4] = [0.9, 0.9, 0.9, 1.0];

    #[test]
    fn typesets_a_fraction_with_embedded_glyphs() {
        let (svg, width, height) = typeset_svg(r"\frac{a}{b}", INK, 20.0).expect("a value");
        assert!(svg.starts_with("<svg"));
        // Glyphs are outlines, so no system or web font is needed to draw them.
        assert!(svg.contains("<path"));
        assert!(!svg.contains("<text"));
        assert!(!svg.contains("pt\""));
        assert!(width > 10.0 && height > 20.0, "{width}x{height}");
        assert!(svg.contains("rgba(230,230,230"), "theme colour applied");
    }

    #[test]
    fn errors_are_sentences_and_the_cap_holds() {
        let error = typeset_svg(r"\frac{a}{", INK, 20.0).expect_err("an error");
        assert!(error.ends_with('.'), "{error}");
        assert!(
            error.chars().next().expect("a value").is_uppercase(),
            "{error}"
        );
        assert!(typeset_svg(r"\nosuchmacro", INK, 20.0).is_err());
        assert_eq!(
            typeset_svg("  ", INK, 20.0).expect_err("an error"),
            "Type a formula."
        );
        let long = "x+".repeat(MAX_SOURCE);
        assert!(
            typeset_svg(&long, INK, 20.0)
                .expect_err("an error")
                .contains("KB")
        );
    }

    #[test]
    fn a_click_finds_the_box_under_it() {
        use super::super::math_tree::{Formula, Target};
        let mut formula = Formula::default();
        formula.insert_latex(r"\frac{}{}");
        let (latex, targets) = formula.hit_latex();
        let (svg_w, svg_h) = typeset_svg(&latex, INK, 20.0)
            .map(|(_, w, h)| (w, h))
            .expect("typesets");
        // The top half of a fraction is its numerator box, the bottom half the denominator.
        let top = hit_test(&latex, 20.0, svg_w / 2.0, svg_h * 0.25).expect("hit");
        let bottom = hit_test(&latex, 20.0, svg_w / 2.0, svg_h * 0.8).expect("hit");
        assert_eq!(targets[top.0], Target::Slot { path: vec![(0, 0)] });
        assert_eq!(targets[bottom.0], Target::Slot { path: vec![(0, 1)] });
    }

    #[test]
    fn a_grid_with_an_empty_last_cell_keeps_its_last_row() {
        use super::super::math_tree::{Formula, GridEdit};
        let mut formula = Formula::default();
        formula.insert_latex(r"\begin{pmatrix} a & b \\ c & d \end{pmatrix}");
        let two_rows = typeset_svg(&formula.latex(), INK, 20.0)
            .expect("typesets")
            .2;
        formula.move_left();
        assert!(formula.grid_edit(GridEdit::AddColumn));
        // ratex drops a last row that ends in an empty cell; empty cells are written `{}`.
        let latex = formula.latex();
        assert!(latex.contains("{}"), "{latex}");
        let height = typeset_svg(&latex, INK, 20.0).expect("typesets").2;
        assert!(
            (height - two_rows).abs() < 1.0,
            "{latex}: {height} vs {two_rows}"
        );
    }

    #[test]
    fn hand_written_empty_last_cells_keep_their_row() {
        let full = typeset_svg(
            "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
            INK,
            20.0,
        )
        .expect("typesets")
        .2;
        let empty = typeset_svg(
            "\\begin{pmatrix} a & b \\\\ c & \n\\end{pmatrix}",
            INK,
            20.0,
        )
        .expect("typesets")
        .2;
        assert!((full - empty).abs() < 1.0, "{full} vs {empty}");
        assert_eq!(pad_empty_cells("a & b"), "a & b");
        assert_eq!(
            pad_empty_cells(r"a & \\ b &\end{x}"),
            r"a &{} \\ b &{}\end{x}"
        );
    }

    #[test]
    fn one_formula_typesets_quickly() {
        // Warm the font parse once, as the first formula in a session pays it.
        typeset_svg("x", INK, 20.0).expect("a value");
        let start = std::time::Instant::now();
        for _ in 0..20 {
            typeset_svg(
                r"\sum_{k=1}^{n} \frac{1}{k^2} = \int_0^1 \sqrt{x}\,dx + \begin{pmatrix}a&b\\c&d\end{pmatrix}",
                INK,
                20.0,
            )
            .expect("a value");
        }
        let each = start.elapsed() / 20;
        // Debug builds are several times slower than release; the budget is 5 ms there.
        assert!(each.as_millis() < 50, "{each:?} per formula");
        eprintln!("typeset: {each:?} per formula (debug)");
    }
}
