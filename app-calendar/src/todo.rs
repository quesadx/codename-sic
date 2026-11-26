//! VTODO views and the mapping to the Markdown task model.
//!
//! A VTODO is a standalone calendar task. `CalendarTodo` decodes the fields the app shows;
//! `TaskFields` is the same task in the shape the Markdown task parser and index use.
//! `CalendarFile::from_task` creates a fresh one-VTODO calendar; existing files are never
//! regenerated from a view.

use calcard::common::PartialDateTime;
use calcard::icalendar::{
    ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarEntry, ICalendarParameter,
    ICalendarParameterName, ICalendarProperty, ICalendarStatus, ICalendarValue, ICalendarValueType,
};
use jiff::civil::Date;
use jiff::{Timestamp, ZonedDateTime};

use crate::{CalendarFile, Error, EventTime, civil_datetime, entry, parse_time, text};

const PRODID: &str = "-//sic//calendar//EN";

/// RFC 5545 VTODO states in the app's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TodoStatus {
    NeedsAction,
    InProcess,
    Completed,
    Cancelled,
}

impl TodoStatus {
    /// The `app-core` task status string (`todo`, `done` or `cancelled`).
    pub fn as_task_status(self) -> &'static str {
        match self {
            Self::NeedsAction | Self::InProcess => "todo",
            Self::Completed => "done",
            Self::Cancelled => "cancelled",
        }
    }

    /// Map an `app-core` task status string. In-process todos read as open tasks.
    pub fn from_task_status(status: &str) -> Option<Self> {
        match status {
            "todo" => Some(Self::NeedsAction),
            "done" => Some(Self::Completed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }

    fn from_ical(status: &ICalendarStatus) -> Self {
        match status {
            ICalendarStatus::InProcess => Self::InProcess,
            ICalendarStatus::Completed | ICalendarStatus::Final => Self::Completed,
            ICalendarStatus::Cancelled | ICalendarStatus::Failed => Self::Cancelled,
            // NEEDS-ACTION, the draft task states and event-only statuses read as open.
            _ => Self::NeedsAction,
        }
    }

    fn to_ical(self) -> ICalendarStatus {
        match self {
            Self::NeedsAction => ICalendarStatus::NeedsAction,
            Self::InProcess => ICalendarStatus::InProcess,
            Self::Completed => ICalendarStatus::Completed,
            Self::Cancelled => ICalendarStatus::Cancelled,
        }
    }
}

/// The app's six-level task priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TodoPriority {
    Highest,
    High,
    Medium,
    Normal,
    Low,
    Lowest,
}

impl TodoPriority {
    /// The `app-core` priority string.
    pub fn as_task_priority(self) -> &'static str {
        match self {
            Self::Highest => "highest",
            Self::High => "high",
            Self::Medium => "medium",
            Self::Normal => "normal",
            Self::Low => "low",
            Self::Lowest => "lowest",
        }
    }

    pub fn from_task_priority(priority: &str) -> Option<Self> {
        match priority {
            "highest" => Some(Self::Highest),
            "high" => Some(Self::High),
            "medium" => Some(Self::Medium),
            "normal" => Some(Self::Normal),
            "low" => Some(Self::Low),
            "lowest" => Some(Self::Lowest),
            _ => None,
        }
    }

    /// RFC 5545 PRIORITY buckets: 1 highest, 5 medium, 9 lowest, 0 undefined.
    fn from_ical(priority: i64) -> Option<Self> {
        match priority {
            0 => Some(Self::Normal),
            1 => Some(Self::Highest),
            2..=4 => Some(Self::High),
            5 => Some(Self::Medium),
            6..=8 => Some(Self::Low),
            9 => Some(Self::Lowest),
            _ => None,
        }
    }

    fn to_ical(self) -> i64 {
        match self {
            Self::Highest => 1,
            Self::High => 2,
            Self::Medium => 5,
            Self::Normal => 0,
            Self::Low => 7,
            Self::Lowest => 9,
        }
    }
}

