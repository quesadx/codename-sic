//! Natural-language task capture (D-0047).
//!
//! `parse` reads one line of typed text and splits it into a title plus the dates,
//! times and priority written at its end. The grammar is small on purpose:
//!
//! - dates: `today`, `tomorrow`, weekday names (the next one strictly after today),
//!   `next fri`, `next week` (its Monday), `in 3d`, `in 2 days`, zero-padded `MM-DD` / `MM/DD` (next
//!   occurrence), `dec 18` and `YYYY-MM-DD`;
//! - priority: `!high`, `!medium`, `!med`, `!low`, `!highest`, `!lowest`;
//! - times: `14:00`, `2pm`, `2:30pm` and ranges `14:00-16:00`, `2-4pm`. A bare number is
//!   never a time. A time with no date means today;
//! - repeat (needs a time): a weekday list `mon,wed` and/or `until 2027-05-30` make a
//!   weekly series; `until` with one day (`mon 10:00 until ...`) repeats on that day.
//!
//! **Trailing-token rule.** Tokens are read from the end of the line, one at a time and
//! in any order, and reading stops at the first word that is not a token. At most one
//! date, one time and one priority are taken; a repeat stays in the title. A token is
//! only taken while at least one word of title remains, so `Fri night party` and a
//! lone `fri` stay titles. A leading `\` turns the whole parse off.
//!
//! Input that already carries Obsidian Tasks marks (`… ⏫ 📅 2026-12-18`) reads back
//! the same way, so pasting a finished task line keeps its dates.

use jiff::ToSpan;
use jiff::civil::{Date, Time, Weekday};

use crate::task::Priority;

/// A time of day or a range, as typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureTime {
    pub start: Time,
    /// The end of a range such as `14:00-16:00`; None for a lone time.
    pub end: Option<Time>,
    /// The words as the user typed them.
    pub text: String,
}

impl CaptureTime {
    /// The typed end, else one hour after the start (D-0047). None when that would cross
    /// midnight (shortcut: events stay on one day, upgrade when the form has an end date).
    pub fn end_or_hour(&self) -> Option<Time> {
        self.end.or_else(|| {
            self.start
                .checked_add(1.hour())
                .ok()
                .filter(|end| *end > self.start)
        })
    }
}

/// One parsed capture line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    /// The words left once the trailing tokens are taken off, single-spaced.
    pub title: String,
    pub due: Option<Date>,
    pub priority: Option<Priority>,
    /// Makes the line an event; a task would keep it in its title.
    pub time: Option<CaptureTime>,
    /// A weekly series; only ever set together with `time`.
    pub repeat: Option<Repeat>,
}

/// Weekly repetition: Monday-first, deduplicated weekdays and an optional last day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Repeat {
    pub days: Vec<Weekday>,
    pub until: Option<Date>,
}

impl Capture {
    /// The text after the checkbox for a task: title, then the priority and due marks
    /// in Obsidian Tasks form. A time stays in the title.
    pub fn task_text(&self) -> String {
        let mut text = self.title.clone();
        if let Some(time) = &self.time {
            text.push(' ');
            text.push_str(&time.text);
        }
        if let Some(priority) = self.priority.and_then(Priority::symbol) {
            text.push(' ');
            text.push_str(priority);
        }
        if let Some(date) = self.due {
            text.push_str(&format!(" 📅 {date}"));
        }
        text
    }

    /// Whether the line named anything besides its title.
    pub fn has_tokens(&self) -> bool {
        self.due.is_some() || self.priority.is_some() || self.time.is_some()
    }
}

enum Token {
    Days(Vec<Weekday>),
    Date(Date),
    /// `until <date>`: the last day of a series.
    Until(Date),
    Priority(Priority),
    Time(CaptureTime),
}

/// Parse one capture line relative to `today`.
pub fn parse(input: &str, today: Date) -> Capture {
    let capture = parse_with(input, today, true);
    // A repeat without a time is no event: read the line again with repeats off so its
    // words stay in the title of a task.
    if capture.time.is_none() && capture.repeat.is_some() {
        return parse_with(input, today, false);
    }
    capture
}

