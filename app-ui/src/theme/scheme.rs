//! Colour schemes: the bundled base16 set, a user's own files, and the palette the UI
//! draws from one of them.
//!
//! No GPUI in here, so the whole set can be checked in a plain test. A scheme is the
//! eleven base16 roles ksic reads. The bundled ones sit in two read-only assets
//! (`assets/themes/`, packed by `scripts/themes.py`): fixed 33-byte records in the
//! order of a names file, so a lookup is an offset and costs no parsing and no heap.
//! `derive` turns any scheme into the surfaces and text the UI needs and makes the
//! contrast of every pair certain, whatever the scheme author chose.

use std::fmt::Write as _;

pub(crate) type Rgb = [u8; 3];

/// The roles a scheme supplies, in record order. Indexes into [`Scheme::colors`].
pub(crate) mod role {
    pub(crate) const BACKGROUND: usize = 0;
    pub(crate) const CHROME: usize = 1;
    pub(crate) const SELECTION: usize = 2;
    pub(crate) const DIM: usize = 3;
    pub(crate) const TEXT: usize = 4;
    pub(crate) const RED: usize = 5;
    pub(crate) const YELLOW: usize = 6;
    pub(crate) const GREEN: usize = 7;
    pub(crate) const CYAN: usize = 8;
    pub(crate) const BLUE: usize = 9;
    pub(crate) const MAGENTA: usize = 10;
    pub(crate) const COUNT: usize = 11;
}

/// The base16 key of each role, in record order.
pub(crate) const KEYS: [&str; role::COUNT] = [
    "base00", "base01", "base02", "base03", "base05", "base08", "base0A", "base0B", "base0C",
    "base0D", "base0E",
];

const RECORD: usize = role::COUNT * 3;
static COLORS: &[u8] = include_bytes!("../../assets/themes/colors.bin");
static NAMES: &str = include_str!("../../assets/themes/names.txt");

const BLACK: Rgb = [0, 0, 0];
const WHITE: Rgb = [255, 255, 255];
/// A scheme is dark when its background is darker than this relative luminance: the
/// point where white and black text have the same contrast. `scripts/themes.py` checks
/// the bundled set against the same figure.
const DARK_BELOW: f32 = 0.179;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scheme {
    /// The settings spelling: a file stem or a slug, lower case.
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) colors: [Rgb; role::COUNT],
}

impl Scheme {
    pub(crate) fn dark(&self) -> bool {
        luminance(self.colors[role::BACKGROUND]) < DARK_BELOW
    }
}

// ---------------------------------------------------------------- the bundled set

pub(crate) fn bundled_count() -> usize {
    COLORS.len() / RECORD
}

/// Every bundled scheme, in id order.
pub(crate) fn bundled() -> impl Iterator<Item = Scheme> {
    NAMES
        .lines()
        .enumerate()
        .filter_map(|(index, line)| bundled_at(index, line))
}

pub(crate) fn find_bundled(id: &str) -> Option<Scheme> {
    NAMES.lines().enumerate().find_map(|(index, line)| {
        let slug = line.split_once('|').map_or(line, |(slug, _)| slug);
        (slug == id).then(|| bundled_at(index, line)).flatten()
    })
}

fn bundled_at(index: usize, line: &str) -> Option<Scheme> {
    let record = COLORS.get(index * RECORD..(index + 1) * RECORD)?;
    let (id, name) = match line.split_once('|') {
        Some((id, name)) => (id, name.to_owned()),
        None => (line, title_case(line)),
    };
    let mut colors = [BLACK; role::COUNT];
    for (color, bytes) in colors.iter_mut().zip(record.as_chunks::<3>().0) {
        *color = *bytes;
    }
    Some(Scheme {
        id: id.to_owned(),
        name,
        colors,
    })
}

/// `atelier-cave-light` as `Atelier Cave Light`.
pub(crate) fn title_case(id: &str) -> String {
    let mut name = String::with_capacity(id.len());
    for (index, word) in id.split('-').enumerate() {
        if index > 0 {
            name.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            name.extend(first.to_uppercase());
            name.push_str(chars.as_str());
        }
    }
    name
}

// ------------------------------------------------------------- user files (YAML)

/// Why a theme file was not read; the Display text is one sentence for the picker.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SchemeError {
    Missing(&'static str),
    BadColor(&'static str),
}

impl std::fmt::Display for SchemeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(key) => write!(f, "{key} is missing."),
            Self::BadColor(key) => write!(f, "{key} is not a colour like \"#2e3440\"."),
        }
    }
}

