//! The Garden's weather: a wind that follows the date and the clock.
//!
//! Everything here is a pure function of a date and the seconds into its day, so the same
//! moment has the same wind on every launch and in every window, a still hour is exactly
//! still, and a test can walk a whole year. The wind is a slow level (the day's own
//! character, an afternoon peak, a drift every three hours) under quick gusts that cross the
//! world along the day's direction, and each plant sways on its own phase round the lean.
//! It carries no data: like the light, it is the world's mood, not a fact about a note.

use super::*;
use std::f32::consts::TAU;

/// Below this level nothing moves, so nothing repaints.
pub(super) const STILL: f32 = 0.04;

/// A day's wind: its character from its date, its slow course through the hours.
fn day_seed(date: jiff::civil::Date) -> u64 {
    let key = ((date.year() as u64) << 16) | ((date.month() as u64) << 8) | date.day() as u64;
    key.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// How windy a day is, 0 to 1: squared, so most days are light, a quarter are windy and one
/// in six is nearly still.
fn day_base(seed: u64) -> f32 {
    jitter(seed, 0).powi(2)
}

/// The wind at an afternoon's peak against the small hours: warm ground stirs the air.
fn afternoon(hour: f32) -> f32 {
    0.7 + 0.3 * (TAU * (hour - 15.) / 24.).cos()
}

/// The level every three hours of `date`: the day's character, the time of day and a drift
/// of its own, so some hours are calmer than their neighbours.
fn knot(date: jiff::civil::Date, k: usize) -> f32 {
    let seed = day_seed(date);
    day_base(seed) * afternoon(k as f32 * 3.) * (0.55 + 0.9 * jitter(seed, 10 + k as u32))
}

/// Where the wind blows toward on a day, at each knot, as a unit vector on screen
/// (x to the right, y down): a direction a day with a drift of up to 35 degrees.
fn heading(date: jiff::civil::Date, k: usize) -> (f32, f32) {
    let seed = day_seed(date);
    let angle = TAU * jitter(seed, 1) + 0.6 * (TAU * (k as f32 / 8. + jitter(seed, 2))).sin();
    (angle.cos(), angle.sin())
}

/// Ease between two knots: no kink where one meets the next.
fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

/// The three gusts: their period in seconds and their weight. Unrelated periods, so the
/// pattern does not repeat in a way an eye can find.
const GUSTS: [(f64, f32); 3] = [(4.7, 0.5), (7.3, 0.3), (2.9, 0.2)];
/// How fast a gust front crosses the world, in rems a second.
const SPEED: f32 = 8.;
/// How much of its lean a plant sways round, and how much of its height a full lean is.
const FLUTTER: f32 = 0.45;
pub(super) const BEND: f32 = 0.3;

/// The wind at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Wind {
    /// The slow level, 0 to 1.
    level: f32,
    /// How much the gusts take from the level, 0 to 1: a light breeze is steadier than a gale.
    gustiness: f32,
    /// Where it blows toward.
    heading: (f32, f32),
    /// Each gust's wave and the plants' flutter, in radians now.
    waves: [f32; 3],
    flutter: f32,
    /// What turns a gust's phase by the distance it has travelled, per rem along the wind.
    spread: [f32; 3],
}

impl Default for Wind {
    fn default() -> Self {
        Self::still()
    }
}

#[cfg(test)]
thread_local! {
    /// The wind a test sees instead of the clock's: dead air unless the test sets one, so
    /// no test depends on the date.
    pub(super) static CLOCK: std::cell::Cell<Wind> = const { std::cell::Cell::new(Wind::still()) };
}

impl Wind {
    /// Dead air: the first-run preview and the Legend's pictures stand in it.
    pub(super) const fn still() -> Self {
        Self {
            level: 0.,
            gustiness: 0.,
            heading: (1., 0.),
            waves: [0.; 3],
            flutter: 0.,
            spread: [0.; 3],
        }
    }

    /// A steady wind of `level`, for a test that must not depend on the date.
    #[cfg(test)]
    pub(super) fn steady(level: f32) -> Self {
        Self {
            level,
            gustiness: 0.5,
            heading: (1., 0.),
            waves: [1., 2., 3.],
            flutter: 1.,
            spread: GUSTS.map(|(period, _)| TAU / (period as f32 * SPEED)),
        }
    }

    /// The wind `secs` seconds after local midnight on `date`.
    pub(super) fn at(date: jiff::civil::Date, secs: f64) -> Self {
        let hours = (secs / 3600.) as f32;
        let k = ((hours / 3.).floor() as usize).min(7);
        let t = smooth(hours / 3. - k as f32);
        // The knot after the last is tomorrow's first, so the day joins the next with no step.
        let (next, after) = if k == 7 {
            (date.tomorrow().unwrap_or(date), 0)
        } else {
            (date, k + 1)
        };
        let level = (knot(date, k) + (knot(next, after) - knot(date, k)) * t).clamp(0., 1.);
        let (a, b) = (heading(date, k), heading(next, after));
        let heading = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let seed = day_seed(date);
        let wave = |gust: usize| {
            let (period, _) = GUSTS[gust];
            let turns = (secs / period).fract() as f32;
            turns * TAU + TAU * jitter(seed, 20 + gust as u32)
        };
        Self {
            level,
            gustiness: 0.35 + 0.4 * level,
            heading,
            waves: [wave(0), wave(1), wave(2)],
            // Plants sway about once every 1.6 seconds.
            flutter: ((secs / 1.6).fract() as f32) * TAU,
            spread: GUSTS.map(|(period, _)| TAU / (period as f32 * SPEED)),
        }
    }

