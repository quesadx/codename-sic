//! Read-only calendar data for the month and week views.
//!
//! One vdir collection at `<vault>/calendar` is loaded into flat, sorted items. The view
//! needs the covered range, an optional wall time and a label; it never writes the store.

use std::collections::BTreeSet;
use std::path::Path;

use app_calendar::{
    CalendarEvent, CalendarStore, EventEnd, EventStatus, EventTime, Occurrence, StoreError,
};
use jiff::Span;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

/// Local calendar collection inside the vault.
///
/// shortcut: one fixed collection at the vault root, upgrade when settings or vdir
/// discovery can choose another calendar folder.
pub(crate) const CALENDAR_DIR: &str = "calendar";

/// How far either side of today series occurrences load.
// shortcut: two years, so a long daily series is not thousands of items; widen when
// browsing further than that is real.
fn window_span() -> Span {
    Span::new().years(2)
}

pub(crate) const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CalendarItem {
    /// Resource that holds this event, needed to edit it.
    pub name: String,
    pub uid: String,
    /// The first day the stored occurrence covers.
    pub start: Date,
    /// The last day it covers; equal to `start` for a one-day event.
    pub last: Date,
    /// `HH:MM` on the viewer's clock; `None` for all-day events.
    pub time: Option<String>,
    pub summary: String,
    pub recurring: bool,
    /// A moved occurrence (`RECURRENCE-ID`): it shares its file and UID with the series,
    /// so deleting it deletes the series.
    pub moved: bool,
    /// Vault-relative note or folder linked to the event (D-0040).
    pub link: Option<String>,
    /// Free-text categories from `CATEGORIES`.
    pub categories: Vec<String>,
    /// `LOCATION`, shown beside the time in the Day list.
    pub location: Option<String>,
    /// This occurrence's start as written in the file (midnight for all-day), which
    /// "Skip this one" writes as the EXDATE.
    pub occurrence: jiff::civil::DateTime,
}

/// The leaf a link chip shows: a folder name or a note stem.
pub(crate) fn link_label(link: &str) -> String {
    let leaf = link
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(link);
    leaf.strip_suffix(".md").unwrap_or(leaf).to_owned()
}

impl CalendarItem {
    fn is_multi_day(&self) -> bool {
        self.last > self.start
    }

    /// Whether the item survives the calendar's category filter.
    pub(crate) fn has_category(&self, category: Option<&str>) -> bool {
        category.is_none_or(|category| {
            self.categories
                .iter()
                .any(|item| item.eq_ignore_ascii_case(category))
        })
    }

    /// The grid label for one covered day: the start day carries the time and the
    /// recurrence marker; later days point back at the start.
    pub(crate) fn text_on(&self, date: Date) -> String {
        if self.is_multi_day() && date != self.start {
            format!("↳ {}", self.summary)
        } else {
            item_text(self)
        }
    }