/// A user's theme file: the base16 YAML format every scheme collection shares. Only
/// `name` and the palette are read, line by line (`baseNN: "#rrggbb"`, quotes and the
/// `#` optional, indentation free), so a file copied from any base16 collection works.
/// The `variant` line is ignored: light or dark follows the background.
pub(crate) fn parse_yaml(id: &str, text: &str) -> Result<Scheme, SchemeError> {
    let mut name = None;
    let mut found: [Option<Rgb>; role::COUNT] = [None; role::COUNT];
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if key == "name" {
            name = Some(unquote(value)).filter(|name| !name.is_empty());
        } else if let Some(slot) = KEYS.iter().position(|k| k.eq_ignore_ascii_case(key)) {
            found[slot] = Some(parse_hex(value).ok_or(SchemeError::BadColor(KEYS[slot]))?);
        }
    }
    let mut colors = [BLACK; role::COUNT];
    for (slot, color) in found.into_iter().enumerate() {
        colors[slot] = color.ok_or(SchemeError::Missing(KEYS[slot]))?;
    }
    Ok(Scheme {
        id: id.to_owned(),
        name: name.unwrap_or_else(|| title_case(id)),
        colors,
    })
}

/// A quoted or bare YAML scalar, without a trailing ` # comment`.
fn unquote(value: &str) -> String {
    for quote in ['"', '\''] {
        if let Some(rest) = value.strip_prefix(quote) {
            return rest
                .split(quote)
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
        }
    }
    value
        .split(" #")
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn parse_hex(value: &str) -> Option<Rgb> {
    let value = value.trim_start_matches(['"', '\'']);
    let digits = value.strip_prefix('#').unwrap_or(value).get(..6)?;
    // `from_str_radix` would accept a leading `+`; a colour is six hex digits.
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    Some([(number >> 16) as u8, (number >> 8) as u8, number as u8])
}

/// The scheme as a complete base16 file a user can edit: the eleven roles ksic reads,
/// and the five it does not filled in so another base16 tool accepts the file too.
pub(crate) fn to_yaml(scheme: &Scheme, name: &str, author: &str) -> String {
    let c = &scheme.colors;
    let pole = if scheme.dark() { WHITE } else { BLACK };
    let text = c[role::TEXT];
    let filler = [
        ("base04", mix(c[role::DIM], text, 0.5)),
        ("base06", mix(text, pole, 0.3)),
        ("base07", mix(text, pole, 0.6)),
        ("base09", mix(c[role::RED], c[role::YELLOW], 0.5)),
        ("base0F", mix(c[role::RED], c[role::DIM], 0.5)),
    ];
    let mut out = format!(
        "system: \"base16\"\nname: \"{name}\"\nauthor: \"{author}\"\nvariant: \"{}\"\npalette:\n",
        if scheme.dark() { "dark" } else { "light" }
    );
    let mut lines: Vec<(&str, Rgb)> = KEYS.iter().copied().zip(c.iter().copied()).collect();
    lines.extend(filler);
    lines.sort_by_key(|(key, _)| *key);
    for (key, color) in lines {
        let _ = writeln!(out, "  {key}: \"#{}\"", hex(color));
    }
    out
}

pub(crate) fn hex(color: Rgb) -> String {
    format!("{:02x}{:02x}{:02x}", color[0], color[1], color[2])
}

// ----------------------------------------------------------------- colour maths

fn linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG relative luminance, 0 (black) to 1 (white).
pub(crate) fn luminance(color: Rgb) -> f32 {
    0.2126 * linear(color[0]) + 0.7152 * linear(color[1]) + 0.0722 * linear(color[2])
}

/// WCAG contrast ratio, 1 (none) to 21.
pub(crate) fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `t` of the way from `a` to `b`, channel by channel.
pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let channel = |i: usize| {
        let (a, b) = (f32::from(a[i]), f32::from(b[i]));
        (a + (b - a) * t).round().clamp(0.0, 255.0) as u8
    };
    [channel(0), channel(1), channel(2)]
}

const STEPS: u8 = 64;

/// The first shade on the way from `surface` to `toward` whose contrast with `surface`
/// reaches `ratio`: a step up in surface that holds on any scheme.
fn lift(surface: Rgb, toward: Rgb, ratio: f32) -> Rgb {
    (1..=STEPS)
        .map(|step| mix(surface, toward, f32::from(step) / f32::from(STEPS)))
        .find(|shade| contrast(surface, *shade) >= ratio)
        .unwrap_or(toward)
}