fn parse_with(input: &str, today: Date, repeats: bool) -> Capture {
    let input = input.trim();
    if let Some(literal) = input.strip_prefix('\\') {
        return Capture {
            title: words(literal).join(" "),
            ..Capture::default()
        };
    }
    // A pasted task line keeps its own text, not a second checkbox.
    let input = ["- ", "* ", "+ "]
        .iter()
        .find_map(|marker| input.strip_prefix(marker))
        .map_or(input, str::trim_start);
    let input = ["[ ] ", "[x] ", "[X] ", "[-] ", "[/] "]
        .iter()
        .find_map(|checkbox| input.strip_prefix(checkbox))
        .unwrap_or(input);
    let words = words(input);
    let mut taken = vec![false; words.len()];
    let mut capture = Capture::default();
    let mut days = Vec::new();
    let mut until = None;
    let mut end = words.len();
    while end > 1 {
        let word = words[end - 1];
        // A tag is not metadata, but it never stops the scan either: `Call mom fri
        // #family` keeps its date and its tag.
        if word.len() > 1 && word.starts_with('#') {
            end -= 1;
            continue;
        }
        // A scheduled date is not a due date, and its mark must not come off without
        // it: `x ⏳ 2026-12-02` keeps both.
        if end >= 2 && words[end - 2] == "⏳" && iso_date(word).is_some() {
            break;
        }
        if let Some((token, consumed)) = phrase_token(&words[..end], today, repeats) {
            match token {
                Token::Until(date) => until = Some(date),
                Token::Days(list) if days.is_empty() => days = list,
                Token::Date(date) if capture.due.is_none() => capture.due = Some(date),
                Token::Priority(priority) if capture.priority.is_none() => {
                    capture.priority = Some(priority);
                }
                Token::Time(time) if capture.time.is_none() => capture.time = Some(time),
                _ => break,
            }
            taken[end - consumed..end].fill(true);
            end -= consumed;
            continue;
        }
        // `sun` is a word too (`Sit in the sun`): it names a day only after `on` or
        // before a token already taken (`Brunch sun 11am`).
        if word.eq_ignore_ascii_case("sun")
            && !(end >= 2 && words[end - 2].eq_ignore_ascii_case("on"))
            && !taken[end..].contains(&true)
        {
            break;
        }
        let Some(token) = token(word, today, repeats) else {
            break;
        };
        match token {
            Token::Days(list) if days.is_empty() => days = list,
            Token::Date(date) if capture.due.is_none() => capture.due = Some(date),
            Token::Priority(priority) if capture.priority.is_none() => {
                capture.priority = Some(priority);
            }
            Token::Time(time) if capture.time.is_none() => capture.time = Some(time),
            _ => break,
        }
        taken[end - 1] = true;
        end -= 1;
    }
    // `Dentist at 3pm`: the connector before a taken token goes with it; `until` too,
    // when no time made it a series and the date became the due date.
    if end >= 2
        && taken[end..].contains(&true)
        && ["at", "on", "by", "until"].contains(&words[end - 1].to_ascii_lowercase().as_str())
    {
        taken[end - 1] = true;
    }
    // A token always leaves at least one title word (D-0047), so a line that is nothing
    // but metadata keeps its first word as the title.
    if !taken.is_empty() && taken.iter().all(|taken| *taken) {
        taken[0] = false;
    }
    let title = words
        .iter()
        .zip(&taken)
        .filter(|(_, taken)| !**taken)
        .map(|(word, _)| *word)
        .collect::<Vec<_>>()
        .join(" ");
    capture.title = title;
    if capture.time.is_some() && capture.due.is_none() {
        capture.due = Some(today);
    }
    if !days.is_empty() || until.is_some() {
        if days.is_empty() {
            days.extend(capture.due.map(|due| due.weekday()));
        }
        capture.repeat = Some(Repeat { days, until });
    }
    capture
}

/// Tokens that span more than one word, read from the end of `words`: their value and
/// how many words they take.
fn phrase_token(words: &[&str], today: Date, repeats: bool) -> Option<(Token, usize)> {
    let n = words.len();
    let back = |count: usize| words.get(n.checked_sub(count)?).copied();
    let last = back(1)?;
    let lead = back(2);
    if repeats
        && lead.is_some_and(|lead| lead.eq_ignore_ascii_case("until"))
        && let Some(date) = iso_date(last)
    {
        return Some((Token::Until(date), 2));
    }
    if lead == Some("📅") {
        return iso_date(last).map(|date| (Token::Date(date), 2));
    }
    if lead.is_some_and(|lead| lead.eq_ignore_ascii_case("next")) {
        // Next week starts on its Monday, as in the date picker.
        if last.eq_ignore_ascii_case("week") {
            return keyword_date("mon", today).map(|date| (Token::Date(date), 2));
        }
        if let Some(date) = keyword_date(last, today) {
            return Some((Token::Date(date), 2));
        }
    }
    if lead.is_some_and(|lead| lead.eq_ignore_ascii_case("in"))
        && let Some(date) = relative_date(last, today)
    {
        return Some((Token::Date(date), 2));
    }
    // `in 2 days`, `in 3 weeks`: the unit is last, the count is two words back.
    if back(3).is_some_and(|lead| lead.eq_ignore_ascii_case("in"))
        && let Some(count) = lead.and_then(relative_count)
        && let Some(date) = relative_days(count, last, today)
    {
        return Some((Token::Date(date), 3));
    }
    if let Some(date) = lead.and_then(month_name).and_then(|month| {
        let day: i8 = last.parse().ok()?;
        next_month_day(today, month, day)
    }) {
        return Some((Token::Date(date), 2));
    }
    None
}

