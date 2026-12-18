//! The Garden's time of day: a colour grade, not a shader.
//!
//! The Garden paints a handful of batched paths per frame, so grading the dozen
//! colours it uses costs nothing, and the paint code stays as it is. Each hour is a
//! light filter of three tones (shade, mid, light: at golden hour red, orange,
//! yellow). A mark takes the tone that matches its own brightness, so beds and
//! trunks go red-brown, leaves orange-gold and pale marks yellow, then keeps its
//! brightness (times the hour's glow): the hour changes hue, never contrast. The
//! grade multiplies, so it works on any theme, and a chromatic mark turns teal or
//! olive where a blend would have gone gray. The pane's own fill takes only a touch
//! of the hour; the mood lives on the world.

use gpui_kit::{Hsla, Rgba};

/// How much of the hour a mark takes. Weights, not hues, so a theme with another
/// base colour needs no new rules.
#[derive(Clone, Copy)]
pub(super) enum Role {
    /// The theme's base fill under the world: it barely moves, so the world carries
    /// the hour and not the ground under it.
    Ground,
    /// What the ground carries (bed faces and outlines, trunks): the hour in full.
    Soil,
    /// What grows: warms and cools, but stays recognisably green.
    Foliage,
    /// Selection: stays findable at any hour.
    Accent,
}

impl Role {
    fn weight(self) -> f32 {
        match self {
            Self::Ground => 0.12,
            Self::Soil => 0.9,
            Self::Foliage => 0.55,
            Self::Accent => 0.12,
        }
    }
}

/// How much less a bright mark takes: white times orange is peach, dark gray times
/// orange is barely brown, so one rule keeps a light theme pastel and a dark one rich.
const RELIEF: f32 = 0.65;

/// One moment of the curve. Between keys everything eases.
#[derive(Clone, Copy)]
struct Key {
    hour: f32,
    /// The filter for a dark, a middling and a bright mark, each channel 0..=1.
    tones: [[f32; 3]; 3],
    /// How much of the filter a mark takes at most.
    strength: f32,
    /// Brightness multiplier at full strength: above 1 the sun lights marks, below 1
    /// the night dims them.
    glow: f32,
    /// Which way and how far a shadow falls: -1 left, 1 right; 0..1 long.
    shadow_dx: f32,
    shadow_len: f32,
    shadow_alpha: f32,
}

/// Midnight: the moon is high, so shadows are short and centred, and the lean that
/// dusk leaves and dawn takes up swings through here without anyone seeing it turn.
const NIGHT: Key = Key {
    hour: 0.,
    tones: [[0.30, 0.40, 1.], [0.42, 0.62, 1.], [0.72, 0.92, 1.]],
    strength: 0.65,
    glow: 0.92,
    shadow_dx: 0.,
    shadow_len: 0.35,
    shadow_alpha: 0.24,
};
/// Night holds until the first light, so 3:00 is still night and not half dawn.
const SMALL_HOURS: Key = Key {
    hour: 4.5,
    shadow_dx: -0.6,
    shadow_len: 0.5,
    ..NIGHT
};
const DAWN: Key = Key {
    hour: 6.,
    tones: [[0.70, 0.36, 0.90], [1., 0.50, 0.58], [1., 0.86, 0.52]],
    strength: 0.85,
    glow: 1.12,
    shadow_dx: -1.,
    shadow_len: 1.,
    shadow_alpha: 0.3,
};
const MORNING: Key = Key {
    hour: 8.5,
    tones: [[0.60, 0.74, 1.], [0.90, 1., 0.82], [1., 0.96, 0.70]],
    strength: 0.45,
    glow: 1.04,
    shadow_dx: -0.5,
    shadow_len: 0.6,
    shadow_alpha: 0.26,
};
/// Plain daylight: no filter, so the theme shows as designed.
const DAY: Key = Key {
    hour: 12.,
    tones: [[1.; 3]; 3],
    strength: 0.,
    glow: 1.,
    shadow_dx: 0.,
    shadow_len: 0.55,
    shadow_alpha: 0.26,
};
const AFTERNOON: Key = Key {
    hour: 15.5,
    tones: [[0.92, 0.56, 0.48], [1., 0.72, 0.36], [1., 0.92, 0.56]],
    strength: 0.55,
    glow: 1.1,
    shadow_dx: 0.5,
    shadow_len: 0.6,
    shadow_alpha: 0.26,
};
const GOLDEN: Key = Key {
    hour: 18.,
    tones: [[1., 0.16, 0.08], [1., 0.44, 0.04], [1., 0.82, 0.24]],
    strength: 1.,
    glow: 1.3,
    shadow_dx: 1.,
    shadow_len: 1.,
    shadow_alpha: 0.34,
};
const DUSK: Key = Key {
    hour: 20.,
    tones: [[0.34, 0.24, 1.], [0.88, 0.26, 0.92], [1., 0.58, 0.78]],
    strength: 0.95,
    glow: 1.15,
    shadow_dx: 0.8,
    shadow_len: 0.8,
    shadow_alpha: 0.28,
};
const LATE: Key = Key {
    hour: 21.5,
    shadow_dx: 0.6,
    shadow_len: 0.5,
    ..NIGHT
};
const MIDNIGHT: Key = Key { hour: 24., ..NIGHT };

