//! iCalendar boundary for ksic.
//!
//! `CalendarFile` wraps the parsed iCalendar stream: typed `CalendarEvent` and
//! `CalendarTodo` views decode the fields the app needs, while serialization writes the
//! parsed components back unchanged so recurrence rules, alarms, timezone definitions and
//! unknown properties are never dropped. `CalendarStore` keeps those files in a vdir
//! collection. This crate owns the `calcard`/`chrono` boundary; its public API uses
//! `jiff` types only.
// Tests run on the desktop only; D-0058 limits apply to code the web build runs.
#![cfg_attr(test, allow(clippy::disallowed_methods))]

#[cfg(feature = "caldav")]
mod caldav;
mod event;
mod store;
mod todo;
mod transfer;

#[cfg(feature = "caldav")]
pub use caldav::{CalDavConfig, CalendarCollection, SyncError, SyncReport, discover, sync};
pub use event::{EventFields, Frequency};
pub use store::{CalendarStore, StoreError, StoredCalendar};
pub use todo::{CalendarTodo, TaskFields, TodoPriority, TodoStatus};
pub use transfer::{ExportReport, ImportReport, TransferError, export_file, import_file};

use std::time::Duration;

use calcard::Entry;
use calcard::common::PartialDateTime;
use calcard::icalendar::{
    ICalendar, ICalendarAction, ICalendarComponent, ICalendarComponentType, ICalendarDuration,
    ICalendarEntry, ICalendarParameterName, ICalendarParameterValue, ICalendarProperty,
    ICalendarRecurrenceRule, ICalendarRelated, ICalendarStatus, ICalendarValue, ICalendarValueType,
};
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, ZonedDateTime};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid iCalendar data: {0}")]
    Parse(String),
    #[error("VEVENT {index}: {reason}")]
    Event { index: usize, reason: String },
    #[error("VTODO {index}: {reason}")]
    Todo { index: usize, reason: String },
    #[error("event {0:?} not found")]
    EventNotFound(String),
    #[error("invalid event: {0}")]
    InvalidEvent(String),
    #[error("cannot create VTODO: {0}")]
    InvalidTodo(String),
    #[error("cannot resolve time: {0}")]
    Time(String),
}

/// One VCALENDAR stream, kept in its parsed form for lossless serialization.
pub struct CalendarFile {
    inner: ICalendar,
}

impl CalendarFile {
    pub fn parse(input: &str) -> Result<Self, Error> {
        ICalendar::parse(input)
            .map(|inner| Self { inner })
            .map_err(|entry| Error::Parse(parse_error(entry)))
    }

    /// Serialize the parsed calendar, including components this crate does not decode.
    pub fn to_ical(&self) -> String {
        self.inner.to_string()
    }

