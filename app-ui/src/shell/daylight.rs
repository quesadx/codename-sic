//! The Garden's time of day: a colour grade, not a shader.
//!
//! The Garden paints a handful of batched paths per frame, so grading the dozen
//! colours it uses costs nothing, and the paint code stays as it is. The grade
//! multiplies a colour by the hour's tint (a physical read of light on a surface),
//! so it works on any theme: the theme's base gray goes orange at golden hour, a
//! blue base would go the same way, and contrast between marks survives because
//! every mark is scaled alike.

use gpui_kit::{Hsla, Rgba};

/// How much of the hour's tint a mark takes. Weights, not hues, so a theme with
/// another base colour needs no new rules.
#[derive(Clone, Copy)]
pub(super) enum Role {
    /// The theme's base fill under the world.
    Ground,
    /// Translucent marks laid over the ground (slab faces, outlines, shadows' tint
    /// base): the ground already carries the hour, so they take only part of it or
    /// the tint would stack twice.
    Soil,
    /// What grows: stays recognisably green.
    Foliage,
    /// Selection: stays findable at any hour.
    Accent,
}

impl Role {
    fn weight(self) -> f32 {
        match self {
            Self::Ground => 1.,
            Self::Soil => 0.55,
            Self::Foliage => 0.85,
            Self::Accent => 0.15,
        }
    }
}

/// One moment of the curve. Between keys everything blends linearly.
#[derive(Clone, Copy)]
struct Key {
    hour: f32,
    /// Multiplied into a colour at full strength; the largest channel is 1.
    tint: [f32; 3],
    strength: f32,
    /// Brightness multiplier at full strength.
    dim: f32,
    /// Which way and how far a shadow falls: -1 left, 1 right; 0..1 long.
    shadow_dx: f32,
    shadow_len: f32,
    shadow_alpha: f32,
}

const NIGHT: Key = Key {
    hour: 0.,
    tint: [0.58, 0.62, 1.],
    strength: 0.85,
    dim: 0.85,
    shadow_dx: 0.4,
    shadow_len: 0.5,
    shadow_alpha: 0.2,
};
const DAWN: Key = Key {
    hour: 6.,
    tint: [1., 0.82, 0.9],
    strength: 0.6,
    dim: 0.97,
    shadow_dx: -1.,
    shadow_len: 1.,
    shadow_alpha: 0.26,
};
const MORNING: Key = Key {
    hour: 9.,
    tint: [1., 1., 1.],
    strength: 0.,
    dim: 1.,
    shadow_dx: -0.5,
    shadow_len: 0.6,
    shadow_alpha: 0.22,
};
const AFTERNOON: Key = Key {
    hour: 16.,
    shadow_dx: 0.5,
    ..MORNING
};
const GOLDEN: Key = Key {
    hour: 18.,
    tint: [1., 0.72, 0.42],
    strength: 0.9,
    dim: 0.95,
    shadow_dx: 1.,
    shadow_len: 1.,
    shadow_alpha: 0.3,
};
const DUSK: Key = Key {
    hour: 20.,
    tint: [0.85, 0.62, 1.],
    strength: 0.75,
    dim: 0.9,
    shadow_dx: 0.8,
    shadow_len: 0.8,
    shadow_alpha: 0.24,
};
const LATE: Key = Key { hour: 22., ..NIGHT };
const MIDNIGHT: Key = Key { hour: 24., ..NIGHT };

/// The day, midnight to midnight; the last key is the first, so the curve wraps.
const KEYS: [Key; 8] = [
    NIGHT, DAWN, MORNING, AFTERNOON, GOLDEN, DUSK, LATE, MIDNIGHT,
];

/// The grade for one moment: what [`grade`](Self::grade) and the shadows read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Daylight {
    tint: [f32; 3],
    strength: f32,
    dim: f32,
    shadow_dx: f32,
    shadow_len: f32,
    shadow_alpha: f32,
    on: bool,
}

