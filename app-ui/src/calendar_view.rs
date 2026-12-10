//! Read-only calendar data for the month and week views.
//!
//! One vdir collection at `<vault>/calendar` is loaded into flat, sorted items. The view
//! only needs a start date, an optional wall time and a label; it never writes the store.

use std::path::Path;

use app_calendar::{CalendarEvent, CalendarStore, EventStatus, EventTime, StoreError};
use jiff::Span;
use jiff::civil::Date;

/// Local calendar collection inside the vault.
///
/// shortcut: one fixed collection at the vault root, upgrade when settings or vdir
/// discovery can choose another calendar folder.
pub(crate) const CALENDAR_DIR: &str = "calendar";

pub(crate) const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CalendarItem {
    /// Resource that holds this event, needed to edit it.
    pub name: String,
    pub uid: String,
    pub date: Date,
    /// `HH:MM` as written in the `.ics`; `None` for all-day events.
    pub time: Option<String>,
    pub summary: String,
    pub recurring: bool,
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
        self.items.iter().filter(move |item| item.date == date)
    }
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
    for name in names {
        match store.read_calendar(&name) {
            Ok(stored) => {
                for event in stored.calendar.events() {
                    match event {
                        Ok(event) => collect(&name, &event, &mut data),
                        Err(error) => data.warnings.push(format!("{name}: {error}")),
                    }
                }
            }
            Err(error) => data.warnings.push(format!("{name}: {error}")),
        }
    }
    data.items.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.time.cmp(&b.time))
            .then_with(|| a.summary.cmp(&b.summary))
    });
    Ok(data)
}

fn collect(name: &str, event: &CalendarEvent, data: &mut CalendarData) {
    if event.status == Some(EventStatus::Cancelled) {
        return;
    }
    let (date, time) = match &event.start {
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
    data.items.push(CalendarItem {
        name: name.to_owned(),
        uid: event.uid.clone(),
        date,
        time,
        summary,
        recurring: event.recurring,
    });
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
    let day = format!(
        "{} {} {}",
        date.strftime("%a"),
        date.day(),
        date.strftime("%b")
    );
    if date == today {
        format!("Today · {day}")
    } else if date == today.tomorrow().unwrap_or(today) {
        format!("Tomorrow · {day}")
    } else {
        day
    }
}

pub(crate) fn week_label(days: &[Date]) -> String {
    match (days.first(), days.last()) {
        // A week that crosses New Year would otherwise name only the end year.
        (Some(first), Some(last)) if first.year() != last.year() => {
            format!(
                "{} – {}",
                first.strftime("%b %d, %Y"),
                last.strftime("%b %d, %Y")
            )
        }
        (Some(first), Some(last)) => {
            format!(
                "{} – {}",
                first.strftime("%b %d"),
                last.strftime("%b %d, %Y")
            )
        }
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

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
                vevent("timed", "20261125T090000", "Standup", ""),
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
                    "RRULE:FREQ=WEEKLY\r\n"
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
                    date: date(2026, 11, 25),
                    time: None,
                    summary: "Release".to_owned(),
                    recurring: false,
                },
                CalendarItem {
                    name: "one.ics".to_owned(),
                    uid: "timed".to_owned(),
                    date: date(2026, 11, 25),
                    time: Some("09:00".to_owned()),
                    summary: "Standup".to_owned(),
                    recurring: false,
                },
                CalendarItem {
                    name: "one.ics".to_owned(),
                    uid: "recurring".to_owned(),
                    date: date(2026, 11, 26),
                    time: Some("10:00".to_owned()),
                    summary: "Weekly".to_owned(),
                    recurring: true,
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
        assert_eq!(week_label(&days), "Nov 23 – Nov 29, 2026");
    }

    #[test]
    fn day_label_names_today_and_tomorrow() {
        let today = date(2026, 11, 25);

        assert_eq!(day_label(today, today), "Today · Wed 25 Nov");
        assert_eq!(
            day_label(date(2026, 11, 26), today),
            "Tomorrow · Thu 26 Nov"
        );
        assert_eq!(day_label(date(2026, 12, 1), today), "Tue 1 Dec");
    }

    #[test]
    fn item_text_puts_time_and_recurrence_marker_before_the_summary() {
        let item = CalendarItem {
            name: "one.ics".to_owned(),
            uid: "one".to_owned(),
            date: date(2026, 11, 25),
            time: Some("09:05".to_owned()),
            summary: "Standup".to_owned(),
            recurring: true,
        };
        assert_eq!(item_text(&item), "09:05 ↻ Standup");
    }
}