    /// Typed views of the VEVENT components. Invalid events report their event index and
    /// do not hide the remaining valid events.
    pub fn events(&self) -> impl Iterator<Item = Result<CalendarEvent, Error>> + '_ {
        self.inner
            .components
            .iter()
            .filter(|component| component.component_type == ICalendarComponentType::VEvent)
            .enumerate()
            .map(|(index, component)| {
                CalendarEvent::decode(component, &self.inner.components)
                    .map_err(|reason| Error::Event { index, reason })
            })
    }

    /// Expanded occurrences of every recurring VEVENT (RRULE, EXDATE and moved
    /// RECURRENCE-ID instances applied by `calcard`), in each event's own wall time.
    /// Moved instances come back through [`events`](Self::events) instead. A rule
    /// `calcard` rejects yields its stored start, so the event still shows once; a
    /// series whose occurrences were all skipped yields nothing.
    // shortcut: at most `OCCURRENCE_LIMIT` per series counted from DTSTART (a daily
    // series runs ~27 years), upgrade to range-bounded expansion when calcard offers one.
    pub fn occurrences(&self) -> Vec<Occurrence> {
        let series: std::collections::BTreeSet<&str> = self
            .inner
            .components
            .iter()
            .filter(|component| component.component_type == ICalendarComponentType::VEvent)
            .filter(|component| entry(component, ICalendarProperty::Rrule).is_some())
            .filter_map(|component| text(component, ICalendarProperty::Uid))
            .collect();
        if series.len() <= 1 {
            return self.expand(&self.inner);
        }
        // calcard's limit is shared by the whole file, so an endless series would starve
        // the ones after it: expand each series alone, the others hidden in a copy whose
        // component indices still match `inner`.
        series
            .into_iter()
            .flat_map(|uid| {
                let mut alone = self.inner.clone();
                for component in &mut alone.components {
                    if component.component_type.has_time_ranges()
                        && text(component, ICalendarProperty::Uid) != Some(uid)
                    {
                        component.component_type = ICalendarComponentType::VAlarm;
                    }
                }
                self.expand(&alone)
            })
            .collect()
    }

    fn expand(&self, calendar: &ICalendar) -> Vec<Occurrence> {
        let expanded =
            calendar.expand_dates(calcard::common::timezone::Tz::Floating, OCCURRENCE_LIMIT);
        let rejected = expanded.errors.iter().filter_map(|error| {
            let component = self.inner.components.get(error.comp_id as usize)?;
            entry(component, ICalendarProperty::Rrule)?;
            let event = CalendarEvent::decode(component, &self.inner.components).ok()?;
            Some(Occurrence {
                uid: event.uid,
                start: match event.start {
                    EventTime::Date(date) => date.to_datetime(jiff::civil::Time::midnight()),
                    EventTime::DateTime { local, .. } => local,
                },
            })
        });
        expanded
            .events
            .iter()
            .filter_map(|occurrence| {
                let component = self.inner.components.get(occurrence.comp_id as usize)?;
                entry(component, ICalendarProperty::Rrule)?;
                Some(Occurrence {
                    uid: text(component, ICalendarProperty::Uid)?.to_string(),
                    // chrono prints `YYYY-MM-DD HH:MM:SS`, which jiff parses as is.
                    start: occurrence.start.naive_local().to_string().parse().ok()?,
                })
            })
            .chain(rejected)
            .collect()
    }

    /// Typed views of the VTODO components, indexed among the todos.
    pub fn todos(&self) -> impl Iterator<Item = Result<CalendarTodo, Error>> + '_ {
        self.inner
            .components
            .iter()
            .filter(|component| component.component_type == ICalendarComponentType::VTodo)
            .enumerate()
            .map(|(index, component)| {
                CalendarTodo::decode(component).map_err(|reason| Error::Todo { index, reason })
            })
    }

    /// Number of VEVENT and VTODO components, valid or not. The UI uses this before
    /// deleting a whole resource.
    pub fn component_count(&self) -> usize {
        self.inner
            .components
            .iter()
            .filter(|component| {
                matches!(
                    component.component_type,
                    ICalendarComponentType::VEvent | ICalendarComponentType::VTodo
                )
            })
            .count()
    }
}

fn parse_error(entry: Entry) -> String {
    match entry {
        Entry::VCard(_) => "input is a vCard, not an iCalendar".to_string(),
        Entry::InvalidLine(line) => format!("invalid line {line:?}"),
        Entry::UnexpectedComponentEnd { expected, found } => {
            format!(
                "unexpected END:{}, expected END:{}",
                found.as_str(),
                expected.as_str()
            )
        }
        Entry::UnterminatedComponent(component) => {
            format!("unterminated component {component}")
        }
        Entry::TooManyComponents => "too many components".to_string(),
        Entry::ICalendar(_) | Entry::Eof => "no VCALENDAR component".to_string(),
        _ => "unrecognised iCalendar error".to_string(),
    }
}

/// One optional vault path on a VEVENT; see D-0040. Kept as X-SIC-LINK so
/// calendars written before the ksic rename keep their links.
pub(crate) const LINK_PROPERTY: &str = "X-SIC-LINK";

/// Encode a path for the unknown-property text parser, which splits on `;`.
pub(crate) fn encode_link(path: &str) -> String {
    path.replace('%', "%25").replace(';', "%3B")
}

/// Decode [`encode_link`]; `%3B` before `%25` so `%253B` decodes to `%3B`.
pub(crate) fn decode_link(value: &str) -> String {
    value.replace("%3B", ";").replace("%25", "%")
}

/// Occurrences produced per series by [`CalendarFile::occurrences`].
const OCCURRENCE_LIMIT: usize = 10_000;

/// One expanded instance of a recurring event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Occurrence {
    pub uid: String,
    pub start: DateTime,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEvent {
    pub uid: String,
    pub summary: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub status: Option<EventStatus>,
    pub start: EventTime,
    pub end: Option<EventEnd>,
    pub recurrence_id: Option<EventTime>,
    pub recurring: bool,
    /// The RRULE when it is a bare daily to yearly `FREQ`; any other rule reads as `None`.
    pub repeat: Option<Frequency>,
    /// Vault-relative note or folder linked to this event.
    pub link: Option<String>,
    /// Free-text `CATEGORIES` values; the calendar filter and Day list use them.
    pub categories: Vec<String>,
    /// Desktop-display alarms attached to this event. Unsupported alarms are skipped.
    pub alarms: Vec<Alarm>,
}