impl Daylight {
    /// No grade: every colour passes through and the Garden keeps its plain look.
    pub(super) const fn off() -> Self {
        Self {
            tint: [1.; 3],
            strength: 0.,
            dim: 1.,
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
        let mix = |x: f32, y: f32| x + (y - x) * t;
        let k = f32::from(intensity.min(100)) / 100.;
        Self {
            tint: [0, 1, 2].map(|i| mix(a.tint[i], b.tint[i])),
            strength: mix(a.strength, b.strength) * k,
            dim: mix(a.dim, b.dim),
            shadow_dx: mix(a.shadow_dx, b.shadow_dx),
            shadow_len: mix(a.shadow_len, b.shadow_len),
            shadow_alpha: mix(a.shadow_alpha, b.shadow_alpha) * k,
            on: true,
        }
    }

    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    /// `color` as this hour lights it. Alpha is kept.
    pub(super) fn grade(&self, color: Hsla, role: Role) -> Hsla {
        if !self.on {
            return color;
        }
        let rgb = Rgba::from(color);
        // A bright surface shows a tint far more than a dark one (white × orange is
        // peach, dark gray × orange is barely brown), so bright marks take much less
        // of it: a light theme lands on pastel, a dark one keeps its full mood, with
        // no rule per theme.
        let luma = (rgb.r + rgb.g + rgb.b) / 3.;
        let k = self.strength * role.weight() * (1. - 0.65 * luma * luma);
        let light = 1. + (self.dim - 1.) * k;
        let lit =
            |channel: f32, tint: f32| (channel * (1. + (tint - 1.) * k) * light).clamp(0., 1.);
        Rgba {
            r: lit(rgb.r, self.tint[0]),
            g: lit(rgb.g, self.tint[1]),
            b: lit(rgb.b, self.tint[2]),
            a: rgb.a,
        }
        .into()
    }

    /// Shadow colour over `ground`: the hour's tint, darkened, so golden shadows are
    /// warm brown and night shadows deep blue, never flat black. On a bright ground
    /// the shadow is paler and fainter, so a light theme keeps its pastel mood.
    pub(super) fn shadow(&self, ground: Hsla) -> Hsla {
        let rgb = Rgba::from(ground);
        let luma = (rgb.r + rgb.g + rgb.b) / 3.;
        let depth = 0.3 + 0.25 * luma;
        Rgba {
            r: self.tint[0] * depth,
            g: self.tint[1] * depth,
            b: self.tint[2] * depth,
            a: self.shadow_alpha * (1. - 0.4 * luma),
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
        let graded = day.grade(color, Role::Ground);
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
            let golden = Daylight::at(18 * 60, 100).grade(base, Role::Ground);
            let night = Daylight::at(23 * 60, 100).grade(base, Role::Ground);
            assert!(lean(golden) > lean(base), "{golden:?}");
            assert!(lean(night) < lean(base), "{night:?}");
        }
    }

    #[test]
    fn bright_colours_stay_pastel_and_overlays_take_less() {
        // White at golden hour and at night: a hint of colour, never a fill.
        let spread = |color: Hsla| {
            let rgb = Rgba::from(color);
            rgb.r.max(rgb.g).max(rgb.b) - rgb.r.min(rgb.g).min(rgb.b)
        };
        let white = hsla(0., 0., 0.99, 1.);
        for hour in [18, 20, 23] {
            let day = Daylight::at(hour * 60, 100);
            let ground = day.grade(white, Role::Ground);
            assert!(spread(ground) < 0.2, "{hour}h {ground:?}");
            assert!(spread(day.grade(white, Role::Soil)) < spread(ground));
        }
        // A dark base keeps its full mood: at least twice the pastel white's share.
        let night = Daylight::at(23 * 60, 100);
        let dark = night.grade(hsla(0., 0., 0.15, 1.), Role::Ground);
        let (a, b) = (Rgba::from(hsla(0., 0., 0.15, 1.)), Rgba::from(dark));
        assert!((b.b / b.r) > (a.b / a.r) * 1.4);
    }

    #[test]
    fn the_accent_moves_less_than_the_ground() {
        let day = Daylight::at(18 * 60, 100);
        let color = hsla(0.6, 0.8, 0.6, 1.);
        let shift = |role| {
            let (a, b) = (Rgba::from(color), Rgba::from(day.grade(color, role)));
            (a.r - b.r).abs() + (a.g - b.g).abs() + (a.b - b.b).abs()
        };
        assert!(shift(Role::Accent) < shift(Role::Foliage));
        assert!(shift(Role::Foliage) < shift(Role::Ground));
    }

    #[test]
    fn the_curve_is_continuous_and_wraps_midnight() {
        let step = |minutes: u16| Daylight::at(minutes, 100);
        let distance = |a: Daylight, b: Daylight| {
            (a.strength - b.strength).abs()
                + (a.dim - b.dim).abs()
                + (a.shadow_dx - b.shadow_dx).abs()
                + (0..3).map(|i| (a.tint[i] - b.tint[i]).abs()).sum::<f32>()
        };
        for minutes in 0..1440 {
            // One minute never jumps; 23:59 to 00:00 included.
            let next = (minutes + 1) % 1440;
            assert!(distance(step(minutes), step(next)) < 0.05, "{minutes}");
        }
    }

    #[test]
    fn grading_stays_in_range_and_never_goes_black() {
        for minutes in (0..1440).step_by(7) {
            let day = Daylight::at(minutes, 100);
            for color in [
                hsla(0., 0., 0., 1.),
                hsla(0., 0., 1., 0.4),
                hsla(0.33, 1., 0.5, 1.),
                gray(),
            ] {
                for role in [Role::Ground, Role::Foliage, Role::Accent] {
                    let graded = day.grade(color, role);
                    let (a, b) = (Rgba::from(color), Rgba::from(graded));
                    assert!(graded.a == color.a);
                    for (x, y) in [(a.r, b.r), (a.g, b.g), (a.b, b.b)] {
                        assert!((0. ..=1.).contains(&y));
                        // Dim and tint together cost at most about 60% of a channel.
                        assert!(y >= x * 0.4 - 1e-4, "{minutes} {x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn shadows_follow_the_sun() {
        let at = |hour: u16| Daylight::at(hour * 60, 100).shadow_offset(16.);
        // Dawn throws west (left), golden hour east (right), noon is short.
        assert!(at(6).0 < 0. && at(18).0 > 0.);
        assert!(at(12).0.abs() < at(6).0.abs());
        let (dark, light) = (hsla(0., 0., 0.1, 1.), hsla(0., 0., 0.95, 1.));
        let golden = Daylight::at(18 * 60, 100);
        assert!(golden.shadow(dark).a > golden.shadow(light).a);
        assert!(golden.shadow(light).a > 0.);
    }
}