    /// The Day list label: the full title on every covered day.
    pub(crate) fn day_text_on(&self, date: Date) -> String {
        if self.is_multi_day() && date != self.start {
            self.summary.clone()
        } else {
            item_text(self)
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CalendarData {
    pub items: Vec<CalendarItem>,
    /// Malformed resources or events, one line each; the rest still load.
    pub warnings: Vec<String>,
    /// `<vault>/calendar` does not exist yet.
    pub missing: bool,
}

impl CalendarData {
    pub(crate) fn events_on(&self, date: Date) -> impl Iterator<Item = &CalendarItem> {
        self.items
            .iter()
            .filter(move |item| item.start <= date && date <= item.last)
    }

    /// The next occurrence of each event that has not ended by `now` and passes `keep`,
    /// soonest first. A weekly lecture is one row, not one per week, and once today's
    /// lecture has started the row moves on to the next one.
    pub(crate) fn next_per_event(
        &self,
        now: jiff::civil::DateTime,
        keep: impl Fn(&CalendarItem) -> bool,
    ) -> Vec<&CalendarItem> {
        let today = now.date();
        let clock = now.strftime("%H:%M").to_string();
        // shortcut: "started" stands in for "ended", since rows carry no end time; upgrade
        // when CalendarItem keeps its end.
        let started = |item: &CalendarItem| {
            item.recurring
                && item.start == today
                && item
                    .time
                    .as_deref()
                    .is_some_and(|time| time < clock.as_str())
        };
        let later: BTreeSet<_> = self
            .items
            .iter()
            .filter(|item| item.start > today)
            .map(|item| (&item.name, &item.uid))
            .collect();
        let mut seen = BTreeSet::new();
        self.items
            .iter()
            .filter(|item| item.last >= today && keep(item))
            .filter(|item| !(started(item) && later.contains(&(&item.name, &item.uid))))
            .filter(|item| seen.insert((&item.name, &item.uid)))
            .collect()
    }

    /// The occurrence to show for event `uid`: its next one, else its latest.
    pub(crate) fn event_item(&self, uid: &str) -> Option<&CalendarItem> {
        let now = jiff::ZonedDateTime::now().datetime();
        self.next_per_event(now, |item| item.uid == uid)
            .into_iter()
            .next()
            .or_else(|| self.items.iter().rev().find(|item| item.uid == uid))
    }

    /// Stored events, not occurrences: a series counts once.
    pub(crate) fn event_count(&self) -> usize {
        self.items
            .iter()
            .map(|item| (&item.name, &item.uid))
            .collect::<BTreeSet<_>>()
            .len()
    }

    /// Categories present in the loaded events, case-insensitively unique and sorted.
    pub(crate) fn categories(&self) -> Vec<String> {
        let mut categories = BTreeSet::new();
        for item in &self.items {
            for category in &item.categories {
                categories.insert(category.to_lowercase());
            }
        }
        categories
            .into_iter()
            .map(|category| {
                self.items
                    .iter()
                    .flat_map(|item| &item.categories)
                    .find(|item| item.to_lowercase() == category)
                    .cloned()
                    .unwrap_or(category)
            })
            .collect()
    }
}

/// The scheme of an event reference in a note: `[Exam - Wed 16 Dec 14:00](event:UID)`.
pub(crate) const EVENT_SCHEME: &str = "event:";

/// An event's reference link, with the UID escaped so any imported UID stays one
/// Markdown destination.
pub(crate) fn event_reference(item: &CalendarItem) -> String {
    let mut href = String::from(EVENT_SCHEME);
    for byte in item.uid.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~@".contains(&byte) {
            href.push(byte as char);
        } else {
            href.push_str(&format!("%{byte:02X}"));
        }
    }
    let label = event_label(item).replace(['[', ']'], "");
    format!("[{label}]({href})")
}

/// The UID in an `event:` link target; `None` when it is not an event reference.
pub(crate) fn event_reference_uid(target: &str) -> Option<String> {
    let rest = target.strip_prefix(EVENT_SCHEME)?;
    let mut bytes = Vec::with_capacity(rest.len());
    let mut chars = rest.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let hex: Vec<u8> = chars.by_ref().take(2).collect();
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

/// `Exam - Wed 16 Dec 14:00`: what the picker lists and a reference reads as.
pub(crate) fn event_label(item: &CalendarItem) -> String {
    let time = item
        .time
        .as_deref()
        .map_or(String::new(), |t| format!(" {t}"));
    format!("{} - {}{time}", item.summary, day_date(item.start))
}

pub(crate) fn item_text(item: &CalendarItem) -> String {
    let mut text = String::new();
    if let Some(time) = &item.time {
        text.push_str(time);
        text.push(' ');
    }
    if item.recurring {
        text.push_str("↻ ");
    }
    text.push_str(&item.summary);
    text
}

/// Load every visible `.ics` resource. A missing folder is an empty calendar, not an
/// error; unreadable files and events are warnings so their siblings still render.
pub(crate) fn load(root: &Path) -> Result<CalendarData, String> {
    let store = match CalendarStore::open(root) {
        Ok(store) => store,
        Err(StoreError::FolderNotFound(_)) => {
            return Ok(CalendarData {
                missing: true,
                ..CalendarData::default()
            });
        }
        Err(error) => return Err(error.to_string()),
    };
    let names = store.list_calendars().map_err(|error| error.to_string())?;
    let mut data = CalendarData::default();
    let viewer = TimeZone::system();
    let today = jiff::ZonedDateTime::now().date();
    let window = (
        today.checked_sub(window_span()).unwrap_or(Date::MIN),
        today.checked_add(window_span()).unwrap_or(Date::MAX),
    );
    for name in names {
        match store.read_calendar(&name) {
            Ok(stored) => {
                let occurrences = stored.calendar.occurrences();
                for event in stored.calendar.events() {
                    match event {
                        Ok(event) => {
                            collect(&name, &event, &occurrences, &viewer, window, &mut data)
                        }
                        Err(error) => data.warnings.push(format!("{name}: {error}")),
                    }
                }
            }
            Err(error) => data.warnings.push(format!("{name}: {error}")),
        }
    }
    data.items.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.summary.cmp(&b.summary))
    });
    Ok(data)
}