fn relative_count(word: &str) -> Option<i64> {
    let count: i64 = word.parse().ok()?;
    (1..=99).contains(&count).then_some(count)
}

fn relative_days(count: i64, unit: &str, today: Date) -> Option<Date> {
    match unit.to_ascii_lowercase().as_str() {
        "day" | "days" => today.checked_add(count.days()).ok(),
        "week" | "weeks" => today.checked_add(count.weeks()).ok(),
        _ => None,
    }
}

fn month_name(word: &str) -> Option<i8> {
    Some(match word.to_ascii_lowercase().as_str() {
        "jan" | "january" => 1,
        "feb" | "february" => 2,
        "mar" | "march" => 3,
        "apr" | "april" => 4,
        "may" => 5,
        "jun" | "june" => 6,
        "jul" | "july" => 7,
        "aug" | "august" => 8,
        "sep" | "sept" | "september" => 9,
        "oct" | "october" => 10,
        "nov" | "november" => 11,
        "dec" | "december" => 12,
        _ => return None,
    })
}

fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

fn token(word: &str, today: Date, repeats: bool) -> Option<Token> {
    if repeats && let Some(days) = day_list(word) {
        return Some(Token::Days(days));
    }
    if let Some(priority) = priority(word) {
        return Some(Token::Priority(priority));
    }
    if let Some(date) = iso_date(word)
        .or_else(|| word.strip_prefix("due:").and_then(iso_date))
        .or_else(|| keyword_date(word, today))
        .or_else(|| month_day(word, today))
    {
        return Some(Token::Date(date));
    }
    time(word).map(Token::Time)
}

/// `mon,wed`: two or more weekday names, deduplicated and Monday-first.
fn day_list(word: &str) -> Option<Vec<Weekday>> {
    let mut days = word
        .to_ascii_lowercase()
        .split(',')
        .map(weekday)
        .collect::<Option<Vec<_>>>()?;
    if days.len() < 2 {
        return None;
    }
    days.sort_by_key(|day| day.to_monday_zero_offset());
    days.dedup();
    Some(days)
}

fn priority(word: &str) -> Option<Priority> {
    match word.to_ascii_lowercase().as_str() {
        "!highest" | "🔺" => Some(Priority::Highest),
        "!high" | "⏫" => Some(Priority::High),
        "!medium" | "!med" | "🔼" => Some(Priority::Medium),
        "!low" | "🔽" => Some(Priority::Low),
        "!lowest" | "⏬" => Some(Priority::Lowest),
        _ => None,
    }
}

fn iso_date(word: &str) -> Option<Date> {
    let bytes = word.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if !word
        .bytes()
        .all(|byte| byte == b'-' || byte.is_ascii_digit())
    {
        return None;
    }
    word.parse().ok()
}

fn keyword_date(word: &str, today: Date) -> Option<Date> {
    let word = word.to_ascii_lowercase();
    match word.as_str() {
        "today" => Some(today),
        "tomorrow" => today.checked_add(1.day()).ok(),
        _ => {
            let weekday = weekday(&word)?;
            // Strictly after today: a weekday that names today means next week.
            let ahead = (i64::from(weekday.to_monday_zero_offset())
                - i64::from(today.weekday().to_monday_zero_offset()))
            .rem_euclid(7);
            today
                .checked_add(if ahead == 0 { 7 } else { ahead }.days())
                .ok()
        }
    }
}