/// `color`, moved toward `pole` just far enough to reach `min` contrast on every surface.
fn ensure(color: Rgb, pole: Rgb, surfaces: &[Rgb], min: f32) -> Rgb {
    let reads = |shade: Rgb| {
        surfaces
            .iter()
            .all(|surface| contrast(shade, *surface) >= min)
    };
    if reads(color) {
        return color;
    }
    (1..=STEPS)
        .map(|step| mix(color, pole, f32::from(step) / f32::from(STEPS)))
        .find(|shade| reads(*shade))
        .unwrap_or(pole)
}

// ------------------------------------------------------------------- the palette

/// What the UI draws from a scheme. Text roles read on every surface (4.5:1); surfaces
/// step apart by fixed contrast ratios from the background.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Palette {
    pub(crate) dark: bool,
    pub(crate) background: Rgb,
    /// Tab strip, title bar, status bar and the sidebar.
    pub(crate) chrome: Rgb,
    pub(crate) popover: Rgb,
    pub(crate) hover: Rgb,
    pub(crate) active: Rgb,
    /// Hover in the sidebar, which sits on `chrome`.
    pub(crate) chrome_hover: Rgb,
    pub(crate) border: Rgb,
    pub(crate) input: Rgb,
    pub(crate) selection: Rgb,
    pub(crate) thumb: Rgb,
    pub(crate) thumb_hover: Rgb,
    pub(crate) text: Rgb,
    pub(crate) muted_text: Rgb,
    pub(crate) accent: Rgb,
    /// A filled button: the text colour, with the background colour on it.
    pub(crate) primary: Rgb,
    pub(crate) on_primary: Rgb,
    /// Status text (error, success, warning, note), safe to read on any surface.
    pub(crate) danger: Rgb,
    pub(crate) success: Rgb,
    pub(crate) warning: Rgb,
    pub(crate) info: Rgb,
    /// The scheme's own hues, as authored: the Garden's flowers and leaves, charts.
    pub(crate) red: Rgb,
    pub(crate) green: Rgb,
    pub(crate) blue: Rgb,
    pub(crate) yellow: Rgb,
    pub(crate) magenta: Rgb,
    pub(crate) cyan: Rgb,
}

impl Palette {
    /// A hue lightened for a flower head or a chart's light series.
    pub(crate) fn light(color: Rgb) -> Rgb {
        mix(color, WHITE, 0.3)
    }
}

/// Minimum contrast of text on a surface (WCAG AA).
pub(crate) const TEXT_CONTRAST: f32 = 4.5;