/// One VTODO decoded into the fields the app uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarTodo {
    pub uid: String,
    pub summary: String,
    pub description: Option<String>,
    pub status: TodoStatus,
    pub start: Option<EventTime>,
    pub due: Option<EventTime>,
    pub completed: Option<Timestamp>,
    pub priority: Option<TodoPriority>,
    pub percent_complete: Option<u8>,
    pub categories: Vec<String>,
}

impl CalendarTodo {
    pub(crate) fn decode(component: &ICalendarComponent) -> Result<Self, String> {
        let uid = text(component, ICalendarProperty::Uid)
            .filter(|uid| !uid.is_empty())
            .ok_or("missing UID")?
            .to_string();
        let start = entry(component, ICalendarProperty::Dtstart)
            .map(|entry| parse_time(entry, "DTSTART"))
            .transpose()?;
        let due = entry(component, ICalendarProperty::Due)
            .map(|entry| parse_time(entry, "DUE"))
            .transpose()?;
        let completed = entry(component, ICalendarProperty::Completed)
            .map(parse_completed)
            .transpose()?;
        let priority = entry(component, ICalendarProperty::Priority)
            .map(parse_priority)
            .transpose()?;
        let percent_complete = entry(component, ICalendarProperty::PercentComplete)
            .map(parse_percent_complete)
            .transpose()?;

        Ok(Self {
            uid,
            summary: text(component, ICalendarProperty::Summary)
                .unwrap_or_default()
                .to_string(),
            description: text(component, ICalendarProperty::Description).map(str::to_string),
            status: status(component),
            start,
            due,
            completed,
            priority,
            percent_complete,
            categories: categories(component),
        })
    }

    /// The task fields the Markdown model keeps. Times of day and zones collapse to their
    /// civil date; unknown categories are dropped.
    pub fn task_fields(&self) -> TaskFields {
        TaskFields {
            title: self.summary.clone(),
            status: self.status,
            scheduled: self.start.as_ref().map(EventTime::date),
            due: self.due.as_ref().map(EventTime::date),
            priority: self.priority,
            project: self.category("project:").map(str::to_string),
            repo: self.category("repo:").map(str::to_string),
            follow_up: self.category("follow-up:").map(str::to_string),
        }
    }

    fn category(&self, prefix: &str) -> Option<&str> {
        self.categories.iter().find_map(|category| {
            category
                .strip_prefix(prefix)
                .filter(|value| !value.is_empty())
        })
    }
}

/// The Markdown task fields a VTODO maps to and from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskFields {
    pub title: String,
    pub status: TodoStatus,
    pub scheduled: Option<Date>,
    pub due: Option<Date>,
    pub priority: Option<TodoPriority>,
    pub project: Option<String>,
    pub repo: Option<String>,
    pub follow_up: Option<String>,
}