fn weekday(word: &str) -> Option<Weekday> {
    Some(match word {
        "mon" | "monday" => Weekday::Monday,
        "tue" | "tues" | "tuesday" => Weekday::Tuesday,
        "wed" | "wednesday" => Weekday::Wednesday,
        "thu" | "thur" | "thurs" | "thursday" => Weekday::Thursday,
        "fri" | "friday" => Weekday::Friday,
        "sat" | "saturday" => Weekday::Saturday,
        "sun" | "sunday" => Weekday::Sunday,
        _ => return None,
    })
}

/// The `3d` or `2w` of `in 3d`.
fn relative_date(word: &str, today: Date) -> Option<Date> {
    let word = word.to_ascii_lowercase();
    let unit = word.chars().last()?;
    let digits = word.strip_suffix(unit)?;
    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let count: i64 = digits.parse().ok().filter(|count| *count >= 1)?;
    match unit {
        'd' => today.checked_add(count.days()).ok(),
        'w' => today.checked_add(count.weeks()).ok(),
        _ => None,
    }
}

/// Zero-padded `MM-DD`: the next such day, today included, rolling into later years.
fn month_day(word: &str, today: Date) -> Option<Date> {
    let bytes = word.as_bytes();
    if bytes.len() != 5 || !matches!(bytes[2], b'-' | b'/') {
        return None;
    }
    let month: i8 = word.get(..2)?.parse().ok()?;
    let day: i8 = word.get(3..)?.parse().ok()?;
    if !word
        .bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'-' | b'/'))
    {
        return None;
    }
    next_month_day(today, month, day)
}