/// A recurring event becomes one item per occurrence, each keeping the stored span; a
/// series with none left (every day skipped, or ended) shows nothing.
fn collect(
    name: &str,
    event: &CalendarEvent,
    occurrences: &[Occurrence],
    viewer: &TimeZone,
    window: (Date, Date),
    data: &mut CalendarData,
) {
    if event.status == Some(EventStatus::Cancelled) {
        return;
    }
    // UTC and TZID times show on the viewer's clock, as reminders fire (D-0055).
    let shown_start = event.start.to_viewer(viewer);
    let shown_end = event.end.as_ref().map(|end| end.to_viewer(viewer));
    let zone = match &event.start {
        EventTime::DateTime { zone, .. } => Some(zone),
        EventTime::Date(_) => None,
    };
    let (start, time) = match &shown_start {
        EventTime::Date(date) => (*date, None),
        EventTime::DateTime { local, .. } => {
            (local.date(), Some(local.strftime("%H:%M").to_string()))
        }
    };
    let summary = if event.summary.trim().is_empty() {
        "(untitled)".to_owned()
    } else {
        event.summary.clone()
    };
    let last = last_day(&shown_start, shown_end.as_ref());
    let item = CalendarItem {
        name: name.to_owned(),
        uid: event.uid.clone(),
        start,
        last,
        time,
        summary,
        recurring: event.recurring,
        moved: event.recurrence_id.is_some(),
        link: event.link.clone(),
        categories: event.categories.clone(),
        location: event
            .location
            .clone()
            .filter(|text| !text.trim().is_empty()),
        occurrence: match &event.start {
            EventTime::Date(date) => date.to_datetime(Time::midnight()),
            EventTime::DateTime { local, .. } => *local,
        },
    };
    if !event.recurring {
        data.items.push(item);
        return;
    }
    let span = last - start;
    // A series also keeps its own first window, so a new or fixed-date series shows in
    // full wherever today is.
    let own_end = start.checked_add(window_span()).unwrap_or(Date::MAX);
    for occurrence in occurrences.iter().filter(|o| o.uid == event.uid) {
        let shown = zone.map_or(occurrence.start, |zone| {
            zone.to_viewer(occurrence.start, viewer)
        });
        let first = shown.date();
        let Ok(last) = first.checked_add(span) else {
            continue;
        };
        if !(window.0 <= last && first <= window.1) && first > own_end {
            continue;
        }
        data.items.push(CalendarItem {
            start: first,
            last,
            time: item
                .time
                .as_ref()
                .map(|_| shown.strftime("%H:%M").to_string()),
            occurrence: occurrence.start,
            ..item.clone()
        });
    }
}

/// The last civil day an event covers.
///
/// All-day `DTEND` is exclusive (RFC 5545), a timed end exactly at midnight does not
/// cover the next day, and `DURATION` is resolved from the start.
fn last_day(start: &EventTime, end: Option<&EventEnd>) -> Date {
    let start_date = start.date();
    let Some(end) = end else {
        return start_date;
    };
    let last = match end {
        EventEnd::Date(end) => end.checked_sub(Span::new().days(1)).unwrap_or(*end),
        EventEnd::DateTime { local, .. } => last_timed_day(*local),
        EventEnd::Duration(span) => match start {
            EventTime::Date(date) => date
                .to_datetime(Time::midnight())
                .checked_add(*span)
                .map(last_timed_day)
                .unwrap_or(start_date),
            EventTime::DateTime { local, .. } => local
                .checked_add(*span)
                .map(last_timed_day)
                .unwrap_or(start_date),
        },
    };
    last.max(start_date)
}

fn last_timed_day(end: jiff::civil::DateTime) -> Date {
    let date = end.date();
    if end.time() == Time::midnight() {
        date.yesterday().unwrap_or(date)
    } else {
        date
    }
}