    /// The wind now, on the local clock.
    pub(super) fn now() -> Self {
        #[cfg(test)]
        return CLOCK.with(std::cell::Cell::get);
        #[cfg(not(test))]
        Self::from_clock()
    }

    #[cfg(not(test))]
    fn from_clock() -> Self {
        let now = jiff::ZonedDateTime::now();
        let secs = f64::from(now.hour()) * 3600.
            + f64::from(now.minute()) * 60.
            + f64::from(now.second())
            + f64::from(now.subsec_nanosecond()) * 1e-9;
        Self::at(now.date(), secs)
    }

    /// Whether anything moves: a still day adds no repaint.
    pub(super) fn moving(&self) -> bool {
        self.level >= STILL
    }

    /// The level now, 0 to 1.
    #[cfg(test)]
    pub(super) fn level(&self) -> f32 {
        self.level
    }

    /// What to call it.
    pub(super) fn name(&self) -> &'static str {
        match self.level {
            l if l < STILL => "Still",
            l if l < 0.2 => "Light",
            l if l < 0.5 => "Breezy",
            _ => "Windy",
        }
    }

    /// The gusts' share at a world point `along` rems down the wind: 0 in a lull, 1 at a
    /// front's crest.
    fn gust(&self, along: f32) -> f32 {
        let swing: f32 = GUSTS
            .iter()
            .enumerate()
            .map(|(i, (_, weight))| weight * (self.waves[i] - self.spread[i] * along).sin())
            .sum();
        0.5 + 0.5 * swing
    }

    /// How far a world point is down the wind, in rems.
    fn along(&self, x: f32, y: f32, rem: f32) -> f32 {
        (x * self.heading.0 + y * self.heading.1) / rem
    }

    /// How hard the wind pushes `along` rems down it, 0 to 1: the level, taken down by the
    /// lulls between gusts.
    fn push(&self, along: f32) -> f32 {
        self.level * (1. - self.gustiness + self.gustiness * self.gust(along))
    }

    /// Which way things lean and how far: the wind's share along the screen, with a little of
    /// its sign kept even when it blows across the view, so a bed always leans together.
    fn mean(&self) -> f32 {
        0.65 * self.heading.0 + 0.35 * (3. * self.heading.0).tanh()
    }

    /// The lean of whatever stands at a world point, as a signed share of a full bend (`+1`
    /// bends to the right): the wind's push along the screen, with no flutter. For the wood
    /// and the grass, which lean with the gusts and do not shiver.
    pub(super) fn lean(&self, x: f32, y: f32, rem: f32) -> f32 {
        self.push(self.along(x, y, rem)) * self.mean()
    }

    /// [`lean`](Self::lean) with a flower's flutter round it. The flutter travels with the
    /// gusts, so a bed sways in waves, and `seed` (the plant's) keeps neighbours a little
    /// out of step.
    pub(super) fn sway(&self, x: f32, y: f32, rem: f32, seed: u64) -> f32 {
        if !self.moving() {
            return 0.;
        }
        let along = self.along(x, y, rem);
        let own = (jitter(seed, 5) - 0.5) * 1.4;
        self.push(along) * (self.mean() + FLUTTER * (self.flutter - 0.3 * along + own).sin())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: i16, month: i8, day: i8) -> jiff::civil::Date {
        jiff::civil::date(year, month, day)
    }

    /// Every day of two years: its peak level over the day, read every half hour.
    fn peaks() -> Vec<f32> {
        let mut day = date(2026, 1, 1);
        let mut peaks = Vec::new();
        for _ in 0..730 {
            let peak = (0..48)
                .map(|half| Wind::at(day, f64::from(half) * 1800.).level())
                .fold(0., f32::max);
            peaks.push(peak);
            day = day.tomorrow().expect("a day");
        }
        peaks
    }

    #[test]
    fn the_same_moment_has_the_same_wind() {
        let a = Wind::at(date(2026, 12, 17), 51_234.5);
        assert_eq!(a, Wind::at(date(2026, 12, 17), 51_234.5));
        assert_ne!(a, Wind::at(date(2026, 12, 18), 51_234.5), "another day");
    }

    #[test]
    fn days_differ_a_sixth_are_nearly_still_and_a_quarter_windy() {
        let peaks = peaks();
        let share = |keep: fn(&f32) -> bool| {
            peaks.iter().filter(|p| keep(p)).count() as f32 / peaks.len() as f32
        };
        let (still, windy) = (share(|p| *p < 0.10), share(|p| *p > 0.60));
        assert!(
            (0.10..=0.22).contains(&still),
            "{still} of days are nearly still"
        );
        assert!((0.18..=0.32).contains(&windy), "{windy} of days are windy");
        // And everything between: light and breezy days exist too.
        assert!(share(|p| (0.10..0.30).contains(p)) > 0.2);
        assert!(share(|p| (0.30..=0.60).contains(p)) > 0.2);
    }

    #[test]
    fn the_afternoon_is_the_windiest_part_of_the_day_on_average() {
        let mean = |hour: f64| {
            let mut day = date(2026, 1, 1);
            let mut sum = 0.;
            for _ in 0..365 {
                sum += Wind::at(day, hour * 3600.).level();
                day = day.tomorrow().expect("a day");
            }
            sum / 365.
        };
        assert!(
            mean(15.) > mean(3.) * 1.5,
            "{} against {}",
            mean(15.),
            mean(3.)
        );
    }

    #[test]
    fn the_wind_is_continuous_across_minutes_and_midnight() {
        // A level moves slowly, and it joins the next day's with no step.
        let mut day = date(2026, 3, 1);
        for _ in 0..60 {
            let mut last = Wind::at(day, 0.);
            for minute in 1..=1440 {
                let now = Wind::at(day, f64::from(minute) * 60.);
                assert!(
                    (now.level - last.level).abs() < 0.02,
                    "{day} at minute {minute}"
                );
                assert!((now.heading.0 - last.heading.0).abs() < 0.05);
                last = now;
            }
            // The last minute of a day and the first of the next are one moment.
            let tomorrow = day.tomorrow().expect("a day");
            let (end, start) = (Wind::at(day, 86_400. - 1e-3), Wind::at(tomorrow, 0.));
            assert!((end.level - start.level).abs() < 1e-3, "{day}");
            assert!((end.heading.0 - start.heading.0).abs() < 1e-3, "{day}");
            day = tomorrow;
        }
    }

    #[test]
    fn a_still_hour_does_not_move_and_a_windy_one_does() {
        let still = Wind::still();
        assert!(!still.moving() && still.sway(10., 10., 16., 3) == 0.);
        // A windy afternoon: find one and check the plants move, each on its own.
        let mut day = date(2026, 1, 1);
        let windy = loop {
            let wind = Wind::at(day, 15. * 3600.);
            if wind.level() > 0.6 {
                break wind;
            }
            day = day.tomorrow().expect("a day");
        };
        assert!(windy.moving() && windy.name() == "Windy");
        let sways: Vec<f32> = (0..20).map(|i| windy.sway(100., 100., 16., i)).collect();
        let (low, high) = sways
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &s| (lo.min(s), hi.max(s)));
        assert!(
            high - low > 0.1,
            "neighbours move together: {low} to {high}"
        );
        assert!(sways.iter().all(|s| s.abs() <= 1.5), "{sways:?}");
    }

    #[test]
    fn a_gust_crosses_the_world_along_the_wind() {
        let mut day = date(2026, 1, 1);
        let wind = loop {
            let wind = Wind::at(day, 15. * 3600. + 7.3);
            if wind.level() > 0.5 {
                break wind;
            }
            day = day.tomorrow().expect("a day");
        };
        // Two points on a line down the wind see the same gust a little apart in time:
        // the front reaches the far one later. Their pushes differ now, and the far one
        // matches what the near one saw a moment ago.
        let (dx, dy) = wind.heading;
        let near = (50., 50.);
        let rems = 12.;
        let far = (near.0 + dx * 16. * rems, near.1 + dy * 16. * rems);
        // The wind's heading is not exactly a unit vector between two knots, so the
        // distance down it is `rems` of its length.
        let travel = f64::from(rems * (dx * dx + dy * dy) / SPEED);
        let earlier = Wind::at(day, 15. * 3600. + 7.3 - travel);
        let (a, b) = (
            wind.push(wind.along(far.0, far.1, 16.)),
            earlier.push(earlier.along(near.0, near.1, 16.)),
        );
        // The far point sees now the gust the near one saw a front's travel ago (the level
        // moves a hair in a second and a half).
        assert!((a - b).abs() < 0.03, "{a} against {b}");
        assert!(
            (1..8).any(|i| {
                let along = near.0 + 40. * i as f32;
                let there = wind.push(wind.along(along, near.1, 16.));
                (there - wind.push(wind.along(near.0, near.1, 16.))).abs() > 0.01
            }),
            "the gust is the same everywhere at once"
        );
    }

    #[test]
    fn names_follow_the_level() {
        let at = |level: f32| {
            Wind {
                level,
                ..Wind::still()
            }
            .name()
        };
        assert_eq!(
            [at(0.), at(0.1), at(0.3), at(0.9)],
            ["Still", "Light", "Breezy", "Windy"]
        );
    }
}