impl CalendarEvent {
    pub(crate) fn decode(
        component: &ICalendarComponent,
        components: &[ICalendarComponent],
    ) -> Result<Self, String> {
        let uid = text(component, ICalendarProperty::Uid)
            .filter(|uid| !uid.is_empty())
            .ok_or("missing UID")?
            .to_string();
        let start_entry = entry(component, ICalendarProperty::Dtstart).ok_or("missing DTSTART")?;
        let start = parse_time(start_entry, "DTSTART")?;

        let end = match entry(component, ICalendarProperty::Dtend) {
            Some(end_entry) => {
                let end = parse_time(end_entry, "DTEND")?;
                if time_kind(&end) != time_kind(&start) {
                    return Err("DTEND value type does not match DTSTART".to_string());
                }
                Some(EventEnd::from(end))
            }
            None => match duration_entry(component) {
                Some(duration) => Some(EventEnd::Duration(span(duration)?)),
                None => None,
            },
        };

        let recurrence_id = entry(component, ICalendarProperty::RecurrenceId)
            .map(|entry| parse_time(entry, "RECURRENCE-ID"))
            .transpose()?;
        if let Some(recurrence_id) = &recurrence_id
            && time_kind(recurrence_id) != time_kind(&start)
        {
            return Err("RECURRENCE-ID value type does not match DTSTART".to_string());
        }

        Ok(Self {
            uid,
            summary: text(component, ICalendarProperty::Summary)
                .unwrap_or_default()
                .to_string(),
            description: text(component, ICalendarProperty::Description).map(str::to_string),
            location: text(component, ICalendarProperty::Location).map(str::to_string),
            status: status(component),
            start,
            end,
            recurrence_id,
            recurring: entry(component, ICalendarProperty::Rrule).is_some(),
            // Only a bare `FREQ` is a menu choice; anything more (BYDAY, UNTIL, an
            // interval) reads as Custom so the form never rewrites it.
            repeat: entry(component, ICalendarProperty::Rrule).and_then(|rule| {
                match rule.values.first()? {
                    ICalendarValue::RecurrenceRule(rule) if bare_frequency(rule) => {
                        Frequency::from_ical(rule.freq)
                    }
                    _ => None,
                }
            }),
            link: custom_text(component, LINK_PROPERTY)
                .map(decode_link)
                .filter(|link| !link.is_empty()),
            categories: categories(component),
            alarms: alarms(component, components),
        })
    }
}

/// A desktop-display alarm attached to an event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alarm {
    pub trigger: AlarmTrigger,
    /// `DESCRIPTION`; the UI falls back to the event start when absent.
    pub description: Option<String>,
}

/// When an alarm fires, as the offset or instant written in `TRIGGER`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AlarmTrigger {
    /// Offset before the event start.
    Before(Duration),
    /// Offset after the event start.
    After(Duration),
    /// An absolute date-time; floating values resolve in the viewer's zone.
    Absolute(EventTime),
}

fn alarms(component: &ICalendarComponent, components: &[ICalendarComponent]) -> Vec<Alarm> {
    component
        .component_ids
        .iter()
        .filter_map(|id| components.get(*id as usize))
        .filter(|child| child.component_type == ICalendarComponentType::VAlarm)
        .filter_map(alarm)
        .collect()
}

fn alarm(component: &ICalendarComponent) -> Option<Alarm> {
    let display = entry(component, ICalendarProperty::Action)?
        .values
        .iter()
        .any(|value| matches!(value, ICalendarValue::Action(ICalendarAction::Display)));
    if !display {
        return None;
    }
    let trigger_entry = entry(component, ICalendarProperty::Trigger)?;
    let related_to_end = trigger_entry.params.iter().any(|param| {
        matches!(
            (&param.name, &param.value),
            (
                ICalendarParameterName::Related,
                ICalendarParameterValue::Related(ICalendarRelated::End)
            )
        )
    });
    if related_to_end {
        // shortcut: only offsets from the start are scheduled, upgrade when end-relative
        // alarms are needed by real files.
        return None;
    }
    let trigger = match trigger_entry.values.first()? {
        ICalendarValue::Duration(duration) => {
            let offset = seconds(duration);
            if duration.neg {
                AlarmTrigger::Before(offset)
            } else {
                AlarmTrigger::After(offset)
            }
        }
        // calcard types TRIGGER as DURATION by default; absolute values need VALUE=DATE-TIME.
        ICalendarValue::PartialDateTime(_) => match parse_time(trigger_entry, "TRIGGER").ok()? {
            time @ EventTime::DateTime { .. } => AlarmTrigger::Absolute(time),
            EventTime::Date(_) => return None,
        },
        _ => return None,
    };
    Some(Alarm {
        trigger,
        description: text(component, ICalendarProperty::Description).map(str::to_string),
    })
}