impl CalendarFile {
    /// Create a calendar holding one VTODO built from Markdown task fields.
    ///
    /// This is for new tasks only: unlike an edit, there is no existing file whose unknown
    /// properties could be lost. The result still needs a caller-owned UID.
    pub fn from_task(uid: &str, fields: &TaskFields) -> Result<Self, Error> {
        if uid.trim().is_empty() {
            return Err(Error::InvalidTodo("missing UID".to_string()));
        }

        let mut root = ICalendarComponent::new(ICalendarComponentType::VCalendar);
        root.add_property(ICalendarProperty::Version, "2.0");
        root.add_property(ICalendarProperty::Prodid, PRODID);

        let mut todo = ICalendarComponent::new(ICalendarComponentType::VTodo);
        todo.add_property(ICalendarProperty::Uid, uid);
        todo.add_dtstamp(utc_partial(Timestamp::now()));
        todo.add_property(ICalendarProperty::Summary, fields.title.as_str());
        todo.add_property(ICalendarProperty::Status, fields.status.to_ical());
        if let Some(scheduled) = fields.scheduled {
            todo.add_property_with_params(
                ICalendarProperty::Dtstart,
                [date_param()],
                date_partial(scheduled),
            );
        }
        if let Some(due) = fields.due {
            todo.add_property_with_params(
                ICalendarProperty::Due,
                [date_param()],
                date_partial(due),
            );
        }
        if let Some(priority) = fields.priority {
            todo.add_property(ICalendarProperty::Priority, priority.to_ical());
        }

        let mut categories = Vec::with_capacity(3);
        if let Some(project) = &fields.project {
            categories.push(format!("project:{project}"));
        }
        if let Some(repo) = &fields.repo {
            categories.push(format!("repo:{repo}"));
        }
        if let Some(follow_up) = &fields.follow_up {
            categories.push(format!("follow-up:{follow_up}"));
        }
        if !categories.is_empty() {
            todo.entries.push(
                ICalendarEntry::new(ICalendarProperty::Categories)
                    .with_values(categories.into_iter().map(ICalendarValue::Text).collect()),
            );
        }

        root.component_ids.push(1);
        Ok(Self {
            inner: ICalendar {
                components: vec![root, todo],
            },
        })
    }
}

fn status(component: &ICalendarComponent) -> TodoStatus {
    entry(component, ICalendarProperty::Status)
        .and_then(|entry| {
            entry.values.iter().find_map(|value| match value {
                ICalendarValue::Status(status) => Some(TodoStatus::from_ical(status)),
                _ => None,
            })
        })
        .unwrap_or(TodoStatus::NeedsAction)
}

fn integer(entry: &ICalendarEntry) -> Option<i64> {
    entry.values.iter().find_map(|value| match value {
        ICalendarValue::Integer(value) => Some(*value),
        _ => None,
    })
}

fn parse_priority(entry: &ICalendarEntry) -> Result<TodoPriority, String> {
    let value = integer(entry).ok_or("PRIORITY is not an integer")?;
    TodoPriority::from_ical(value).ok_or_else(|| format!("PRIORITY {value} is outside 0-9"))
}

fn parse_percent_complete(entry: &ICalendarEntry) -> Result<u8, String> {
    let value = integer(entry).ok_or("PERCENT-COMPLETE is not an integer")?;
    u8::try_from(value)
        .ok()
        .filter(|value| *value <= 100)
        .ok_or_else(|| format!("PERCENT-COMPLETE {value} is outside 0-100"))
}

fn parse_completed(entry: &ICalendarEntry) -> Result<Timestamp, String> {
    let value = crate::partial_date_time(entry).ok_or("COMPLETED is not a date-time")?;
    if value.tz_hour != Some(0) || value.tz_minute.unwrap_or(0) != 0 {
        return Err("COMPLETED must be a UTC date-time".to_string());
    }
    let local = civil_datetime(value, "COMPLETED")?;
    let zoned: ZonedDateTime = local
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .map_err(|err| format!("COMPLETED date-time: {err}"))?;
    Ok(zoned.timestamp())
}