/// The day, midnight to midnight; the last key is the first, so the curve wraps.
const KEYS: [Key; 10] = [
    NIGHT,
    SMALL_HOURS,
    DAWN,
    MORNING,
    DAY,
    AFTERNOON,
    GOLDEN,
    DUSK,
    LATE,
    MIDNIGHT,
];

/// The grade for one moment: what [`grade`](Self::grade) and the shadows read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Daylight {
    tones: [[f32; 3]; 3],
    strength: f32,
    glow: f32,
    shadow_dx: f32,
    shadow_len: f32,
    shadow_alpha: f32,
    on: bool,
}

/// How bright a colour looks: green counts most, blue least.
fn luma(rgb: Rgba) -> f32 {
    0.30 * rgb.r + 0.59 * rgb.g + 0.11 * rgb.b
}

impl Daylight {
    /// No grade: every colour passes through and the Garden keeps its plain look.
    pub(super) const fn off() -> Self {
        Self {
            tones: [[1.; 3]; 3],
            strength: 0.,
            glow: 1.,
            shadow_dx: 0.,
            shadow_len: 0.,
            shadow_alpha: 0.,
            on: false,
        }
    }

    /// The light at `minutes` after local midnight, `intensity` 0..=100 percent.
    pub(super) fn at(minutes: u16, intensity: u8) -> Self {
        if intensity == 0 {
            return Self::off();
        }
        let hour = f32::from(minutes % 1440) / 60.;
        // KEYS spans 0..24, so a window always holds the hour.
        let upper = KEYS
            .iter()
            .position(|key| key.hour > hour)
            .unwrap_or(KEYS.len() - 1)
            .max(1);
        let (a, b) = (KEYS[upper - 1], KEYS[upper]);
        let t = ((hour - a.hour) / (b.hour - a.hour)).clamp(0., 1.);
        // Ease in and out of every key, so the hour drifts and never turns a corner.
        let t = t * t * (3. - 2. * t);
        let mix = |x: f32, y: f32| x + (y - x) * t;
        let k = f32::from(intensity.min(100)) / 100.;
        Self {
            tones: [0, 1, 2].map(|tone| [0, 1, 2].map(|c| mix(a.tones[tone][c], b.tones[tone][c]))),
            strength: mix(a.strength, b.strength) * k,
            glow: mix(a.glow, b.glow),
            shadow_dx: mix(a.shadow_dx, b.shadow_dx),
            shadow_len: mix(a.shadow_len, b.shadow_len),
            shadow_alpha: mix(a.shadow_alpha, b.shadow_alpha) * k,
            on: true,
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    /// The filter for a mark of brightness `y`: shade below the middle, light above.
    fn filter(&self, y: f32) -> [f32; 3] {
        let [shade, mid, light] = self.tones;
        let (from, to, t) = if y < 0.5 {
            (shade, mid, y * 2.)
        } else {
            (mid, light, (y - 0.5) * 2.)
        };
        [0, 1, 2].map(|c| from[c] + (to[c] - from[c]) * t)
    }

    /// `color` as this hour lights it. Alpha is kept.
    pub(super) fn grade(&self, color: Hsla, role: Role) -> Hsla {
        if !self.on {
            return color;
        }
        let rgb = Rgba::from(color);
        let y = luma(rgb);
        let tone = self.filter(y);
        let lit = Rgba {
            r: rgb.r * tone[0],
            g: rgb.g * tone[1],
            b: rgb.b * tone[2],
            a: rgb.a,
        };
        let seen = luma(lit);
        if seen < 1e-4 {
            return color;
        }
        // The mark's own brightness back (times the glow): a filter alone would dim a
        // dark mark to mud, and the hue is what the hour is for. Capped where the
        // brightest channel reaches white, so a bright mark keeps its hue and does not
        // clip toward yellow.
        let restore = (y * self.glow / seen).min(1. / lit.r.max(lit.g).max(lit.b));
        let k = self.strength * role.weight() * (1. - RELIEF * y * y);
        let take = |own: f32, lit: f32| (own + (lit * restore - own) * k).clamp(0., 1.);
        Rgba {
            r: take(rgb.r, lit.r),
            g: take(rgb.g, lit.g),
            b: take(rgb.b, lit.b),
            a: rgb.a,
        }
        .into()
    }

    /// Shadow colour over `ground`: the hour's shade tone, darkened, so golden shadows
    /// are deep red and night shadows navy, never flat black. On a bright ground the
    /// shadow is paler and fainter, so a light theme keeps its pastel mood.
    pub(super) fn shadow(&self, ground: Hsla) -> Hsla {
        let y = luma(Rgba::from(ground));
        let depth = 0.3 + 0.25 * y;
        let [r, g, b] = self.tones[0];
        Rgba {
            r: r * depth,
            g: g * depth,
            b: b * depth,
            a: self.shadow_alpha * (1. - 0.4 * y),
        }
        .into()
    }

    /// Where a shadow of height `rem` falls from its foot, in world pixels. Long and
    /// to the east at dawn, short at noon, long and to the west at golden hour.
    pub(super) fn shadow_offset(&self, rem: f32) -> (f32, f32) {
        (
            self.shadow_dx * self.shadow_len * rem * 0.5,
            self.shadow_len * rem * 0.12,
        )
    }
}

/// Minutes after local midnight now.
pub(super) fn local_minutes() -> u16 {
    let now = jiff::ZonedDateTime::now();
    (now.hour() as u16) * 60 + now.minute() as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::hsla;

    fn gray() -> Hsla {
        hsla(0.6, 0.05, 0.3, 1.)
    }

    /// How far a role moves `color` in the hour, summed over channels.
    fn shift(day: Daylight, color: Hsla, role: Role) -> f32 {
        let (a, b) = (Rgba::from(color), Rgba::from(day.grade(color, role)));
        (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs()
    }

    /// The hue of an RGB triple in degrees: red 0, orange 30, yellow 60, blue 240.
    fn hue([r, g, b]: [f32; 3]) -> f32 {
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let d = max - min;
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.)
        } else if max == g {
            (b - r) / d + 2.
        } else {
            (r - g) / d + 4.
        };
        h * 60.
    }

    #[test]
    fn off_is_the_identity() {
        let color = gray();
        for day in [Daylight::off(), Daylight::at(18 * 60, 0)] {
            assert_eq!(day.grade(color, Role::Ground), color);
            assert!(!day.is_on());
        }
    }

    #[test]
    fn midday_leaves_the_theme_alone() {
        let day = Daylight::at(12 * 60, 100);
        let color = gray();
        let graded = day.grade(color, Role::Soil);
        let (a, b) = (Rgba::from(color), Rgba::from(graded));
        assert!((a.r - b.r).abs() < 1e-3 && (a.g - b.g).abs() < 1e-3 && (a.b - b.b).abs() < 1e-3);
    }

    #[test]
    fn golden_hour_warms_and_night_cools_any_base() {
        // A gray base and a blue base both lean the same way (red against blue),
        // so a theme's base colour never needs its own rule.
        let lean = |color: Hsla| {
            let rgb = Rgba::from(color);
            rgb.r / rgb.b
        };
        for base in [gray(), hsla(0.6, 0.5, 0.3, 1.)] {
            let golden = Daylight::at(18 * 60, 100).grade(base, Role::Soil);
            let night = Daylight::at(23 * 60, 100).grade(base, Role::Soil);
            assert!(lean(golden) > lean(base), "{golden:?}");
            assert!(lean(night) < lean(base), "{night:?}");
        }
    }

    #[test]
    fn the_pane_barely_moves_and_the_world_takes_the_hour() {
        // The user's rule: the ground under the Garden is little affected, the marks on
        // it fully. Every hour, on a dark and a light base.
        for minutes in (0..1440).step_by(30) {
            let day = Daylight::at(minutes, 100);
            for base in [hsla(0.62, 0.12, 0.16, 1.), hsla(0.62, 0.05, 0.99, 1.)] {
                let ground = shift(day, base, Role::Ground);
                assert!(ground < 0.1, "{minutes} {ground}");
                assert!(
                    ground * 4. <= shift(day, base, Role::Soil) + 1e-4,
                    "{minutes}"
                );
            }
        }
        let golden = Daylight::at(18 * 60, 100);
        let dark = hsla(0.62, 0.12, 0.16, 1.);
        assert!(
            shift(golden, dark, Role::Soil) > 0.4,
            "a bed is plainly orange"
        );
    }

    #[test]
    fn bright_colours_stay_pastel_and_dark_ones_keep_the_mood() {
        // What the eye sees is a bed's darkest face (65% of its colour) over the
        // ground. On a light theme that is a hint of colour at golden hour, dusk and
        // night, never a fill; a dark theme's takes at least as much.
        let spread = |c: [f32; 3]| {
            c.iter().copied().fold(0., f32::max) - c.iter().copied().fold(1., f32::min)
        };
        let face = |day: Daylight, bed: Hsla, ground: Hsla| {
            let (bed, ground) = (
                Rgba::from(day.grade(bed, Role::Soil)),
                Rgba::from(day.grade(ground, Role::Ground)),
            );
            [(bed.r, ground.r), (bed.g, ground.g), (bed.b, ground.b)]
                .map(|(b, g)| g + (b - g) * 0.65)
        };
        let light = (hsla(0.62, 0.12, 0.87, 1.), hsla(0.62, 0.05, 0.99, 1.));
        let dark = (hsla(0.62, 0.12, 0.26, 1.), hsla(0.62, 0.12, 0.16, 1.));
        for hour in [18, 20, 23] {
            let day = Daylight::at(hour * 60, 100);
            let (pale, rich) = (face(day, light.0, light.1), face(day, dark.0, dark.1));
            assert!(spread(pale) < 0.3, "{hour}h {pale:?}");
            assert!(spread(rich) > spread(pale), "{hour}h {rich:?} {pale:?}");
        }
    }

    #[test]
    fn marks_rank_by_how_much_of_the_hour_they_take() {
        let day = Daylight::at(18 * 60, 100);
        let color = hsla(0.6, 0.8, 0.6, 1.);
        assert!(shift(day, color, Role::Accent) < shift(day, color, Role::Foliage));
        assert!(shift(day, color, Role::Foliage) < shift(day, color, Role::Soil));
        assert!(shift(day, color, Role::Ground) < shift(day, color, Role::Foliage));
    }

    #[test]
    fn golden_hour_reads_red_orange_and_yellow() {
        // Dark marks go red, middling ones orange, bright ones yellow; dusk is indigo,
        // magenta and pink; night stays in the blues.
        let golden = Daylight::at(18 * 60, 100).tones;
        let [shade, mid, light] = golden.map(hue);
        assert!(
            shade < mid && mid < light && light < 70.,
            "{shade} {mid} {light}"
        );
        assert!(shade < 15. || shade > 345.);
        let dusk = Daylight::at(20 * 60, 100).tones;
        assert!((230. ..260.).contains(&hue(dusk[0])), "indigo shade");
        assert!((290. ..330.).contains(&hue(dusk[1])), "magenta mid");
        assert!(hue(dusk[2]) > 330., "pink light");
        for tone in Daylight::at(60, 100).tones {
            assert!((190. ..250.).contains(&hue(tone)), "night is blue {tone:?}");
        }
    }

    #[test]
    fn the_hour_eases_with_no_step_and_no_kink_across_the_whole_day() {
        // First difference: one minute never jumps, 23:59 to 00:00 included. Second
        // difference: the rate never turns a corner at a key, which a straight blend
        // between keys does and which reads as the light "catching".
        let at = |minutes: u16| Daylight::at(minutes % 1440, 100);
        let sample = |day: Daylight| {
            let mut v = vec![day.strength, day.glow, day.shadow_dx, day.shadow_alpha];
            v.extend(day.tones.iter().flatten());
            v
        };
        for minutes in 0..1440u16 {
            let (a, b, c) = (
                sample(at(minutes)),
                sample(at(minutes + 1)),
                sample(at(minutes + 2)),
            );
            for i in 0..a.len() {
                assert!((b[i] - a[i]).abs() < 0.02, "{minutes} step {i}");
                assert!(
                    ((c[i] - b[i]) - (b[i] - a[i])).abs() < 0.001,
                    "{minutes} bend {i}"
                );
            }
        }
    }

    #[test]
    fn marks_drift_by_less_than_two_levels_a_minute() {
        // The Garden repaints once a minute, so each repaint must be too small to
        // see as a step: no channel of any mark moves by 2/255 between two minutes.
        let marks = [
            (hsla(0.62, 0.12, 0.26, 1.), Role::Soil),
            (hsla(0.62, 0.05, 0.87, 1.), Role::Soil),
            (hsla(0.39, 0.7, 0.58, 1.), Role::Foliage),
            (hsla(0.62, 0.12, 0.7, 1.), Role::Foliage),
            (hsla(0.62, 0.12, 0.16, 1.), Role::Ground),
        ];
        for (color, role) in marks {
            let rgb =
                |minutes: u16| Rgba::from(Daylight::at(minutes % 1440, 100).grade(color, role));
            for minutes in 0..1440u16 {
                let (a, b) = (rgb(minutes), rgb(minutes + 1));
                for (x, y) in [(a.r, b.r), (a.g, b.g), (a.b, b.b)] {
                    assert!((x - y).abs() < 2. / 255., "{minutes} {color:?}");
                }
            }
        }
    }

    #[test]
    fn grading_keeps_brightness_in_range_so_the_garden_stays_consistent() {
        // Hue moves with the hour; brightness barely does (the glow lights a little by
        // day and dims a little by night), so contrast between marks survives.
        for minutes in (0..1440).step_by(7) {
            let day = Daylight::at(minutes, 100);
            for color in [
                hsla(0., 0., 0., 1.),
                hsla(0., 0., 1., 0.4),
                hsla(0.33, 1., 0.5, 1.),
                hsla(0.62, 0.12, 0.26, 1.),
                hsla(0.62, 0.12, 0.87, 1.),
                gray(),
            ] {
                for role in [Role::Ground, Role::Soil, Role::Foliage, Role::Accent] {
                    let graded = day.grade(color, role);
                    let (a, b) = (Rgba::from(color), Rgba::from(graded));
                    assert!(graded.a == color.a);
                    for channel in [b.r, b.g, b.b] {
                        assert!((0. ..=1.).contains(&channel), "{minutes} {graded:?}");
                    }
                    let (before, after) = (luma(a), luma(b));
                    assert!(after >= before * 0.8 - 1e-3, "{minutes} dimmed {color:?}");
                    assert!(after <= before * 1.35 + 1e-3, "{minutes} blown {color:?}");
                }
            }
        }
    }

    #[test]
    fn shadows_follow_the_sun_in_the_hours_shade() {
        let at = |hour: u16| Daylight::at(hour * 60, 100).shadow_offset(16.);
        // Dawn throws west (left), golden hour east (right), noon is short.
        assert!(at(6).0 < 0. && at(18).0 > 0.);
        assert!(at(12).0.abs() < at(6).0.abs());
        let (dark, light) = (hsla(0., 0., 0.1, 1.), hsla(0., 0., 0.95, 1.));
        let golden = Daylight::at(18 * 60, 100);
        assert!(golden.shadow(dark).a > golden.shadow(light).a);
        assert!(golden.shadow(light).a > 0.);
        // Never flat black: red at golden hour, navy at night.
        let (red, navy) = (
            Rgba::from(golden.shadow(dark)),
            Rgba::from(Daylight::at(23 * 60, 100).shadow(dark)),
        );
        assert!(red.r > red.g * 2. && red.r > red.b * 2., "{red:?}");
        assert!(navy.b > navy.r * 2. && navy.b > navy.g, "{navy:?}");
    }
}