fn seconds(duration: &ICalendarDuration) -> Duration {
    Duration::from_secs(
        u64::from(duration.weeks) * 7 * 86_400
            + u64::from(duration.days) * 86_400
            + u64::from(duration.hours) * 3_600
            + u64::from(duration.minutes) * 60
            + u64::from(duration.seconds),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventStatus {
    Tentative,
    Confirmed,
    Cancelled,
}

/// The start of an event: a whole date (all-day) or a civil date-time in a zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventTime {
    Date(Date),
    DateTime { local: DateTime, zone: EventZone },
}

impl EventTime {
    /// Resolve a date-time to an instant. All-day dates and floating times have no single
    /// instant and return `None`; unknown zones are errors.
    pub fn to_zoned(&self) -> Result<Option<ZonedDateTime>, Error> {
        let Self::DateTime { local, zone } = self else {
            return Ok(None);
        };
        let zoned = match zone {
            EventZone::Utc => local.to_zoned_datetime(jiff::tz::TimeZone::UTC),
            EventZone::Named(name) => local.in_tz(name),
            EventZone::Floating => return Ok(None),
        };
        zoned
            .map(Some)
            .map_err(|err| Error::Time(format!("{local} in {zone:?}: {err}")))
    }

    /// The civil date this time falls on, ignoring any time of day or zone.
    pub fn date(&self) -> Date {
        match self {
            Self::Date(date) => *date,
            Self::DateTime { local, .. } => local.date(),
        }
    }

    /// This time on the viewer's clock, as a floating value (D-0055). UTC and zoned times
    /// convert; dates, floating times and unknown zones stay as written.
    pub fn to_viewer(&self, viewer: &TimeZone) -> Self {
        match self {
            Self::Date(date) => Self::Date(*date),
            Self::DateTime { local, zone } => Self::DateTime {
                local: zone.to_viewer(*local, viewer),
                zone: EventZone::Floating,
            },
        }
    }
}

#[derive(Clone, Debug)]
pub enum EventEnd {
    Date(Date),
    DateTime { local: DateTime, zone: EventZone },
    Duration(Span),
}

impl EventEnd {
    /// The end on the viewer's clock; see [`EventTime::to_viewer`]. A duration stays.
    pub fn to_viewer(&self, viewer: &TimeZone) -> Self {
        match self {
            Self::Date(date) => Self::Date(*date),
            Self::DateTime { local, zone } => Self::DateTime {
                local: zone.to_viewer(*local, viewer),
                zone: EventZone::Floating,
            },
            Self::Duration(span) => Self::Duration(*span),
        }
    }
}

impl From<EventTime> for EventEnd {
    fn from(time: EventTime) -> Self {
        match time {
            EventTime::Date(date) => Self::Date(date),
            EventTime::DateTime { local, zone } => Self::DateTime { local, zone },
        }
    }
}

impl PartialEq for EventEnd {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Date(a), Self::Date(b)) => a == b,
            (
                Self::DateTime {
                    local: a_local,
                    zone: a_zone,
                },
                Self::DateTime {
                    local: b_local,
                    zone: b_zone,
                },
            ) => a_local == b_local && a_zone == b_zone,
            // `Span` has no `PartialEq`; field-wise equality is what tests and callers
            // mean for the exact iCalendar DURATION fields we built the span from.
            (Self::Duration(a), Self::Duration(b)) => a.fieldwise() == b.fieldwise(),
            _ => false,
        }
    }
}

impl Eq for EventEnd {}

/// The zone of a date-time value. `Floating` has no zone and is interpreted in the
/// viewer's local zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EventZone {
    Utc,
    Floating,
    Named(String),
}

impl EventZone {
    /// The zone this value resolves in. Floating values have none, and neither has a
    /// TZID jiff does not know, so such an event shows as written instead of failing.
    // shortcut: custom VTIMEZONE definitions and Windows zone names are not resolved,
    // upgrade when a real feed needs them.
    fn time_zone(&self) -> Option<TimeZone> {
        match self {
            Self::Utc => Some(TimeZone::UTC),
            Self::Named(name) => TimeZone::get(name).ok(),
            Self::Floating => None,
        }
    }

    /// The viewer's wall time for `local` written in this zone (D-0055).
    pub fn to_viewer(&self, local: DateTime, viewer: &TimeZone) -> DateTime {
        self.time_zone()
            .and_then(|zone| local.to_zoned_datetime(zone).ok())
            .map_or(local, |zoned| {
                zoned.with_time_zone(viewer.clone()).datetime()
            })
    }