fn categories(component: &ICalendarComponent) -> Vec<String> {
    component
        .entries
        .iter()
        .filter(|entry| entry.name == ICalendarProperty::Categories)
        .flat_map(|entry| &entry.values)
        .filter_map(|value| match value {
            ICalendarValue::Text(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn date_param() -> ICalendarParameter {
    ICalendarParameter::new(ICalendarParameterName::Value, ICalendarValueType::Date)
}

fn date_partial(date: Date) -> PartialDateTime {
    PartialDateTime {
        year: Some(date.year() as u16),
        month: Some(date.month() as u8),
        day: Some(date.day() as u8),
        ..PartialDateTime::default()
    }
}

fn utc_partial(timestamp: Timestamp) -> PartialDateTime {
    let zoned = timestamp.to_zoned_datetime(jiff::tz::TimeZone::UTC);
    let datetime = zoned.datetime();
    PartialDateTime {
        year: Some(datetime.year() as u16),
        month: Some(datetime.month() as u8),
        day: Some(datetime.day() as u8),
        hour: Some(datetime.hour() as u8),
        minute: Some(datetime.minute() as u8),
        second: Some(datetime.second() as u8),
        tz_hour: Some(0),
        tz_minute: Some(0),
        tz_minus: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn calendar(body: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n{body}END:VCALENDAR\r\n"
        )
    }

    fn vtodo(body: &str) -> String {
        format!("BEGIN:VTODO\r\nDTSTAMP:20261120T120000Z\r\n{body}END:VTODO\r\n")
    }

    fn parse_todos(body: &str) -> Vec<CalendarTodo> {
        let file = CalendarFile::parse(&calendar(body)).expect("parse calendar");
        file.todos().map(|todo| todo.expect("parse todo")).collect()
    }

    fn task_fields() -> TaskFields {
        TaskFields {
            title: "Ship, escape; test".to_string(),
            status: TodoStatus::Completed,
            scheduled: Some(jiff::civil::date(2026, 11, 20)),
            due: Some(jiff::civil::date(2026, 11, 25)),
            priority: Some(TodoPriority::High),
            project: Some("M4".to_string()),
            repo: Some("sic".to_string()),
            follow_up: Some("https://example.com/pull/1".to_string()),
        }
    }

    #[test]
    fn parses_all_todo_fields() {
        let input = vtodo(
            "UID:task@example.com\r\nSUMMARY:Ship VTODO\r\nDESCRIPTION:Long form\r\n\
             STATUS:IN-PROCESS\r\nDTSTART;VALUE=DATE:20261120\r\n\
             DUE;VALUE=DATE:20261125\r\nCOMPLETED:20261124T180000Z\r\nPRIORITY:2\r\n\
             PERCENT-COMPLETE:40\r\n\
             CATEGORIES:project:M4,repo:sic,follow-up:https://example.com/pull/1,other\r\n",
        );
        let todos = parse_todos(&input);
        assert_eq!(todos.len(), 1);
        let todo = &todos[0];

        assert_eq!(todo.uid, "task@example.com");
        assert_eq!(todo.summary, "Ship VTODO");
        assert_eq!(todo.description.as_deref(), Some("Long form"));
        assert_eq!(todo.status, TodoStatus::InProcess);
        assert_eq!(
            todo.start,
            Some(EventTime::Date(jiff::civil::date(2026, 11, 20)))
        );
        assert_eq!(
            todo.due,
            Some(EventTime::Date(jiff::civil::date(2026, 11, 25)))
        );
        assert_eq!(
            todo.completed.expect("completed").to_string(),
            "2026-11-24T18:00:00Z"
        );
        assert_eq!(todo.priority, Some(TodoPriority::High));
        assert_eq!(todo.percent_complete, Some(40));
        assert_eq!(todo.categories.len(), 4);

        let fields = todo.task_fields();
        assert_eq!(fields.title, "Ship VTODO");
        assert_eq!(fields.status, TodoStatus::InProcess);
        assert_eq!(fields.scheduled, Some(jiff::civil::date(2026, 11, 20)));
        assert_eq!(fields.due, Some(jiff::civil::date(2026, 11, 25)));
        assert_eq!(fields.priority, Some(TodoPriority::High));
        assert_eq!(fields.project.as_deref(), Some("M4"));
        assert_eq!(fields.repo.as_deref(), Some("sic"));
        assert_eq!(
            fields.follow_up.as_deref(),
            Some("https://example.com/pull/1")
        );
    }

    #[test]
    fn maps_statuses_and_priorities_in_both_directions() {
        for (ical, expected, task) in [
            ("NEEDS-ACTION", TodoStatus::NeedsAction, "todo"),
            ("IN-PROCESS", TodoStatus::InProcess, "todo"),
            ("COMPLETED", TodoStatus::Completed, "done"),
            ("CANCELLED", TodoStatus::Cancelled, "cancelled"),
            ("DRAFT", TodoStatus::NeedsAction, "todo"),
            ("PENDING", TodoStatus::NeedsAction, "todo"),
            ("FINAL", TodoStatus::Completed, "done"),
            ("FAILED", TodoStatus::Cancelled, "cancelled"),
        ] {
            let input = vtodo(&format!(
                "UID:status@example.com\r\nSUMMARY:Status\r\nSTATUS:{ical}\r\n"
            ));
            let todo = &parse_todos(&input)[0];
            assert_eq!(todo.status, expected, "STATUS:{ical}");
            assert_eq!(todo.status.as_task_status(), task, "STATUS:{ical}");
        }
        assert_eq!(
            parse_todos(&vtodo("UID:bare@example.com\r\nSUMMARY:Bare\r\n"))[0].status,
            TodoStatus::NeedsAction
        );
        for (task, ical) in [
            ("todo", TodoStatus::NeedsAction),
            ("done", TodoStatus::Completed),
            ("cancelled", TodoStatus::Cancelled),
        ] {
            assert_eq!(TodoStatus::from_task_status(task), Some(ical));
            assert_eq!(ical.as_task_status(), task);
        }
        assert_eq!(TodoStatus::from_task_status("unknown"), None);

        for (task, ical) in [
            ("highest", 1),
            ("high", 2),
            ("medium", 5),
            ("normal", 0),
            ("low", 7),
            ("lowest", 9),
        ] {
            let priority = TodoPriority::from_task_priority(task).expect("task priority");
            assert_eq!(priority.as_task_priority(), task);
            let input = vtodo(&format!(
                "UID:priority@example.com\r\nSUMMARY:Priority\r\nPRIORITY:{ical}\r\n"
            ));
            assert_eq!(parse_todos(&input)[0].priority, Some(priority), "{task}");
        }
        assert_eq!(TodoPriority::from_task_priority("unknown"), None);

        for (ical, expected) in [
            (0, Some(TodoPriority::Normal)),
            (1, Some(TodoPriority::Highest)),
            (2, Some(TodoPriority::High)),
            (3, Some(TodoPriority::High)),
            (4, Some(TodoPriority::High)),
            (5, Some(TodoPriority::Medium)),
            (6, Some(TodoPriority::Low)),
            (7, Some(TodoPriority::Low)),
            (8, Some(TodoPriority::Low)),
            (9, Some(TodoPriority::Lowest)),
        ] {
            let input = vtodo(&format!(
                "UID:bucket@example.com\r\nSUMMARY:Priority\r\nPRIORITY:{ical}\r\n"
            ));
            assert_eq!(parse_todos(&input)[0].priority, expected, "PRIORITY:{ical}");
        }
    }

    #[test]
    fn creates_a_todo_from_task_fields_and_maps_it_back() {
        let fields = task_fields();
        let file = CalendarFile::from_task("task-1@example.com", &fields).expect("create");

        let written = file.to_ical();
        for marker in [
            "BEGIN:VTODO",
            "UID:task-1@example.com",
            "DTSTAMP:",
            "SUMMARY:Ship\\, escape\\; test",
            "STATUS:COMPLETED",
            "DTSTART;VALUE=DATE:20261120",
            "DUE;VALUE=DATE:20261125",
            "PRIORITY:2",
            "CATEGORIES:project:M4,repo:sic,follow-up:https://example.com/pull/1",
        ] {
            assert!(written.contains(marker), "missing {marker:?} in {written}");
        }

        let reparsed = CalendarFile::parse(&written).expect("reparse");
        let todo = reparsed.todos().next().expect("todo").expect("valid todo");
        assert_eq!(todo.task_fields(), fields);
    }

    #[test]
    fn rejects_a_todo_without_uid_on_creation() {
        let mut fields = task_fields();
        fields.project = None;
        assert!(matches!(
            CalendarFile::from_task(" ", &fields),
            Err(Error::InvalidTodo(_))
        ));
    }

    #[test]
    fn date_times_map_to_their_civil_date() {
        let input = vtodo(
            "UID:zoned-task@example.com\r\nSUMMARY:Zoned\r\n\
             DTSTART;TZID=Europe/Berlin:20261125T220000\r\n\
             DUE;TZID=Europe/Berlin:20261126T010000\r\n",
        );
        let fields = parse_todos(&input)[0].task_fields();
        assert_eq!(fields.scheduled, Some(jiff::civil::date(2026, 11, 25)));
        assert_eq!(fields.due, Some(jiff::civil::date(2026, 11, 26)));
    }

    #[test]
    fn one_bad_todo_does_not_hide_valid_siblings() {
        let bad = vtodo("SUMMARY:No UID\r\n");
        let bad_priority = vtodo("UID:bad-priority@example.com\r\nSUMMARY:Bad\r\nPRIORITY:42\r\n");
        let good = vtodo("UID:good@example.com\r\nSUMMARY:Fine\r\n");
        let input = calendar(&format!("{bad}{bad_priority}{good}"));
        let file = CalendarFile::parse(&input).expect("parse calendar");
        let mut todos = file.todos();

        let error = todos.next().expect("bad todo").expect_err("must fail");
        assert!(
            matches!(error, Error::Todo { index, ref reason } if index == 0 && reason.contains("UID")),
            "{error:?}"
        );
        let error = todos.next().expect("bad priority").expect_err("must fail");
        assert!(
            matches!(error, Error::Todo { index, ref reason } if index == 1 && reason.contains("PRIORITY")),
            "{error:?}"
        );
        assert_eq!(
            todos.next().expect("good todo").expect("valid").uid,
            "good@example.com"
        );
    }

    #[test]
    fn serialization_preserves_unmodelled_todo_data_and_is_stable() {
        let input = calendar(&vtodo(
            "UID:recurring-task@example.com\r\nSUMMARY:Recurring task\r\n\
             DTSTART;TZID=Europe/Berlin:20261125T100000\r\n\
             RRULE:FREQ=WEEKLY;BYDAY=WE\r\nX-SIC-TEST:keep-me\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\n\
             DESCRIPTION:Reminder\r\nEND:VALARM\r\n",
        ));
        let file = CalendarFile::parse(&input).expect("parse calendar");
        let written = file.to_ical();

        for marker in [
            "BEGIN:VTODO",
            "RRULE:FREQ=WEEKLY;BYDAY=WE",
            "X-SIC-TEST:keep-me",
            "BEGIN:VALARM",
        ] {
            assert!(written.contains(marker), "missing {marker:?} in {written}");
        }
        let reparsed = CalendarFile::parse(&written).expect("reparse");
        assert_eq!(reparsed.to_ical(), written);
    }

    fn text_char() -> impl Strategy<Value = char> {
        prop_oneof![
            any::<char>().prop_filter("printable", |c| !c.is_control()),
            Just('\n'),
            Just('\r'),
            Just('\\'),
            Just(';'),
            Just(','),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn task_title_survives_create_serialize_and_parse(chars in prop::collection::vec(text_char(), 0..40)) {
            let title: String = chars.into_iter().collect();
            let fields = TaskFields {
                title: title.clone(),
                status: TodoStatus::NeedsAction,
                scheduled: None,
                due: None,
                priority: None,
                project: None,
                repo: None,
                follow_up: None,
            };
            let file = CalendarFile::from_task("prop@example.com", &fields).expect("create");
            let reparsed = CalendarFile::parse(&file.to_ical()).expect("parse");
            let todo = reparsed.todos().next().expect("todo").expect("valid todo");
            prop_assert_eq!(todo.task_fields().title, title);
        }
    }
}