/// The six Monday-first weeks covering the anchor month.
pub(crate) fn month_days(anchor: Date) -> Vec<Date> {
    let first = anchor.first_of_month();
    let offset = i64::from(first.weekday().to_monday_zero_offset());
    let start = first.checked_sub(Span::new().days(offset)).unwrap_or(first);
    (0..42)
        .filter_map(|day| start.checked_add(Span::new().days(day)).ok())
        .collect()
}

/// The Monday-first week containing the anchor.
pub(crate) fn week_days(anchor: Date) -> Vec<Date> {
    let offset = i64::from(anchor.weekday().to_monday_zero_offset());
    let start = anchor
        .checked_sub(Span::new().days(offset))
        .unwrap_or(anchor);
    (0..7)
        .filter_map(|day| start.checked_add(Span::new().days(day)).ok())
        .collect()
}

pub(crate) fn month_label(anchor: Date) -> String {
    anchor.strftime("%B %Y").to_string()
}

/// The selected day in the sidebar: relative for today and tomorrow, then the
/// weekday and date so a single row still says which day it holds.
pub(crate) fn day_label(date: Date, today: Date) -> String {
    let day = day_date(date);
    if date == today {
        format!("Today - {day}")
    } else if date == today.tomorrow().unwrap_or(today) {
        format!("Tomorrow - {day}")
    } else {
        day
    }
}

/// The day's date alone, for the narrow sidebar's day header.
pub(crate) fn day_date(date: Date) -> String {
    format!(
        "{} {} {}",
        date.strftime("%a"),
        date.day(),
        date.strftime("%b")
    )
}