/// The next `month`/`day` on or after `today`. Feb 29 is only valid some years, so look
/// a few years ahead.
fn next_month_day(today: Date, month: i8, day: i8) -> Option<Date> {
    (today.year()..today.year().saturating_add(9))
        .filter_map(|year| Date::new(year, month, day).ok())
        .find(|date| *date >= today)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Meridiem {
    Am,
    Pm,
}

struct Clock {
    hour: i8,
    minute: i8,
    meridiem: Option<Meridiem>,
    /// Typed as a bare hour: `2` in `2-4pm`.
    bare: bool,
}

fn time(word: &str) -> Option<CaptureTime> {
    let lower = word.to_ascii_lowercase();
    let (start, end) = match lower.split_once('-') {
        Some((first, second)) => {
            let second = clock(second, false)?;
            let first = clock(first, true)?;
            let (start, end) = range(first, second)?;
            (start, Some(end))
        }
        None => (to_time(&clock(&lower, false)?, None)?, None),
    };
    // An end before the start runs overnight, as in the event form, but only into the
    // small hours (`22:00-01:00`); `16:00-14:00` is more likely a typo than 22 hours.
    if end.is_some_and(|end| end == start || (end < start && end >= Time::constant(6, 0, 0, 0))) {
        return None;
    }
    Some(CaptureTime {
        start,
        end,
        text: word.to_owned(),
    })
}

/// Resolve both ends of a range, letting `2-4pm` lend its `pm` to the bare `2`.
fn range(first: Clock, second: Clock) -> Option<(Time, Time)> {
    let end_time = to_time(&second, None)?;
    if first.meridiem.is_none()
        && (first.bare || (1..=12).contains(&first.hour))
        && let Some(lent) = second.meridiem
    {
        let flipped = match lent {
            Meridiem::Am => Meridiem::Pm,
            Meridiem::Pm => Meridiem::Am,
        };
        // `11-1pm` means 11am-1pm: fall back to the other half when the end would
        // come first.
        for meridiem in [lent, flipped] {
            if let Some(start) = to_time(&first, Some(meridiem))
                && start < end_time
            {
                return Some((start, end_time));
            }
        }
        return None;
    }
    Some((to_time(&first, None)?, end_time))
}

/// A form's time field: `14:00`, `9:30`, `2pm`, `2:30 PM`, or a bare hour as 24-hour `9`.
pub fn parse_clock(text: &str) -> Option<Time> {
    let text = text.to_ascii_lowercase().replace(' ', "");
    let mut clock = clock(&text, true)?;
    // Alone in its own field a bare hour is not ambiguous, unlike `2` in `2-4pm`.
    clock.bare = false;
    to_time(&clock, None)
}

/// One clock face: `14:00`, `2pm`, `2:30pm`; a bare hour only when `allow_bare`.
fn clock(text: &str, allow_bare: bool) -> Option<Clock> {
    let (body, meridiem) = if let Some(body) = text.strip_suffix("am") {
        (body, Some(Meridiem::Am))
    } else if let Some(body) = text.strip_suffix("pm") {
        (body, Some(Meridiem::Pm))
    } else {
        (text, None)
    };
    let (hour, minute, bare) = match body.split_once(':') {
        Some((hour, minute)) => {
            if minute.len() != 2 {
                return None;
            }
            (hour, minute, false)
        }
        None => (body, "00", true),
    };
    if bare && meridiem.is_none() && !allow_bare {
        return None;
    }
    let digits = |text: &str, max: usize| -> Option<i8> {
        if text.is_empty() || text.len() > max || !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        text.parse().ok()
    };
    Some(Clock {
        hour: digits(hour, 2)?,
        minute: digits(minute, 2)?,
        meridiem,
        bare: bare && meridiem.is_none(),
    })
}

fn to_time(clock: &Clock, lent: Option<Meridiem>) -> Option<Time> {
    if clock.minute > 59 {
        return None;
    }
    let hour = match clock.meridiem.or(lent) {
        Some(meridiem) => {
            if !(1..=12).contains(&clock.hour) {
                return None;
            }
            clock.hour % 12 + if meridiem == Meridiem::Pm { 12 } else { 0 }
        }
        None if clock.bare => return None,
        None => {
            if clock.hour > 23 {
                return None;
            }
            clock.hour
        }
    };
    Time::new(hour, clock.minute, 0, 0).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// A Friday, so weekday arithmetic is checked against a fixed calendar.
    const TODAY: Date = Date::constant(2026, 12, 11);

    #[test]
    fn form_clocks_read_the_ways_people_type_them() {
        let at = |hour, minute| Time::new(hour, minute, 0, 0).ok();
        for (text, want) in [
            ("14:00", at(14, 0)),
            ("9:30", at(9, 30)),
            ("9", at(9, 0)),
            ("2pm", at(14, 0)),
            ("2:30 PM", at(14, 30)),
            ("12am", at(0, 0)),
            ("24:00", None),
            ("13pm", None),
            ("9:3", None),
            ("noon", None),
            ("", None),
        ] {
            assert_eq!(parse_clock(text), want, "{text}");
        }
    }

    fn parsed(input: &str) -> Capture {
        parse(input, TODAY)
    }

    fn at(hour: i8, minute: i8) -> Time {
        Time::new(hour, minute, 0, 0).expect("time")
    }

    #[test]
    fn a_weekday_list_and_until_make_a_weekly_series() {
        let capture = parsed("Algorithms wed,mon 10:00-11:30 until 2027-05-30");
        assert_eq!(capture.title, "Algorithms");
        assert_eq!(
            capture.repeat,
            Some(Repeat {
                days: vec![Weekday::Monday, Weekday::Wednesday],
                until: Some(Date::constant(2027, 5, 30)),
            })
        );
        assert_eq!(capture.time.map(|time| time.start), Some(at(10, 0)));
        // One day plus `until` repeats on that day; no `until` is open-ended.
        let one = parsed("Lab thu 14:00 until 2027-01-31")
            .repeat
            .expect("repeat");
        assert_eq!(one.days, [Weekday::Thursday]);
        assert_eq!(
            parsed("Lab tue,thu 14:00").repeat.expect("repeat").until,
            None
        );
    }

    #[test]
    fn a_repeat_without_a_time_stays_in_a_task_title() {
        let capture = parsed("Read mon,wed");
        assert_eq!(capture.title, "Read mon,wed");
        assert_eq!(capture.repeat, None);
        assert_eq!(capture.due, None);
    }

    #[test]
    fn a_trailing_weekday_is_the_next_one_after_today() {
        let capture = parsed("Call mom fri");
        assert_eq!(capture.title, "Call mom");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));
        assert_eq!(
            parsed("Call mom sat").due,
            Some(Date::constant(2026, 12, 12))
        );
        assert_eq!(
            parsed("Call mom Mon").due,
            Some(Date::constant(2026, 12, 14))
        );
        assert_eq!(parsed("Call mom today").due, Some(TODAY));
        assert_eq!(
            parsed("Call mom TOMORROW").due,
            Some(Date::constant(2026, 12, 12))
        );
    }

    #[test]
    fn relative_and_calendar_dates_parse() {
        assert_eq!(parsed("x in 3d").due, Some(Date::constant(2026, 12, 14)));
        assert_eq!(parsed("x in 2w").due, Some(Date::constant(2026, 12, 25)));
        assert_eq!(parsed("x in 2w").title, "x");
        assert_eq!(parsed("x 2027-01-05").due, Some(Date::constant(2027, 1, 5)));
        assert_eq!(
            parsed("x due:2027-01-05").due,
            Some(Date::constant(2027, 1, 5))
        );
        // A day that has passed rolls into next year; today stays today.
        assert_eq!(parsed("x 12-05").due, Some(Date::constant(2027, 12, 5)));
        assert_eq!(parsed("x 12-11").due, Some(TODAY));
        assert_eq!(parsed("x 02-29").due, Some(Date::constant(2028, 2, 29)));
    }

    #[test]
    fn priority_and_date_read_in_either_order() {
        for input in ["Call mom fri !high", "Call mom !high fri"] {
            let capture = parsed(input);
            assert_eq!(capture.title, "Call mom", "{input}");
            assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)), "{input}");
            assert_eq!(capture.priority, Some(Priority::High), "{input}");
        }
        assert_eq!(parsed("x !med").priority, Some(Priority::Medium));
        assert_eq!(parsed("x !LOW").priority, Some(Priority::Low));
        assert_eq!(
            parsed("Call mom fri !high").task_text(),
            "Call mom ⏫ 📅 2026-12-18"
        );
    }

    #[test]
    fn only_trailing_tokens_count() {
        let capture = parsed("Fri night party");
        assert_eq!(capture.title, "Fri night party");
        assert!(!capture.has_tokens());
        assert_eq!(parsed("fri").title, "fri");
        assert_eq!(parsed("fri").due, None);
        assert_eq!(parsed("Read ch.4").title, "Read ch.4");
        assert_eq!(parsed("Read 12-5").title, "Read 12-5");
        assert_eq!(parsed("Read 12-5").due, None);
        assert_eq!(parsed("Buy 2 milk").title, "Buy 2 milk");
        // The first non-token word ends the read.
        let capture = parsed("fri party sat");
        assert_eq!(capture.title, "fri party");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 12)));
        // A token keeps at least one title word.
        let capture = parsed("fri !high");
        assert_eq!(capture.title, "fri");
        assert_eq!(capture.priority, Some(Priority::High));
        assert_eq!(capture.due, None);
    }

    #[test]
    fn the_way_people_say_next_and_in_is_read() {
        // TODAY is 2026-12-11, a Friday.
        let capture = parsed("Call mom next fri");
        assert_eq!(capture.title, "Call mom");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));

        // Next week starts on its Monday, as in the date picker.
        let capture = parsed("Review notes next week");
        assert_eq!(capture.title, "Review notes");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 14)));

        let capture = parsed("Ship in 3 days");
        assert_eq!(capture.title, "Ship");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 14)));

        let capture = parsed("Exam dec 18");
        assert_eq!(capture.title, "Exam");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));

        let capture = parsed("Exam 12/18");
        assert_eq!(capture.title, "Exam");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));
    }

    #[test]
    fn a_tag_does_not_hide_a_date_before_it() {
        let capture = parsed("Call mom fri #family");
        assert_eq!(capture.title, "Call mom #family");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));
    }

    #[test]
    fn spoken_priority_names_are_read() {
        for (word, priority) in [
            ("!highest", Priority::Highest),
            ("!high", Priority::High),
            ("!medium", Priority::Medium),
            ("!med", Priority::Medium),
            ("!low", Priority::Low),
            ("!lowest", Priority::Lowest),
        ] {
            let capture = parsed(&format!("Ship it {word}"));
            assert_eq!(capture.title, "Ship it", "{word}");
            assert_eq!(capture.priority, Some(priority), "{word}");
        }
    }

    #[test]
    fn a_repeated_kind_stays_in_the_title() {
        let capture = parsed("Plan sat fri");
        assert_eq!(capture.title, "Plan sat");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));
        let capture = parsed("x !low !high");
        assert_eq!(capture.title, "x !low");
        assert_eq!(capture.priority, Some(Priority::High));
    }

    #[test]
    fn a_leading_backslash_turns_the_parse_off() {
        let capture = parsed("\\Call mom fri !high");
        assert_eq!(capture.title, "Call mom fri !high");
        assert!(!capture.has_tokens());
        assert_eq!(capture.task_text(), "Call mom fri !high");
        assert_eq!(parsed("\\").title, "");
    }

    #[test]
    fn times_and_ranges_parse_but_stay_in_the_task_title() {
        let capture = parsed("Exam fri 14:00-16:00");
        assert_eq!(capture.title, "Exam");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));
        let time = capture.time.expect("time");
        assert_eq!((time.start, time.end), (at(14, 0), Some(at(16, 0))));
        assert_eq!(
            parsed("Exam fri 14:00-16:00").task_text(),
            "Exam 14:00-16:00 📅 2026-12-18"
        );

        let cases = [
            ("Lab 2pm", at(14, 0), None),
            ("Lab 2:30pm", at(14, 30), None),
            ("Lab 9:05", at(9, 5), None),
            ("Lab 12am", at(0, 0), None),
            ("Lab 12pm", at(12, 0), None),
            ("Lab 2-4pm", at(14, 0), Some(at(16, 0))),
            ("Lab 11-1pm", at(11, 0), Some(at(13, 0))),
            ("Lab 9am-5pm", at(9, 0), Some(at(17, 0))),
        ];
        for (input, start, end) in cases {
            let time = parsed(input).time.unwrap_or_else(|| panic!("{input}"));
            assert_eq!((time.start, time.end), (start, end), "{input}");
        }
        // A time with no date is today.
        assert_eq!(parsed("Lab 2pm").due, Some(TODAY));
    }

    #[test]
    fn audit_cases_read_the_way_people_mean_them() {
        // Overnight into the small hours is an event.
        let capture = parsed("Party fri 22:00-01:00");
        assert_eq!(capture.title, "Party");
        let time = capture.time.expect("time");
        assert_eq!(time.end, Some(Time::constant(1, 0, 0, 0)));
        // A pasted task line does not keep its checkbox.
        let capture = parsed("- [ ] Ship it 📅 2026-12-18");
        assert_eq!(capture.title, "Ship it");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 18)));
        // Connectors go with the token they introduce.
        assert_eq!(parsed("Dentist at 3pm").title, "Dentist");
        assert_eq!(parsed("Call mom by fri").title, "Call mom");
        let capture = parsed("Finish report until 2027-01-01");
        assert_eq!(capture.title, "Finish report");
        assert_eq!(capture.due, Some(Date::constant(2027, 1, 1)));
        assert_eq!(
            parsed("Meet on sun").due,
            Some(Date::constant(2026, 12, 13))
        );
        // ... but `sun` alone is a word.
        let capture = parsed("Sit in the sun");
        assert_eq!(capture.title, "Sit in the sun");
        assert_eq!(capture.due, None);
        assert_eq!(
            parsed("Brunch sun 11am").due,
            Some(Date::constant(2026, 12, 13))
        );
    }

    #[test]
    fn a_bare_number_is_never_a_time() {
        for input in [
            "Lab 2",
            "Lab 2-4",
            "Lab 14",
            "Lab 25:00",
            "Lab 13pm",
            "Lab 9:5",
            "Lab 16:00-14:00",
        ] {
            let capture = parsed(input);
            assert!(capture.time.is_none(), "{input}: {capture:?}");
            assert_eq!(capture.title, input);
        }
    }

    #[test]
    fn finished_task_marks_read_back() {
        let capture = parsed("captured task 📅 2026-12-02");
        assert_eq!(capture.title, "captured task");
        assert_eq!(capture.due, Some(Date::constant(2026, 12, 2)));
        assert_eq!(capture.task_text(), "captured task 📅 2026-12-02");
        // A scheduled date is not a due date.
        let capture = parsed("x ⏳ 2026-12-02");
        assert_eq!(capture.title, "x ⏳ 2026-12-02");
        assert_eq!(capture.due, None);
        assert_eq!(parsed("x ⏫ 📅 2026-12-02").priority, Some(Priority::High));
    }

    #[test]
    fn invalid_dates_stay_in_the_title() {
        for input in [
            "x 2026-02-30",
            "x 13-01",
            "x 00-10",
            "x in 0d",
            "x in 1000d",
            "x in 3m",
        ] {
            let capture = parsed(input);
            assert_eq!(capture.due, None, "{input}");
            assert_eq!(capture.title, input);
        }
    }

    fn title_word() -> impl Strategy<Value = String> {
        // Long lowercase words cannot collide with a token word.
        "[a-z]{9,12}"
    }

    fn arbitrary_line() -> impl Strategy<Value = String> {
        proptest::collection::vec(
            prop_oneof![
                Just("fri".to_owned()),
                Just("tomorrow".to_owned()),
                Just("in".to_owned()),
                Just("3d".to_owned()),
                Just("!high".to_owned()),
                Just("14:00-16:00".to_owned()),
                Just("2pm".to_owned()),
                Just("12-05".to_owned()),
                Just("2026-12-18".to_owned()),
                Just("📅".to_owned()),
                Just("\\".to_owned()),
                "\\PC{0,8}",
            ],
            0..8,
        )
        .prop_map(|words| words.join(" "))
    }

    proptest! {
        #[test]
        fn parsing_never_panics_and_keeps_a_prefix_of_the_words(
            input in prop_oneof![arbitrary_line(), "\\PC{0,40}"],
        ) {
            let capture = parsed(&input);
            let original: Vec<&str> = input.split_whitespace().collect();
            let kept: Vec<&str> = capture.title.split_whitespace().collect();
            if input.trim().starts_with('\\') {
                prop_assert!(!capture.has_tokens());
            } else {
                // The title keeps the line's words in order; only metadata words are
                // taken out, and a tag after a date stays.
                let mut rest = original.iter();
                for word in &kept {
                    prop_assert!(
                        rest.by_ref().any(|candidate| candidate == word),
                        "{} is missing or out of order in {:?}",
                        word,
                        kept
                    );
                }
                // A parse never empties a line that had words.
                prop_assert_eq!(original.is_empty(), kept.is_empty());
            }
        }

        #[test]
        fn parsing_is_deterministic_and_the_task_text_reads_back_the_same(
            input in arbitrary_line(),
        ) {
            let capture = parsed(&input);
            prop_assert_eq!(&capture, &parsed(&input));
            if !input.trim().starts_with('\\') && !capture.title.is_empty() {
                let again = parsed(&capture.task_text());
                prop_assert_eq!(again.title, capture.title);
                prop_assert_eq!(again.priority, capture.priority);
                prop_assert_eq!(again.due, capture.due);
            }
        }

        #[test]
        fn an_escaped_line_is_its_own_title(rest in "\\PC{0,40}") {
            let capture = parsed(&format!("\\{rest}"));
            prop_assert!(!capture.has_tokens());
            let expected = rest.split_whitespace().collect::<Vec<_>>().join(" ");
            prop_assert_eq!(capture.title, expected);
        }

        #[test]
        fn a_written_date_and_priority_come_off_the_title(
            title in proptest::collection::vec(title_word(), 1..4),
            days in 0i64..4000,
            high in any::<bool>(),
        ) {
            let date = TODAY.checked_add(days.days()).expect("date");
            let title = title.join(" ");
            let input = if high {
                format!("{title} {date} !high")
            } else {
                format!("{title} {date}")
            };
            let capture = parsed(&input);
            prop_assert_eq!(&capture.title, &title);
            prop_assert_eq!(capture.due, Some(date));
            prop_assert_eq!(capture.priority, high.then_some(Priority::High));
        }

        #[test]
        fn weekday_and_month_day_dates_are_never_in_the_past(
            title in title_word(),
            offset in 0i64..800,
            month in 1i8..=12,
            day in 1i8..=31,
        ) {
            let today = TODAY.checked_add(offset.days()).expect("today");
            let names = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
            for name in names {
                // `sun` alone is a word; `on sun` is the day.
                let lead = if name == "sun" { "on " } else { "" };
                let capture = parse(&format!("{title} {lead}{name}"), today);
                let due = capture.due.expect("weekday");
                let ahead = (due - today).get_days();
                prop_assert!((1..=7).contains(&ahead), "{name} gave {ahead} days ahead");
                prop_assert_eq!(&capture.title, &title);
            }
            let capture = parse(&format!("{title} {month:02}-{day:02}"), today);
            if let Some(due) = capture.due {
                prop_assert!(due >= today);
                prop_assert_eq!((due.month(), due.day()), (month, day));
            } else {
                // Only an impossible calendar day stays in the title.
                prop_assert!(Date::new(2028, month, day).is_err());
            }
        }

        #[test]
        fn clock_times_round_trip_through_the_parser(
            hour in 0i8..24,
            minute in 0i8..60,
        ) {
            let capture = parsed(&format!("Lab {hour:02}:{minute:02}"));
            let time = capture.time.expect("24-hour time");
            prop_assert_eq!(time.start, at(hour, minute));
            prop_assert_eq!(capture.title, "Lab");
            prop_assert_eq!(capture.due, Some(TODAY));
        }

        #[test]
        fn twelve_hour_times_land_in_the_right_half(hour in 1i8..=12, pm in any::<bool>()) {
            let suffix = if pm { "pm" } else { "am" };
            let capture = parsed(&format!("Lab {hour}{suffix}"));
            let start = capture.time.expect("12-hour time").start;
            prop_assert_eq!(start, at(hour % 12 + if pm { 12 } else { 0 }, 0));
        }
    }
}