    /// The inverse of [`to_viewer`](Self::to_viewer): `shown` on the viewer's clock,
    /// written in this zone.
    pub fn from_viewer(&self, shown: DateTime, viewer: &TimeZone) -> DateTime {
        self.time_zone()
            .and_then(|zone| {
                let zoned = shown.to_zoned_datetime(viewer.clone()).ok()?;
                Some(zoned.with_time_zone(zone).datetime())
            })
            .unwrap_or(shown)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TimeKind {
    Date,
    DateTime,
}

fn time_kind(time: &EventTime) -> TimeKind {
    match time {
        EventTime::Date(_) => TimeKind::Date,
        EventTime::DateTime { .. } => TimeKind::DateTime,
    }
}

fn entry(component: &ICalendarComponent, name: ICalendarProperty) -> Option<&ICalendarEntry> {
    component.entries.iter().find(|entry| entry.name == name)
}

fn text(component: &ICalendarComponent, name: ICalendarProperty) -> Option<&str> {
    entry(component, name).and_then(first_text)
}

/// Read a vendor property by name, case-insensitively. Unknown names keep their case.
fn custom_text<'a>(component: &'a ICalendarComponent, name: &str) -> Option<&'a str> {
    component
        .entries
        .iter()
        .find(|entry| entry.name.as_str().eq_ignore_ascii_case(name))
        .and_then(first_text)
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

fn first_text(entry: &ICalendarEntry) -> Option<&str> {
    entry.values.iter().find_map(|value| match value {
        ICalendarValue::Text(text) => Some(text.as_str()),
        _ => None,
    })
}

fn status(component: &ICalendarComponent) -> Option<EventStatus> {
    entry(component, ICalendarProperty::Status).and_then(|entry| {
        entry.values.iter().find_map(|value| match value {
            ICalendarValue::Status(ICalendarStatus::Tentative) => Some(EventStatus::Tentative),
            ICalendarValue::Status(ICalendarStatus::Confirmed) => Some(EventStatus::Confirmed),
            ICalendarValue::Status(ICalendarStatus::Cancelled) => Some(EventStatus::Cancelled),
            _ => None,
        })
    })
}

fn value_type(entry: &ICalendarEntry) -> Option<ICalendarValueType> {
    entry
        .params
        .iter()
        .find_map(|param| match (&param.name, &param.value) {
            (ICalendarParameterName::Value, ICalendarParameterValue::Value(value_type)) => {
                Some(*value_type)
            }
            _ => None,
        })
}

fn tzid(entry: &ICalendarEntry) -> Option<&str> {
    entry
        .params
        .iter()
        .find_map(|param| match (&param.name, &param.value) {
            (ICalendarParameterName::Tzid, ICalendarParameterValue::Text(tzid)) => {
                Some(tzid.as_str())
            }
            _ => None,
        })
}

fn partial_date_time(entry: &ICalendarEntry) -> Option<&PartialDateTime> {
    entry.values.iter().find_map(|value| match value {
        ICalendarValue::PartialDateTime(value) => Some(value.as_ref()),
        _ => None,
    })
}

fn civil_date(value: &PartialDateTime, field: &'static str) -> Result<Date, String> {
    let year = value
        .year
        .ok_or_else(|| format!("{field} is missing a year"))?;
    let month = value
        .month
        .ok_or_else(|| format!("{field} is missing a month"))?;
    let day = value
        .day
        .ok_or_else(|| format!("{field} is missing a day"))?;
    Date::new(year as i16, month as i8, day as i8).map_err(|err| format!("{field} date: {err}"))
}

fn civil_datetime(value: &PartialDateTime, field: &'static str) -> Result<DateTime, String> {
    let day = civil_date(value, field)?;
    let hour = value
        .hour
        .ok_or_else(|| format!("{field} is missing an hour"))?;
    DateTime::new(
        day.year(),
        day.month(),
        day.day(),
        hour as i8,
        value.minute.unwrap_or(0) as i8,
        value.second.unwrap_or(0) as i8,
        0,
    )
    .map_err(|err| format!("{field} date-time: {err}"))
}

/// The rule carries nothing but its `FREQ`, so a menu choice can replace it.
fn bare_frequency(rule: &ICalendarRecurrenceRule) -> bool {
    *rule
        == ICalendarRecurrenceRule {
            freq: rule.freq,
            ..Default::default()
        }
}

fn parse_time(entry: &ICalendarEntry, field: &'static str) -> Result<EventTime, String> {
    let value = partial_date_time(entry).ok_or_else(|| format!("{field} is not a date-time"))?;

    let is_date = value_type(entry) == Some(ICalendarValueType::Date) || value.hour.is_none();
    if is_date {
        return Ok(EventTime::Date(civil_date(value, field)?));
    }

    let local = civil_datetime(value, field)?;

    let zone = if let Some(hour) = value.tz_hour {
        if hour != 0 || value.tz_minute.unwrap_or(0) != 0 {
            return Err(format!("{field} uses an unsupported numeric UTC offset"));
        }
        EventZone::Utc
    } else if let Some(tzid) = tzid(entry) {
        EventZone::Named(tzid.to_string())
    } else {
        EventZone::Floating
    };

    Ok(EventTime::DateTime { local, zone })
}

fn duration_entry(component: &ICalendarComponent) -> Option<&ICalendarDuration> {
    entry(component, ICalendarProperty::Duration).and_then(|entry| {
        entry.values.iter().find_map(|value| match value {
            ICalendarValue::Duration(duration) => Some(duration),
            _ => None,
        })
    })
}

fn span(duration: &ICalendarDuration) -> Result<Span, String> {
    // RFC 5545 requires a positive DURATION on VEVENT.
    if duration.neg {
        return Err("negative DURATION".to_string());
    }
    Ok(Span::new()
        .weeks(duration.weeks)
        .days(duration.days)
        .hours(duration.hours)
        .minutes(duration.minutes)
        .seconds(duration.seconds))
}

pub(crate) fn date_partial(date: Date) -> PartialDateTime {
    PartialDateTime {
        year: Some(date.year() as u16),
        month: Some(date.month() as u8),
        day: Some(date.day() as u8),
        ..PartialDateTime::default()
    }
}

pub(crate) fn utc_partial(timestamp: Timestamp) -> PartialDateTime {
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

    fn vevent(body: &str) -> String {
        format!("BEGIN:VEVENT\r\nDTSTAMP:20261120T120000Z\r\n{body}END:VEVENT\r\n")
    }

    fn parse_events(body: &str) -> Vec<CalendarEvent> {
        let input = calendar(body);
        let file = CalendarFile::parse(&input).expect("parse calendar");
        file.events()
            .map(|event| event.expect("parse event"))
            .collect()
    }

    #[test]
    fn parses_utc_zoned_floating_and_all_day_events() {
        let utc = vevent(
            "UID:utc@example.com\r\nDTSTART:20261125T160000Z\r\nDTEND:20261125T170000Z\r\n\
             SUMMARY:UTC event\r\n",
        );
        let zoned = vevent(
            "UID:zoned@example.com\r\nDTSTART;TZID=America/Costa_Rica:20261125T090000\r\n\
             SUMMARY:Zoned event\r\n",
        );
        let floating = vevent(
            "UID:floating@example.com\r\nDTSTART:20261125T090000\r\nSUMMARY:Floating event\r\n",
        );
        let all_day = vevent(
            "UID:all-day@example.com\r\nDTSTART;VALUE=DATE:20261125\r\n\
             DTEND;VALUE=DATE:20261127\r\nSUMMARY:Offsite\r\n",
        );

        let events = parse_events(&format!("{utc}{zoned}{floating}{all_day}"));
        assert_eq!(events.len(), 4);

        assert_eq!(
            events[0].start,
            EventTime::DateTime {
                local: DateTime::new(2026, 11, 25, 16, 0, 0, 0).expect("datetime"),
                zone: EventZone::Utc,
            }
        );
        assert_eq!(
            events[0]
                .start
                .to_zoned()
                .expect("resolve UTC")
                .expect("instant")
                .timestamp()
                .as_second(),
            DateTime::new(2026, 11, 25, 16, 0, 0, 0)
                .expect("datetime")
                .to_zoned_datetime(jiff::tz::TimeZone::UTC)
                .expect("zoned")
                .timestamp()
                .as_second()
        );

        assert_eq!(
            events[1].start,
            EventTime::DateTime {
                local: DateTime::new(2026, 11, 25, 9, 0, 0, 0).expect("datetime"),
                zone: EventZone::Named("America/Costa_Rica".to_string()),
            }
        );
        assert_eq!(
            events[1]
                .start
                .to_zoned()
                .expect("resolve zone")
                .expect("instant")
                .timestamp()
                .as_second(),
            // 09:00 in Costa Rica (UTC-6) is 15:00 UTC.
            DateTime::new(2026, 11, 25, 15, 0, 0, 0)
                .expect("datetime")
                .to_zoned_datetime(jiff::tz::TimeZone::UTC)
                .expect("zoned")
                .timestamp()
                .as_second()
        );

        assert_eq!(
            events[2].start,
            EventTime::DateTime {
                local: DateTime::new(2026, 11, 25, 9, 0, 0, 0).expect("datetime"),
                zone: EventZone::Floating,
            }
        );
        assert!(events[2].start.to_zoned().expect("floating").is_none());

        assert_eq!(
            events[3].start,
            EventTime::Date(Date::new(2026, 11, 25).expect("date"))
        );
        assert_eq!(
            events[3].end,
            Some(EventEnd::Date(Date::new(2026, 11, 27).expect("date")))
        );
    }

    #[test]
    fn distinguishes_duration_and_absent_end() {
        let duration = vevent(
            "UID:duration@example.com\r\nDTSTART:20261125T090000Z\r\nDURATION:PT1H30M\r\n\
             SUMMARY:Workshop\r\n",
        );
        let open_ended =
            vevent("UID:open@example.com\r\nDTSTART;VALUE=DATE:20261125\r\nSUMMARY:Holiday\r\n");
        let events = parse_events(&format!("{duration}{open_ended}"));

        let Some(EventEnd::Duration(span)) = events[0].end else {
            panic!("expected duration end: {:?}", events[0].end);
        };
        assert_eq!((span.get_hours(), span.get_minutes()), (1, 30));
        assert_eq!(events[1].end, None);
    }

    #[test]
    fn occurrences_expand_weekly_series_without_skipped_or_moved_instances() {
        let master = vevent(
            "UID:algo@example.com\r\nDTSTART;TZID=Europe/Berlin:20261125T100000\r\n\
             DTEND;TZID=Europe/Berlin:20261125T113000\r\n\
             RRULE:FREQ=WEEKLY;BYDAY=WE;COUNT=4\r\n\
             EXDATE;TZID=Europe/Berlin:20261202T100000\r\nSUMMARY:Algorithms\r\n",
        );
        let moved = vevent(
            "UID:algo@example.com\r\nRECURRENCE-ID;TZID=Europe/Berlin:20261209T100000\r\n\
             DTSTART;TZID=Europe/Berlin:20261209T140000\r\nSUMMARY:Algorithms\r\n",
        );
        let plain = vevent("UID:once@example.com\r\nDTSTART:20261201T090000Z\r\nSUMMARY:Once\r\n");
        let input = calendar(&format!("{master}{moved}{plain}"));
        let file = CalendarFile::parse(&input).expect("parse calendar");

        let starts: Vec<String> = file
            .occurrences()
            .iter()
            .map(|occurrence| {
                assert_eq!(occurrence.uid, "algo@example.com");
                occurrence.start.to_string()
            })
            .collect();
        // 25 Nov, 16 Dec: 2 Dec is excluded and 9 Dec is the moved instance.
        assert_eq!(starts, ["2026-11-25T10:00:00", "2026-12-16T10:00:00"]);
    }

    #[test]
    fn an_endless_series_does_not_starve_another_in_the_same_file() {
        let endless = vevent(
            "UID:endless\r\nDTSTART:20261125T100000\r\nRRULE:FREQ=DAILY\r\nSUMMARY:Daily\r\n",
        );
        let short = vevent(
            "UID:short\r\nDTSTART:20261126T090000\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\n\
             SUMMARY:Three\r\n",
        );
        let file = CalendarFile::parse(&calendar(&format!("{endless}{short}"))).expect("parse");
        let occurrences = file.occurrences();
        assert_eq!(occurrences.iter().filter(|o| o.uid == "short").count(), 3);
        assert_eq!(
            occurrences.iter().filter(|o| o.uid == "endless").count(),
            OCCURRENCE_LIMIT
        );
    }

    #[test]
    fn exposes_recurrence_and_exception_metadata() {
        let master = vevent(
            "UID:weekly@example.com\r\nDTSTART;TZID=Europe/Berlin:20261125T100000\r\n\
             DTEND;TZID=Europe/Berlin:20261125T110000\r\nRRULE:FREQ=WEEKLY;BYDAY=WE\r\n\
             SUMMARY:Weekly sync\r\n",
        );
        let exception = vevent(
            "UID:weekly@example.com\r\n\
             RECURRENCE-ID;TZID=Europe/Berlin:20261202T100000\r\n\
             DTSTART;TZID=Europe/Berlin:20261202T120000\r\n\
             DTEND;TZID=Europe/Berlin:20261202T130000\r\nSUMMARY:Moved sync\r\n",
        );
        let events = parse_events(&format!("{master}{exception}"));

        assert!(events[0].recurring);
        assert!(events[0].recurrence_id.is_none());
        assert!(!events[1].recurring);
        assert_eq!(
            events[1].recurrence_id,
            Some(EventTime::DateTime {
                local: DateTime::new(2026, 12, 2, 10, 0, 0, 0).expect("datetime"),
                zone: EventZone::Named("Europe/Berlin".to_string()),
            })
        );
    }

    #[test]
    fn one_bad_event_does_not_hide_valid_siblings() {
        let bad = vevent("DTSTART:20261125T090000Z\r\nSUMMARY:No UID\r\n");
        let good = vevent("UID:good@example.com\r\nDTSTART:20261126T090000Z\r\nSUMMARY:Fine\r\n");
        let input = calendar(&format!("{bad}{good}"));
        let file = CalendarFile::parse(&input).expect("parse calendar");
        let mut events = file.events();

        let error = events.next().expect("bad event").expect_err("must fail");
        assert!(
            matches!(error, Error::Event { index, ref reason } if index == 0 && reason.contains("UID")),
            "{error:?}"
        );
        assert_eq!(
            events.next().expect("good event").expect("valid").uid,
            "good@example.com"
        );
    }

    #[test]
    fn unknown_zone_is_an_error_only_when_resolving() {
        let zoned = vevent(
            "UID:unknown@example.com\r\nDTSTART;TZID=Not/AZone:20261125T090000\r\n\
             SUMMARY:Custom tz\r\n",
        );
        let events = parse_events(&zoned);
        assert!(matches!(events[0].start.to_zoned(), Err(Error::Time(_))));
    }

    #[test]
    fn exposes_display_alarms_with_relative_and_absolute_triggers() {
        let body = vevent(
            "UID:alarm@example.com\r\nDTSTART:20261125T100000Z\r\nSUMMARY:Standup\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nDESCRIPTION:Join now\r\n\
             END:VALARM\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:PT5M\r\nEND:VALARM\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;VALUE=DATE-TIME:20261125T120000Z\r\nEND:VALARM\r\n",
        );
        let events = parse_events(&body);

        assert_eq!(
            events[0].alarms,
            [
                Alarm {
                    trigger: AlarmTrigger::Before(Duration::from_secs(15 * 60)),
                    description: Some("Join now".to_string()),
                },
                Alarm {
                    trigger: AlarmTrigger::After(Duration::from_secs(5 * 60)),
                    description: None,
                },
                Alarm {
                    trigger: AlarmTrigger::Absolute(EventTime::DateTime {
                        local: DateTime::new(2026, 11, 25, 12, 0, 0, 0).expect("datetime"),
                        zone: EventZone::Utc,
                    }),
                    description: None,
                },
            ]
        );
    }

    #[test]
    fn unsupported_alarms_are_skipped_without_hiding_the_event() {
        let body = vevent(
            "UID:alarms@example.com\r\nDTSTART:20261125T100000Z\r\nSUMMARY:Standup\r\n\
             BEGIN:VALARM\r\nACTION:EMAIL\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;RELATED=END:-PT15M\r\nEND:VALARM\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:not-a-date\r\nEND:VALARM\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT10M\r\nEND:VALARM\r\n",
        );
        let events = parse_events(&body);

        assert_eq!(events[0].summary, "Standup");
        assert_eq!(
            events[0].alarms,
            [Alarm {
                trigger: AlarmTrigger::Before(Duration::from_secs(10 * 60)),
                description: None,
            }]
        );
    }

    #[test]
    fn serialization_preserves_unmodelled_data_and_is_stable() {
        let input = calendar(
            "BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nBEGIN:STANDARD\r\n\
             DTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\n\
             END:STANDARD\r\nEND:VTIMEZONE\r\n\
             BEGIN:VEVENT\r\nUID:recurring@example.com\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART;TZID=Europe/Berlin:20261125T100000\r\n\
             DTEND;TZID=Europe/Berlin:20261125T110000\r\n\
             RRULE:FREQ=WEEKLY;BYDAY=WE\r\nEXDATE;TZID=Europe/Berlin:20261209T100000\r\n\
             X-SIC-TEST:keep-me\r\nSUMMARY:Weekly sync\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nDESCRIPTION:Reminder\r\n\
             END:VALARM\r\nEND:VEVENT\r\n",
        );
        let file = CalendarFile::parse(&input).expect("parse calendar");
        let written = file.to_ical();

        for marker in [
            "BEGIN:VTIMEZONE",
            "RRULE:FREQ=WEEKLY;BYDAY=WE",
            "EXDATE;TZID=Europe/Berlin:20261209T100000",
            "BEGIN:VALARM",
            "X-SIC-TEST:keep-me",
        ] {
            assert!(written.contains(marker), "missing {marker:?} in {written}");
        }
        let reparsed = CalendarFile::parse(&written).expect("reparse");
        assert_eq!(reparsed.to_ical(), written);
    }

    #[test]
    fn rejects_non_calendar_input() {
        assert!(matches!(
            CalendarFile::parse("BEGIN:VCARD\r\nVERSION:3.0\r\nEND:VCARD\r\n"),
            Err(Error::Parse(_))
        ));
        assert!(matches!(CalendarFile::parse(""), Err(Error::Parse(_))));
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

    fn escape_text(text: &str) -> String {
        text.replace('\\', "\\\\")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace(';', "\\;")
            .replace(',', "\\,")
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn summary_text_survives_escape_and_parse(chars in prop::collection::vec(text_char(), 0..40)) {
            let summary: String = chars.into_iter().collect();
            let input = calendar(&vevent(&format!(
                "UID:text@example.com\r\nDTSTART;VALUE=DATE:20261125\r\nSUMMARY:{}\r\n",
                escape_text(&summary)
            )));
            let file = CalendarFile::parse(&input).expect("parse calendar");
            let event = file.events().next().expect("event").expect("valid event");
            prop_assert_eq!(&event.summary, &summary);

            let rewritten = file.to_ical();
            let reparsed = CalendarFile::parse(&rewritten).expect("reparse");
            let event = reparsed.events().next().expect("event").expect("valid event");
            prop_assert_eq!(&event.summary, &summary);
        }
    }
}