pub(crate) fn week_label(days: &[Date]) -> String {
    match (days.first(), days.last()) {
        // A week that crosses New Year would otherwise name only the end year.
        (Some(first), Some(last)) if first.year() != last.year() => {
            format!(
                "{} - {}",
                first.strftime("%-d %b %Y"),
                last.strftime("%-d %b %Y")
            )
        }
        (Some(first), Some(last)) => {
            format!(
                "{} - {}",
                first.strftime("%-d %b"),
                last.strftime("%-d %b %Y")
            )
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_reference_round_trips_any_uid() {
        let item = |uid: &str| CalendarItem {
            name: "a.ics".into(),
            uid: uid.into(),
            start: jiff::civil::date(2026, 12, 16),
            last: jiff::civil::date(2026, 12, 16),
            time: Some("14:00".into()),
            summary: "Exam [final]".into(),
            recurring: false,
            moved: false,
            link: None,
            categories: Vec::new(),
            location: None,
            occurrence: jiff::civil::date(2026, 12, 16).at(14, 0, 0, 0),
        };
        for uid in ["plain@ksic", "a b(c)d", "ünï/cødé%41"] {
            let reference = event_reference(&item(uid));
            let target = reference
                .rsplit_once("](")
                .expect("link")
                .1
                .trim_end_matches(')');
            assert!(!target.contains([' ', '(', ')']), "{reference}");
            assert_eq!(event_reference_uid(target).as_deref(), Some(uid));
        }
        assert!(
            event_reference(&item("x")).starts_with("[Exam final - Wed 16 Dec 14:00](event:x)")
        );
        assert_eq!(event_reference_uid("notes/a.md"), None);
    }
    use app_core::fs;

    use jiff::civil::{Weekday, date};

    fn write_calendar(root: &Path, name: &str, body: &str) {
        fs::create_dir_all(root).expect("calendar dir");
        fs::write(root.join(name), body).expect("calendar file");
    }

    fn vevent(uid: &str, start: &str, summary: &str, extra: &str) -> String {
        format!(
            "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART:{start}\r\nSUMMARY:{summary}\r\n{extra}END:VEVENT\r\n"
        )
    }

    fn calendar(events: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             {events}END:VCALENDAR\r\n"
        )
    }

    #[test]
    fn missing_folder_is_an_empty_calendar() {
        let temp = tempfile::tempdir().expect("temp");
        let data = load(&temp.path().join("calendar")).expect("load");

        assert!(data.missing);
        assert!(data.items.is_empty());
        assert!(data.warnings.is_empty());
    }

    #[test]
    fn loads_timed_all_day_cancelled_and_recurring_events_sorted() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "one.ics",
            &calendar(&format!(
                "{}{}{}{}",
                vevent(
                    "timed",
                    "20261125T090000",
                    "Standup",
                    "X-SIC-LINK:Uni/CS101\r\n"
                ),
                vevent("all-day", "20261125", "Release", ""),
                vevent(
                    "cancelled",
                    "20261125T100000",
                    "Cancelled",
                    "STATUS:CANCELLED\r\n"
                ),
                vevent(
                    "recurring",
                    "20261126T100000",
                    "Weekly",
                    "RRULE:FREQ=WEEKLY;COUNT=1\r\n"
                ),
            )),
        );

        let data = load(&root).expect("load");

        assert!(!data.missing);
        assert!(data.warnings.is_empty());
        assert_eq!(
            data.items,
            [
                CalendarItem {
                    name: "one.ics".to_owned(),
                    uid: "all-day".to_owned(),
                    start: date(2026, 11, 25),
                    last: date(2026, 11, 25),
                    time: None,
                    summary: "Release".to_owned(),
                    recurring: false,
                    moved: false,
                    link: None,
                    categories: Vec::new(),
                    location: None,
                    occurrence: date(2026, 11, 25).to_datetime(Time::midnight()),
                },
                CalendarItem {
                    name: "one.ics".to_owned(),
                    uid: "timed".to_owned(),
                    start: date(2026, 11, 25),
                    last: date(2026, 11, 25),
                    time: Some("09:00".to_owned()),
                    summary: "Standup".to_owned(),
                    recurring: false,
                    moved: false,
                    link: Some("Uni/CS101".to_owned()),
                    categories: Vec::new(),
                    location: None,
                    occurrence: date(2026, 11, 25).at(9, 0, 0, 0),
                },
                CalendarItem {
                    name: "one.ics".to_owned(),
                    uid: "recurring".to_owned(),
                    start: date(2026, 11, 26),
                    last: date(2026, 11, 26),
                    time: Some("10:00".to_owned()),
                    summary: "Weekly".to_owned(),
                    recurring: true,
                    moved: false,
                    link: None,
                    categories: Vec::new(),
                    location: None,
                    occurrence: date(2026, 11, 26).at(10, 0, 0, 0),
                },
            ]
        );
        assert_eq!(
            data.events_on(date(2026, 11, 25))
                .map(item_text)
                .collect::<Vec<_>>(),
            ["Release", "09:00 Standup"]
        );
    }

    #[test]
    fn malformed_resource_warns_without_hiding_siblings() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(&root, "bad.ics", "this is not a calendar");
        write_calendar(
            &root,
            "good.ics",
            &calendar(&vevent("good", "20261125", "Good", "")),
        );

        let data = load(&root).expect("load");

        assert_eq!(data.items.len(), 1);
        assert_eq!(data.items[0].summary, "Good");
        assert_eq!(data.warnings.len(), 1);
        assert!(data.warnings[0].contains("bad.ics"));
    }

    #[test]
    fn month_grid_starts_on_monday_and_covers_six_weeks() {
        let days = month_days(date(2026, 11, 25));

        assert_eq!(days.len(), 42);
        assert_eq!(days[0], date(2026, 10, 26));
        assert_eq!(days[0].weekday(), Weekday::Monday);
        assert_eq!(days[41], date(2026, 12, 6));
        assert!(days.contains(&date(2026, 11, 1)));
        assert!(days.contains(&date(2026, 11, 30)));
    }

    #[test]
    fn week_grid_and_labels_use_the_anchor_week() {
        let days = week_days(date(2026, 11, 25));

        assert_eq!(days.len(), 7);
        assert_eq!(days[0], date(2026, 11, 23));
        assert_eq!(days[6], date(2026, 11, 29));
        assert_eq!(month_label(date(2026, 11, 25)), "November 2026");
        assert_eq!(week_label(&days), "23 Nov - 29 Nov 2026");
    }

    #[test]
    fn day_label_names_today_and_tomorrow() {
        let today = date(2026, 11, 25);

        assert_eq!(day_label(today, today), "Today - Wed 25 Nov");
        assert_eq!(
            day_label(date(2026, 11, 26), today),
            "Tomorrow - Thu 26 Nov"
        );
        assert_eq!(day_label(date(2026, 12, 1), today), "Tue 1 Dec");
        assert_eq!(day_date(date(2026, 12, 1)), "Tue 1 Dec");
    }

    #[test]
    fn link_label_shows_the_leaf_and_hides_the_note_suffix() {
        assert_eq!(link_label("Uni/2026-fall/CS101"), "CS101");
        assert_eq!(link_label("Uni/2026-fall/CS101/"), "CS101");
        assert_eq!(link_label("Uni/2026-fall/CS101/lecture.md"), "lecture");
        assert_eq!(link_label("Inbox.md"), "Inbox");
    }

    #[test]
    fn item_text_puts_time_and_recurrence_marker_before_the_summary() {
        let item = CalendarItem {
            name: "one.ics".to_owned(),
            uid: "one".to_owned(),
            start: date(2026, 11, 25),
            last: date(2026, 11, 25),
            time: Some("09:05".to_owned()),
            summary: "Standup".to_owned(),
            recurring: true,
            moved: false,
            link: None,
            categories: Vec::new(),
            location: None,
            occurrence: date(2026, 11, 25).at(9, 5, 0, 0),
        };
        assert_eq!(item_text(&item), "09:05 ↻ Standup");
        assert_eq!(item.text_on(date(2026, 11, 25)), "09:05 ↻ Standup");

        let multi = CalendarItem {
            last: date(2026, 11, 26),
            ..item
        };
        assert_eq!(multi.text_on(date(2026, 11, 25)), "09:05 ↻ Standup");
        assert_eq!(multi.text_on(date(2026, 11, 26)), "↳ Standup");
        assert_eq!(multi.day_text_on(date(2026, 11, 26)), "Standup");
    }

    #[test]
    fn categories_are_unique_sorted_and_filter_items() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "one.ics",
            &calendar(&format!(
                "{}{}",
                vevent("first", "20261125", "First", "CATEGORIES:Lecture,cs101\r\n",),
                vevent("second", "20261125", "Second", "CATEGORIES:Lecture\r\n",),
            )),
        );
        let data = load(&root).expect("load");

        assert_eq!(data.categories(), ["cs101", "Lecture"]);
        let lecture: Vec<_> = data
            .items
            .iter()
            .filter(|item| item.has_category(Some("Lecture")))
            .map(|item| item.summary.as_str())
            .collect();
        assert_eq!(lecture, ["First", "Second"]);
        assert_eq!(
            data.items
                .iter()
                .filter(|item| item.has_category(None))
                .count(),
            2
        );
        assert!(
            data.items
                .iter()
                .all(|item| !item.has_category(Some("Missing")))
        );
    }

    #[test]
    fn all_day_dtend_is_exclusive() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "one.ics",
            &calendar(&vevent(
                "offsite",
                "20261125",
                "Offsite",
                "DTEND;VALUE=DATE:20261127\r\n",
            )),
        );
        let data = load(&root).expect("load");

        assert_eq!(data.items[0].start, date(2026, 11, 25));
        assert_eq!(data.items[0].last, date(2026, 11, 26));
        assert!(data.events_on(date(2026, 11, 24)).next().is_none());
        assert!(data.events_on(date(2026, 11, 25)).next().is_some());
        assert!(data.events_on(date(2026, 11, 26)).next().is_some());
        assert!(data.events_on(date(2026, 11, 27)).next().is_none());
    }

    #[test]
    fn timed_spans_exclude_an_end_at_midnight() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "cross.ics",
            &calendar(&vevent(
                "cross",
                "20261125T220000",
                "Cross",
                "DTEND:20261126T020000\r\n",
            )),
        );
        write_calendar(
            &root,
            "midnight.ics",
            &calendar(&vevent(
                "midnight",
                "20261125T220000",
                "Midnight",
                "DTEND:20261126T000000\r\n",
            )),
        );
        let data = load(&root).expect("load");

        assert_eq!(data.items[0].last, date(2026, 11, 26));
        assert_eq!(data.items[1].last, date(2026, 11, 25));
        assert_eq!(data.events_on(date(2026, 11, 26)).count(), 1);
        assert_eq!(
            data.events_on(date(2026, 11, 26))
                .next()
                .expect("cross event")
                .uid,
            "cross"
        );
    }

    #[test]
    fn open_ended_and_duration_spans_resolve_from_the_start() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "spans.ics",
            &calendar(&format!(
                "{}{}{}",
                vevent("open", "20261125", "Open", ""),
                vevent(
                    "timed-duration",
                    "20261125T220000",
                    "Timed",
                    "DURATION:PT4H\r\n"
                ),
                vevent("day-duration", "20261125", "Days", "DURATION:P2D\r\n"),
            )),
        );
        let data = load(&root).expect("load");

        let item = |uid: &str| data.items.iter().find(|item| item.uid == uid).expect(uid);
        assert_eq!(
            item("open").last,
            date(2026, 11, 25),
            "no end covers one day"
        );
        assert_eq!(item("timed-duration").last, date(2026, 11, 26));
        assert_eq!(
            item("day-duration").last,
            date(2026, 11, 26),
            "P2D is exclusive"
        );
    }

    #[test]
    fn next_skips_a_series_occurrence_that_started_earlier_today() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "daily.ics",
            &calendar(&vevent(
                "daily",
                "20261125T090000",
                "Lecture",
                "RRULE:FREQ=DAILY;COUNT=5\r\n",
            )),
        );
        let data = load(&root).expect("load");
        let at = |hour| date(2026, 11, 26).at(hour, 0, 0, 0);
        assert_eq!(
            data.next_per_event(at(8), |_| true)[0].start,
            date(2026, 11, 26)
        );
        assert_eq!(
            data.next_per_event(at(15), |_| true)[0].start,
            date(2026, 11, 27)
        );
    }

    #[test]
    fn a_moved_occurrence_is_marked_so_deleting_it_asks_for_the_series() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "series.ics",
            &calendar(&format!(
                "{}{}",
                vevent(
                    "series",
                    "20261125T100000",
                    "Series",
                    "RRULE:FREQ=WEEKLY;COUNT=3\r\n"
                ),
                vevent(
                    "series",
                    "20261203T100000",
                    "Series",
                    "RECURRENCE-ID:20261202T100000\r\n"
                ),
            )),
        );
        let data = load(&root).expect("load");
        let moved = data
            .items
            .iter()
            .find(|item| item.start == date(2026, 12, 3))
            .expect("moved occurrence");
        assert!(moved.moved && !moved.recurring);
    }

    #[test]
    fn a_recurring_multi_day_event_repeats_with_its_stored_span() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "series.ics",
            &calendar(&vevent(
                "series",
                "20261125",
                "Series",
                "DTEND;VALUE=DATE:20261127\r\nRRULE:FREQ=WEEKLY\r\n",
            )),
        );
        let data = load(&root).expect("load");

        let item = &data.items[0];
        assert!(item.recurring);
        assert_eq!(item.start, date(2026, 11, 25));
        assert_eq!(item.last, date(2026, 11, 26));
        assert_eq!(data.events_on(date(2026, 11, 25)).count(), 1);
        assert_eq!(data.events_on(date(2026, 11, 26)).count(), 1);
        assert_eq!(data.events_on(date(2026, 12, 2)).count(), 1);
        assert_eq!(data.events_on(date(2026, 12, 3)).count(), 1);
        assert_eq!(data.events_on(date(2026, 12, 4)).count(), 0);
        assert_eq!(item.text_on(date(2026, 11, 25)), "↻ Series");
        assert_eq!(item.text_on(date(2026, 11, 26)), "↳ Series");
    }

    #[test]
    fn an_old_daily_series_still_shows_today() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "meds.ics",
            &calendar(&vevent(
                "meds",
                "20000101T080000",
                "Meds",
                "RRULE:FREQ=DAILY\r\n",
            )),
        );
        let data = load(&root).expect("load");
        let today = jiff::ZonedDateTime::now().date();
        assert_eq!(data.events_on(today).count(), 1);
        assert!(data.items.len() < 2000, "{} items", data.items.len());
    }

    #[test]
    fn a_series_with_every_day_skipped_shows_nothing() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_calendar(
            &root,
            "gone.ics",
            &calendar(&vevent(
                "gone",
                "20261125T100000",
                "Gone",
                "RRULE:FREQ=WEEKLY;COUNT=2\r\nEXDATE:20261125T100000\r\nEXDATE:20261202T100000\r\n",
            )),
        );
        let data = load(&root).expect("load");
        assert!(data.items.is_empty(), "{:?}", data.items);
    }
}