pub(crate) fn derive(scheme: &Scheme) -> Palette {
    let c = &scheme.colors;
    let background = c[role::BACKGROUND];
    let dark = scheme.dark();
    let pole = if dark { WHITE } else { BLACK };
    let text = ensure(c[role::TEXT], pole, &[background], TEXT_CONTRAST);

    // base01 is the scheme's own chrome; a scheme that gives none the eye can tell
    // apart, or one so far off it clashes, gets a step from the text colour instead.
    let chrome = if (1.04..=1.9).contains(&contrast(background, c[role::CHROME])) {
        c[role::CHROME]
    } else {
        lift(background, text, 1.08)
    };
    let popover = if dark {
        lift(background, text, 1.06)
    } else {
        mix(background, WHITE, 0.6)
    };
    let hover = lift(background, text, 1.12);
    let active = lift(background, text, 1.25);
    let chrome_hover = lift(chrome, text, 1.15);
    // A hairline must show against the strip and the page it divides: step from
    // whichever is nearer the text colour.
    let nearer = if contrast(background, text) <= contrast(chrome, text) {
        background
    } else {
        chrome
    };
    let border = lift(nearer, text, 1.3);
    let input = lift(background, text, if dark { 1.9 } else { 1.5 });

    // base02 is the scheme's own selection when it shows against the page without
    // swallowing the text (text must be able to reach AA on it); otherwise a tint of the blue. The text colour below is moved
    // until it reads on whichever is chosen.
    let selection = if (1.2..=2.2).contains(&contrast(background, c[role::SELECTION]))
        && contrast(pole, c[role::SELECTION]) >= 6.0
    {
        c[role::SELECTION]
    } else {
        lift(background, c[role::BLUE], 1.3)
    };

    let surfaces = [
        background,
        chrome,
        chrome_hover,
        popover,
        hover,
        active,
        selection,
    ];
    let text = ensure(text, pole, &surfaces, TEXT_CONTRAST);
    let read = |color: Rgb| ensure(color, pole, &surfaces, TEXT_CONTRAST);
    Palette {
        dark,
        background,
        chrome,
        popover,
        hover,
        active,
        chrome_hover,
        border,
        input,
        selection,
        thumb: lift(background, text, 1.5),
        thumb_hover: lift(background, text, 2.0),
        text,
        muted_text: read(c[role::DIM]),
        accent: read(c[role::BLUE]),
        primary: text,
        on_primary: background,
        danger: read(c[role::RED]),
        success: read(c[role::GREEN]),
        warning: read(c[role::YELLOW]),
        info: read(c[role::CYAN]),
        red: c[role::RED],
        green: c[role::GREEN],
        blue: c[role::BLUE],
        yellow: c[role::YELLOW],
        magenta: c[role::MAGENTA],
        cyan: c[role::CYAN],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const NORD: &str = "system: \"base16\"\nname: \"Nord\"\nauthor: \"a\"\nvariant: \"dark\"\n\
        palette:\n  base00: \"#2E3440\"\n  base01: \"#3B4252\"\n  base02: \"#434C5E\"\n  \
        base03: \"#4C566A\"\n  base04: \"#D8DEE9\"\n  base05: \"#E5E9F0\"\n  base06: \"#ECEFF4\"\n  \
        base07: \"#8FBCBB\"\n  base08: \"#BF616A\"\n  base09: \"#D08770\"\n  base0A: \"#EBCB8B\"\n  \
        base0B: \"#A3BE8C\"\n  base0C: \"#88C0D0\"\n  base0D: \"#81A1C1\"\n  base0E: \"#B48EAD\"\n  \
        base0F: \"#5E81AC\"\n";

    #[test]
    fn the_bundled_assets_agree_with_each_other() {
        assert_eq!(NAMES.lines().count(), bundled_count());
        assert_eq!(COLORS.len() % RECORD, 0);
        assert!(
            bundled_count() > 300,
            "the set shrank to {}",
            bundled_count()
        );
        let ids: Vec<_> = bundled().map(|scheme| scheme.id).collect();
        assert_eq!(ids.len(), bundled_count());
        // Sorted and unique, so `find_bundled` and the picker order are stable.
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(
            ids.iter()
                .all(|id| id == &id.to_ascii_lowercase() && !id.contains(' '))
        );
    }

    #[test]
    fn a_bundled_scheme_is_found_by_id_with_its_name() {
        let nord = find_bundled("nord").expect("nord is bundled");
        assert_eq!(nord.name, "Nord");
        assert_eq!(hex(nord.colors[role::BACKGROUND]), "2e3440");
        assert!(nord.dark());
        assert_eq!(
            find_bundled("rose-pine").map(|s| s.name).as_deref(),
            Some("Rosé Pine")
        );
        assert_eq!(
            find_bundled("gruvbox-dark-hard").map(|s| s.name).as_deref(),
            Some("Gruvbox Dark Hard")
        );
        assert!(find_bundled("no-such-scheme").is_none());
        assert!(!find_bundled("github").expect("github").dark());
    }

    #[test]
    fn a_base16_file_reads_back_as_the_bundled_scheme() {
        let parsed = parse_yaml("nord", NORD).expect("nord parses");
        assert_eq!(Some(parsed), find_bundled("nord"));
    }

    #[test]
    fn a_user_file_may_be_loose_but_not_incomplete() {
        let loose = NORD
            .replace('"', "")
            .replace("base0D: #81A1C1", "base0d: 81a1c1   # blue");
        assert_eq!(
            parse_yaml("nord", &loose).expect("loose").colors,
            find_bundled("nord").expect("nord").colors
        );
        let missing = NORD.replace("  base0E: \"#B48EAD\"\n", "");
        assert_eq!(
            parse_yaml("x", &missing),
            Err(SchemeError::Missing("base0E"))
        );
        let bad = NORD.replace("#2E3440", "#2E34");
        assert_eq!(parse_yaml("x", &bad), Err(SchemeError::BadColor("base00")));
        let signed = NORD.replace("#2E3440", "+2E3440");
        assert_eq!(
            parse_yaml("x", &signed),
            Err(SchemeError::BadColor("base00"))
        );
        // No name: the id, in title case.
        let nameless = NORD.replace("name: \"Nord\"\n", "");
        assert_eq!(
            parse_yaml("my-theme", &nameless).expect("nameless").name,
            "My Theme"
        );
    }

    proptest! {
        /// What `to_yaml` writes, `parse_yaml` reads back, whatever the colours.
        #[test]
        fn a_written_theme_file_round_trips(colors in proptest::array::uniform11(any::<[u8; 3]>())) {
            let scheme = Scheme { id: "mine".into(), name: "Mine".into(), colors };
            let text = to_yaml(&scheme, "Mine", "someone");
            prop_assert_eq!(parse_yaml("mine", &text), Ok(scheme));
        }

        /// A garbage file is an error or a scheme, never a panic.
        #[test]
        fn parsing_never_panics(text in "\\PC{0,200}") {
            let _ = parse_yaml("x", &text);
        }
    }

    /// The guarantee the whole theme feature rests on: for every bundled scheme, text
    /// reads on every surface, surfaces and hairlines show against each other, and the
    /// variant label agrees with the background.
    #[test]
    fn every_bundled_scheme_derives_a_readable_palette() {
        let mut bad = Vec::new();
        for scheme in bundled() {
            let p = derive(&scheme);
            let id = &scheme.id;
            let mut check = |ok: bool, what: String| {
                if !ok {
                    bad.push(format!("{id}: {what}"));
                }
            };
            let surfaces = [
                p.background,
                p.chrome,
                p.chrome_hover,
                p.popover,
                p.hover,
                p.active,
                p.selection,
            ];
            for (label, color) in [
                ("text", p.text),
                ("muted", p.muted_text),
                ("accent", p.accent),
                ("danger", p.danger),
                ("success", p.success),
                ("warning", p.warning),
                ("info", p.info),
            ] {
                for surface in surfaces {
                    let ratio = contrast(color, surface);
                    check(
                        ratio >= TEXT_CONTRAST - 0.05,
                        format!("{label} {ratio:.2} on {}", hex(surface)),
                    );
                }
            }
            check(
                contrast(p.primary, p.on_primary) >= TEXT_CONTRAST,
                "primary label".into(),
            );
            // Hairlines and fields show against what they divide.
            check(
                contrast(p.border, p.background) >= 1.2,
                "border on page".into(),
            );
            check(
                contrast(p.border, p.chrome) >= 1.2,
                "border on chrome".into(),
            );
            check(contrast(p.input, p.background) >= 1.4, "input edge".into());
            // Each step up in surface is a visible step.
            check(contrast(p.hover, p.background) >= 1.1, "hover".into());
            check(
                contrast(p.active, p.hover) >= 1.05,
                "active over hover".into(),
            );
            check(
                contrast(p.chrome_hover, p.chrome) >= 1.1,
                "sidebar hover".into(),
            );
            check(
                contrast(p.selection, p.background) >= 1.15,
                "selection".into(),
            );
            check(contrast(p.chrome, p.background) >= 1.03, "chrome".into());
            check(
                contrast(p.thumb, p.background) >= 1.4,
                "scrollbar thumb".into(),
            );
            check(p.dark == scheme.dark(), "variant".into());
        }
        assert!(
            bad.is_empty(),
            "{} problems:\n{}",
            bad.len(),
            bad.join("\n")
        );
    }

    #[test]
    fn the_built_in_schemes_derive_a_readable_palette_too() {
        for dark in [true, false] {
            let p = derive(&crate::theme::builtin_scheme(dark));
            assert_eq!(p.dark, dark);
            assert!(contrast(p.text, p.background) >= TEXT_CONTRAST);
            assert!(contrast(p.accent, p.background) >= TEXT_CONTRAST);
        }
    }

    #[test]
    fn an_already_readable_colour_is_left_alone() {
        let page = [30, 30, 30];
        let fine = [220, 220, 220];
        assert_eq!(ensure(fine, WHITE, &[page], 4.5), fine);
        let dim = [60, 60, 60];
        let fixed = ensure(dim, WHITE, &[page], 4.5);
        assert!(contrast(fixed, page) >= 4.5);
        assert!(luminance(fixed) > luminance(dim));
    }

    #[test]
    fn title_case_keeps_digits_and_words() {
        assert_eq!(title_case("3024"), "3024");
        assert_eq!(title_case("atelier-cave-light"), "Atelier Cave Light");
        assert_eq!(title_case(""), "");
    }
}
