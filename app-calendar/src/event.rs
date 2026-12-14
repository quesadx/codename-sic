//! VEVENT creation and targeted editing.
//!
//! `EventFields` is the small shape the editor offers. A new event becomes a fresh
//! one-VEVENT calendar; an edit mutates the matching parsed component, so properties the
//! editor does not expose are preserved (D-0018).

use std::time::Duration;

use calcard::icalendar::{
    ICalendar, ICalendarAction, ICalendarComponent, ICalendarComponentType, ICalendarDuration,
    ICalendarEntry, ICalendarFrequency, ICalendarParameter, ICalendarParameterName,
    ICalendarProperty, ICalendarRecurrenceRule, ICalendarValue, ICalendarValueType,
};
use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp};

use crate::{
    CalendarEvent, CalendarFile, Error, EventEnd, EventTime, EventZone, LINK_PROPERTY, custom_text,
    date_partial, decode_link, encode_link, text, utc_partial,
};

const PRODID: &str = "-//ksic//calendar//EN";

/// The fields the event editor writes. No time means an all-day event. On update the date
/// and times are read on the viewer's clock (D-0055).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventFields {
    pub summary: String,
    pub date: Date,
    pub time: Option<Time>,
    /// End of a timed event, on the same day or, when not after the start, the next
    /// (overnight). `Some` sets it on create and replaces the stored end on update; `None`
    /// keeps whatever is stored ([`CalendarFile::clear_end`] drops it).
    pub end: Option<Time>,
    /// Vault-relative note or folder; empty means no link.
    pub link: Option<String>,
    /// Free-text categories written as one `CATEGORIES` entry.
    pub categories: Vec<String>,
    /// `LOCATION`; empty means none.
    pub location: Option<String>,
    /// `DESCRIPTION`, the form's Notes; empty means none.
    pub description: Option<String>,
}

/// The editor's repeat choices, each a plain `RRULE:FREQ=…`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Frequency {
    pub(crate) fn from_ical(freq: ICalendarFrequency) -> Option<Self> {
        match freq {
            ICalendarFrequency::Daily => Some(Self::Daily),
            ICalendarFrequency::Weekly => Some(Self::Weekly),
            ICalendarFrequency::Monthly => Some(Self::Monthly),
            ICalendarFrequency::Yearly => Some(Self::Yearly),
            _ => None,
        }
    }

    fn to_ical(self) -> ICalendarFrequency {
        match self {
            Self::Daily => ICalendarFrequency::Daily,
            Self::Weekly => ICalendarFrequency::Weekly,
            Self::Monthly => ICalendarFrequency::Monthly,
            Self::Yearly => ICalendarFrequency::Yearly,
        }
    }
}

impl CalendarFile {
    /// Replace the event's RRULE with a plain `FREQ`, or remove it. EXDATEs stay: they
    /// only ever remove occurrences, so a leftover one is harmless.
    pub fn set_repeat(&mut self, uid: &str, repeat: Option<Frequency>) -> Result<(), Error> {
        let event = self.event_mut(uid)?;
        event
            .entries
            .retain(|entry| entry.name != ICalendarProperty::Rrule);
        if let Some(repeat) = repeat {
            event
                .entries
                .push(ICalendarEntry::new(ICalendarProperty::Rrule).with_value(
                    ICalendarRecurrenceRule {
                        freq: repeat.to_ical(),
                        ..Default::default()
                    },
                ));
        }
        Ok(())
    }

    /// Replace every alarm of the event with one display alarm `before` its start, or
    /// none. Callers only call this when the user changed the reminder, so alarms set by
    /// other apps survive untouched edits.
    pub fn set_reminder(&mut self, uid: &str, before: Option<Duration>) -> Result<(), Error> {
        let index = self.event_index(uid)?;
        let alarms: Vec<u32> = self.inner.components[index]
            .component_ids
            .iter()
            .copied()
            .filter(|id| {
                self.inner
                    .components
                    .get(*id as usize)
                    .is_some_and(|child| child.component_type == ICalendarComponentType::VAlarm)
            })
            .collect();
        // The writer walks component_ids, so an unlinked alarm is no longer written.
        self.inner.components[index]
            .component_ids
            .retain(|id| !alarms.contains(id));
        if let Some(before) = before {
            let secs = before.as_secs();
            let mut alarm = ICalendarComponent::new(ICalendarComponentType::VAlarm);
            alarm.add_property(ICalendarProperty::Action, ICalendarAction::Display);
            alarm.add_property(
                ICalendarProperty::Trigger,
                ICalendarDuration {
                    neg: secs > 0,
                    days: u32::try_from(secs / 86_400).unwrap_or(u32::MAX),
                    hours: (secs % 86_400 / 3_600) as u32,
                    minutes: (secs % 3_600 / 60) as u32,
                    ..Default::default()
                },
            );
            // No DESCRIPTION: the notification title is the event's summary, and a
            // copy here would go stale the moment the event is renamed.
            let id = u32::try_from(self.inner.components.len())
                .map_err(|_| Error::InvalidEvent("too many components".into()))?;
            self.inner.components.push(alarm);
            self.inner.components[index].component_ids.push(id);
        }
        Ok(())
    }

    /// Drop the event's DTEND or DURATION, so it ends when it starts.
    pub fn clear_end(&mut self, uid: &str) -> Result<(), Error> {
        self.event_mut(uid)?.entries.retain(|entry| {
            !matches!(
                entry.name,
                ICalendarProperty::Dtend | ICalendarProperty::Duration
            )
        });
        Ok(())
    }

    fn event_index(&self, uid: &str) -> Result<usize, Error> {
        self.inner
            .components
            .iter()
            .position(|component| {
                component.component_type == ICalendarComponentType::VEvent
                    && text(component, ICalendarProperty::Uid) == Some(uid)
            })
            .ok_or_else(|| Error::EventNotFound(uid.to_string()))
    }

    fn event_mut(&mut self, uid: &str) -> Result<&mut ICalendarComponent, Error> {
        let index = self.event_index(uid)?;
        Ok(&mut self.inner.components[index])
    }

    /// Create a calendar holding one VEVENT. This is for new events only: there is no
    /// existing file whose unknown properties could be lost. The caller owns the UID.
    pub fn from_event(uid: &str, fields: &EventFields) -> Result<Self, Error> {
        if uid.trim().is_empty() {
            return Err(Error::InvalidEvent("missing UID".to_string()));
        }

        let mut root = ICalendarComponent::new(ICalendarComponentType::VCalendar);
        root.add_property(ICalendarProperty::Version, "2.0");
        root.add_property(ICalendarProperty::Prodid, PRODID);

        let mut event = ICalendarComponent::new(ICalendarComponentType::VEvent);
        event.add_uid(uid);
        event.add_dtstamp(utc_partial(Timestamp::now()));
        event.add_property(ICalendarProperty::Summary, fields.summary.as_str());
        set_start(&mut event, &start(fields, EventZone::Floating));
        if let (Some(end), Some(time)) = (fields.end, fields.time) {
            set_end(
                &mut event,
                &EventEnd::DateTime {
                    local: timed_end(fields.date, time, end),
                    zone: EventZone::Floating,
                },
            )?;
        }
        set_link(&mut event, fields.link.as_deref());
        set_categories(&mut event, &fields.categories);
        set_optional_text(
            &mut event,
            ICalendarProperty::Location,
            fields.location.as_deref(),
        );
        set_optional_text(
            &mut event,
            ICalendarProperty::Description,
            fields.description.as_deref(),
        );

        root.component_ids.push(1);
        Ok(Self {
            inner: ICalendar {
                components: vec![root, event],
            },
        })
    }

    /// Like [`from_event`](Self::from_event), repeating weekly on `days` until the end of
    /// `until` (forever when None). DTSTART moves to the first listed weekday on or after
    /// `fields.date`, so the series never starts on a day it does not occur.
    pub fn from_weekly_event(
        uid: &str,
        fields: &EventFields,
        days: &[Weekday],
        until: Option<Date>,
    ) -> Result<Self, Error> {
        if days.is_empty() {
            return Err(Error::InvalidEvent("no weekday to repeat on".to_string()));
        }
        let mut first = fields.clone();
        for ahead in 0..7 {
            let date = fields
                .date
                .checked_add(Span::new().days(ahead))
                .map_err(|error| Error::InvalidEvent(error.to_string()))?;
            if days.contains(&date.weekday()) {
                first.date = date;
                break;
            }
        }
        let by_day: Vec<&str> = days.iter().map(|day| weekday_code(*day)).collect();
        let mut rule = format!("FREQ=WEEKLY;BYDAY={}", by_day.join(","));
        // Floating DTSTART takes a floating UNTIL (RFC 5545); an all-day one a date.
        if let Some(until) = until {
            let stamp = until.strftime("%Y%m%d");
            if first.time.is_some() {
                rule.push_str(&format!(";UNTIL={stamp}T235959"));
            } else {
                rule.push_str(&format!(";UNTIL={stamp}"));
            }
        }
        let text = Self::from_event(uid, &first)?.to_ical().replacen(
            "END:VEVENT",
            &format!("RRULE:{rule}\r\nEND:VEVENT"),
            1,
        );
        Self::parse(&text)
    }

    /// Point every event link at `to` when it names `from` or something inside it (D-0052).
    /// Returns how many links changed; a trailing slash on a folder link is kept.
    pub fn retarget_links(&mut self, from: &str, to: &str) -> usize {
        let mut changed = 0;
        for component in &mut self.inner.components {
            if component.component_type != ICalendarComponentType::VEvent {
                continue;
            }
            let Some(link) = custom_text(component, LINK_PROPERTY).map(decode_link) else {
                continue;
            };
            let bare = link.trim_end_matches('/');
            if let Some(rest) = bare.strip_prefix(from)
                && (rest.is_empty() || rest.starts_with('/'))
            {
                let moved = format!("{to}{rest}{}", &link[bare.len()..]);
                set_link(component, Some(&moved));
                changed += 1;
            }
        }
        changed
    }

    /// Cancel one occurrence of a recurring event by appending an EXDATE; nothing else in
    /// the component changes. `start` must be a current occurrence (see
    /// [`occurrences`](Self::occurrences)), so a stale or repeated skip is an error.
    pub fn skip_occurrence(
        &mut self,
        uid: &str,
        start: jiff::civil::DateTime,
    ) -> Result<(), Error> {
        let index = self
            .inner
            .components
            .iter()
            .position(|component| {
                component.component_type == ICalendarComponentType::VEvent
                    && text(component, ICalendarProperty::Uid) == Some(uid)
            })
            .ok_or_else(|| Error::EventNotFound(uid.to_string()))?;
        if !self
            .occurrences()
            .iter()
            .any(|occurrence| occurrence.uid == uid && occurrence.start == start)
        {
            return Err(Error::InvalidEvent(format!("{start} is not an occurrence")));
        }
        let old = CalendarEvent::decode(&self.inner.components[index], &self.inner.components)
            .map_err(Error::InvalidEvent)?;
        // EXDATE must repeat DTSTART's value type and zone to match it.
        let exdate = match old.start {
            EventTime::Date(_) => EventTime::Date(start.date()),
            EventTime::DateTime { zone, .. } => EventTime::DateTime { local: start, zone },
        };
        self.inner.components[index]
            .entries
            .push(start_entry(ICalendarProperty::Exdate, &exdate));
        Ok(())
    }

    /// Replace the editor's fields on the VEVENT with `uid`.
    ///
    /// The fields' times are on `viewer`'s clock and are written back in the event's own
    /// zone, so an unchanged UTC or TZID time stays byte-identical (D-0055).
    /// DTEND shifts by the start delta; a DURATION follows the start by definition. A
    /// change between an all-day and a timed start drops DTEND and DURATION, because the
    /// old end no longer has a valid value type.
    pub fn update_event(
        &mut self,
        uid: &str,
        fields: &EventFields,
        viewer: &TimeZone,
    ) -> Result<(), Error> {
        let index = self
            .inner
            .components
            .iter()
            .position(|component| {
                component.component_type == ICalendarComponentType::VEvent
                    && text(component, ICalendarProperty::Uid) == Some(uid)
            })
            .ok_or_else(|| Error::EventNotFound(uid.to_string()))?;
        let old = CalendarEvent::decode(&self.inner.components[index], &self.inner.components)
            .map_err(Error::InvalidEvent)?;
        let zone = match &old.start {
            EventTime::DateTime { zone, .. } => zone.clone(),
            EventTime::Date(_) => EventZone::Floating,
        };
        // Where the viewer's clock repeats or skips an hour the round trip is not exact, so
        // a time the user left alone keeps the value written in the file.
        let stored = |old: Option<DateTime>, shown: DateTime| match old {
            Some(old) if zone.to_viewer(old, viewer) == shown => old,
            _ => zone.from_viewer(shown, viewer),
        };
        let old_start = match &old.start {
            EventTime::DateTime { local, .. } => Some(*local),
            EventTime::Date(_) => None,
        };
        let new_start = match fields.time {
            None => EventTime::Date(fields.date),
            Some(time) => EventTime::DateTime {
                local: stored(old_start, fields.date.to_datetime(time)),
                zone: zone.clone(),
            },
        };
        // Skipped days (EXDATE) move with the series. RDATEs and moved instances
        // (RECURRENCE-ID) would stay at the old time, so those series keep their start.
        let moved = old.start != new_start;
        if moved && has_recurrence_dates(&self.inner.components, uid) {
            return Err(Error::InvalidEvent(
                "This series has extra or moved occurrences, so its date and time cannot \
                 change here."
                    .to_owned(),
            ));
        }
        // A rule with BYDAY and the like keeps its days wherever DTSTART moves, so its
        // skipped days keep theirs too and only follow a change of time.
        let pinned = pins_days(&self.inner.components[index]);
        let exdate_shift = if moved {
            match (&old.start, &new_start) {
                (EventTime::Date(_), EventTime::Date(_)) if pinned => None,
                (EventTime::Date(old), EventTime::Date(new)) => Some(new.since(*old)),
                (
                    EventTime::DateTime { local: old, .. },
                    EventTime::DateTime { local: new, .. },
                ) if pinned => Some(new.time().since(old.time())),
                (
                    EventTime::DateTime { local: old, .. },
                    EventTime::DateTime { local: new, .. },
                ) => Some(new.since(*old)),
                // An EXDATE must keep DTSTART's value type, which this change flips.
                _ if has_property(&self.inner.components[index], ICalendarProperty::Exdate) => {
                    return Err(Error::InvalidEvent(
                        "A series with skipped days cannot switch between all-day and timed."
                            .to_owned(),
                    ));
                }
                _ => None,
            }
            .transpose()
            .map_err(|err| Error::InvalidEvent(format!("cannot shift skipped days: {err}")))?
        } else {
            None
        };
        let new_end = match (fields.end, fields.time) {
            (Some(end), Some(time)) => {
                let old_end = match &old.end {
                    Some(EventEnd::DateTime {
                        local,
                        zone: end_zone,
                    }) if *end_zone == zone => Some(*local),
                    _ => None,
                };
                EndUpdate::Set(EventEnd::DateTime {
                    local: stored(old_end, timed_end(fields.date, time, end)),
                    zone,
                })
            }
            _ => shifted_end(&old, &new_start)?,
        };
        let event = &mut self.inner.components[index];

        set_text(event, ICalendarProperty::Summary, &fields.summary);
        set_start(event, &new_start);
        if let Some(delta) = exdate_shift {
            shift_exdates(event, delta)?;
        }
        set_link(event, fields.link.as_deref());
        set_categories(event, &fields.categories);
        set_optional_text(
            event,
            ICalendarProperty::Location,
            fields.location.as_deref(),
        );
        set_optional_text(
            event,
            ICalendarProperty::Description,
            fields.description.as_deref(),
        );
        match new_end {
            EndUpdate::Keep => {}
            EndUpdate::Set(end) => set_end(event, &end)?,
            EndUpdate::Drop => {
                event.entries.retain(|entry| {
                    !matches!(
                        entry.name,
                        ICalendarProperty::Dtend | ICalendarProperty::Duration
                    )
                });
            }
        }
        event
            .entries
            .retain(|entry| entry.name != ICalendarProperty::Dtstamp);
        event.add_dtstamp(utc_partial(Timestamp::now()));
        if let Some(entry) = event
            .entries
            .iter_mut()
            .find(|entry| entry.name == ICalendarProperty::Sequence)
            && let Some(ICalendarValue::Integer(sequence)) = entry.values.first_mut()
        {
            *sequence += 1;
        }
        Ok(())
    }
}

/// RDATEs or moved instances on any VEVENT with this UID.
fn has_recurrence_dates(components: &[ICalendarComponent], uid: &str) -> bool {
    components.iter().any(|component| {
        component.component_type == ICalendarComponentType::VEvent
            && text(component, ICalendarProperty::Uid) == Some(uid)
            && (has_property(component, ICalendarProperty::Rdate)
                || has_property(component, ICalendarProperty::RecurrenceId))
    })
}

fn has_property(component: &ICalendarComponent, property: ICalendarProperty) -> bool {
    component.entries.iter().any(|entry| entry.name == property)
}

/// The RRULE fixes which days occur (BYDAY, BYMONTHDAY, ...), not DTSTART alone.
fn pins_days(component: &ICalendarComponent) -> bool {
    component
        .entries
        .iter()
        .filter(|entry| entry.name == ICalendarProperty::Rrule)
        .flat_map(|entry| &entry.values)
        .any(|value| {
            matches!(value, ICalendarValue::RecurrenceRule(rule)
                if !rule.byday.is_empty()
                    || !rule.bymonthday.is_empty()
                    || !rule.byyearday.is_empty()
                    || !rule.byweekno.is_empty()
                    || !rule.bymonth.is_empty()
                    || !rule.bysetpos.is_empty())
        })
}

/// Move every EXDATE by `delta`, so the skipped days follow a moved series.
fn shift_exdates(component: &mut ICalendarComponent, delta: Span) -> Result<(), Error> {
    let invalid = |err: String| Error::InvalidEvent(format!("cannot shift skipped days: {err}"));
    for entry in &mut component.entries {
        if entry.name != ICalendarProperty::Exdate {
            continue;
        }
        for value in &mut entry.values {
            let ICalendarValue::PartialDateTime(value) = value else {
                continue;
            };
            if value.hour.is_none() {
                let moved = crate::civil_date(value, "EXDATE")
                    .map_err(invalid)?
                    .checked_add(delta)
                    .map_err(|err| invalid(err.to_string()))?;
                **value = date_partial(moved);
                continue;
            }
            let moved = crate::civil_datetime(value, "EXDATE")
                .map_err(invalid)?
                .checked_add(delta)
                .map_err(|err| invalid(err.to_string()))?;
            // A UTC or TZID'd EXDATE keeps its own marker; only the wall time moves.
            value.year = Some(moved.year() as u16);
            value.month = Some(moved.month() as u8);
            value.day = Some(moved.day() as u8);
            value.hour = Some(moved.hour() as u8);
            value.minute = Some(moved.minute() as u8);
            value.second = Some(moved.second() as u8);
        }
    }
    Ok(())
}

/// The end on the start's day, or the next day's when it is not after the start.
fn timed_end(date: Date, start: Time, end: Time) -> jiff::civil::DateTime {
    let day = if end <= start {
        date.tomorrow().unwrap_or(date)
    } else {
        date
    };
    day.to_datetime(end)
}

fn start(fields: &EventFields, zone: EventZone) -> EventTime {
    match fields.time {
        None => EventTime::Date(fields.date),
        Some(time) => EventTime::DateTime {
            local: fields.date.to_datetime(time),
            zone,
        },
    }
}

enum EndUpdate {
    Keep,
    Set(EventEnd),
    Drop,
}

fn shifted_end(old: &CalendarEvent, start: &EventTime) -> Result<EndUpdate, Error> {
    let Some(end) = &old.end else {
        return Ok(EndUpdate::Keep);
    };
    let same_kind = matches!(
        (&old.start, start),
        (EventTime::Date(_), EventTime::Date(_))
            | (EventTime::DateTime { .. }, EventTime::DateTime { .. })
    );
    if !same_kind {
        return Ok(EndUpdate::Drop);
    }
    if matches!(end, EventEnd::Duration(_)) {
        return Ok(EndUpdate::Keep);
    }
    let delta = match (&old.start, start) {
        (EventTime::Date(old), EventTime::Date(new)) => new.since(*old),
        (EventTime::DateTime { local: old, .. }, EventTime::DateTime { local: new, .. }) => {
            new.since(*old)
        }
        _ => return Ok(EndUpdate::Drop),
    }
    .map_err(|err| Error::InvalidEvent(format!("cannot shift DTEND: {err}")))?;
    let shifted = match end {
        EventEnd::Date(date) => EventEnd::Date(
            date.checked_add(delta)
                .map_err(|err| Error::InvalidEvent(format!("cannot shift DTEND: {err}")))?,
        ),
        EventEnd::DateTime { local, zone } => EventEnd::DateTime {
            local: local
                .checked_add(delta)
                .map_err(|err| Error::InvalidEvent(format!("cannot shift DTEND: {err}")))?,
            zone: zone.clone(),
        },
        EventEnd::Duration(_) => return Ok(EndUpdate::Keep),
    };
    Ok(EndUpdate::Set(shifted))
}

fn set_text(component: &mut ICalendarComponent, property: ICalendarProperty, value: &str) {
    component.entries.retain(|entry| entry.name != property);
    component.add_property(property, value);
}

/// Set or remove a text property. An unchanged value stays where it is, keeping its
/// parameters and the property order other apps wrote.
fn set_optional_text(
    component: &mut ICalendarComponent,
    property: ICalendarProperty,
    value: Option<&str>,
) {
    let value = value.filter(|value| !value.is_empty());
    if text(component, property.clone()) == value {
        return;
    }
    component.entries.retain(|entry| entry.name != property);
    if let Some(value) = value {
        component.add_property(property, value);
    }
}

fn set_link(component: &mut ICalendarComponent, link: Option<&str>) {
    component
        .entries
        .retain(|entry| !entry.name.as_str().eq_ignore_ascii_case(LINK_PROPERTY));
    if let Some(link) = link.filter(|link| !link.is_empty()) {
        component.add_property(
            ICalendarProperty::Other(LINK_PROPERTY.to_owned()),
            encode_link(link),
        );
    }
}

fn set_categories(component: &mut ICalendarComponent, categories: &[String]) {
    component
        .entries
        .retain(|entry| entry.name != ICalendarProperty::Categories);
    if !categories.is_empty() {
        component.entries.push(
            ICalendarEntry::new(ICalendarProperty::Categories).with_values(
                categories
                    .iter()
                    .cloned()
                    .map(ICalendarValue::Text)
                    .collect(),
            ),
        );
    }
}

fn set_start(component: &mut ICalendarComponent, start: &EventTime) {
    component
        .entries
        .retain(|entry| entry.name != ICalendarProperty::Dtstart);
    component
        .entries
        .push(start_entry(ICalendarProperty::Dtstart, start));
}

fn set_end(component: &mut ICalendarComponent, end: &EventEnd) -> Result<(), Error> {
    // DTEND and DURATION are mutually exclusive, so setting one clears the other.
    component.entries.retain(|entry| {
        !matches!(
            entry.name,
            ICalendarProperty::Dtend | ICalendarProperty::Duration
        )
    });
    let entry = match end {
        EventEnd::Date(date) => date_entry(ICalendarProperty::Dtend, *date),
        EventEnd::DateTime { local, zone } => {
            datetime_entry(ICalendarProperty::Dtend, *local, zone)
        }
        EventEnd::Duration(_) => {
            return Err(Error::InvalidEvent("DTEND cannot be a duration".into()));
        }
    };
    component.entries.push(entry);
    Ok(())
}

fn start_entry(property: ICalendarProperty, start: &EventTime) -> ICalendarEntry {
    match start {
        EventTime::Date(date) => date_entry(property, *date),
        EventTime::DateTime { local, zone } => datetime_entry(property, *local, zone),
    }
}

fn date_entry(property: ICalendarProperty, date: Date) -> ICalendarEntry {
    ICalendarEntry::new(property)
        .with_param(ICalendarParameter::new(
            ICalendarParameterName::Value,
            ICalendarValueType::Date,
        ))
        .with_value(date_partial(date))
}

fn datetime_entry(
    property: ICalendarProperty,
    local: jiff::civil::DateTime,
    zone: &EventZone,
) -> ICalendarEntry {
    let mut partial = datetime_partial(local);
    if *zone == EventZone::Utc {
        partial.tz_hour = Some(0);
        partial.tz_minute = Some(0);
    }
    let mut entry = ICalendarEntry::new(property).with_value(partial);
    if let EventZone::Named(tzid) = zone {
        entry.add_param(ICalendarParameter::new(
            ICalendarParameterName::Tzid,
            calcard::icalendar::ICalendarParameterValue::Text(tzid.clone()),
        ));
    }
    entry
}

fn datetime_partial(local: jiff::civil::DateTime) -> calcard::common::PartialDateTime {
    calcard::common::PartialDateTime {
        year: Some(local.year() as u16),
        month: Some(local.month() as u8),
        day: Some(local.day() as u8),
        hour: Some(local.hour() as u8),
        minute: Some(local.minute() as u8),
        second: Some(local.second() as u8),
        ..calcard::common::PartialDateTime::default()
    }
}

fn weekday_code(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => "MO",
        Weekday::Tuesday => "TU",
        Weekday::Wednesday => "WE",
        Weekday::Thursday => "TH",
        Weekday::Friday => "FR",
        Weekday::Saturday => "SA",
        Weekday::Sunday => "SU",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::Span;
    use jiff::civil::{date, time};

    fn fields(summary: &str, date: Date, time: Option<Time>) -> EventFields {
        EventFields {
            summary: summary.to_string(),
            date,
            time,
            end: None,
            link: None,
            categories: Vec::new(),
            location: None,
            description: None,
        }
    }

    #[test]
    fn utc_times_edit_on_the_viewers_clock_and_survive_untouched() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:20261214T150000Z\r\nDTEND:20261214T160000Z\r\nSUMMARY:Call\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n";
        let viewer = TimeZone::get("America/Costa_Rica").expect("zone");
        let event = parse_event(input);
        let shown = event.start.to_viewer(&viewer);
        assert_eq!(shown.date(), date(2026, 12, 14));
        let EventTime::DateTime { local, .. } = shown else {
            panic!("timed");
        };
        assert_eq!(local.time(), time(9, 0, 0, 0));

        // The form shows 09:00-10:00; saving it untouched keeps the UTC values.
        let mut edited = fields("Call", date(2026, 12, 14), Some(time(9, 0, 0, 0)));
        edited.end = Some(time(10, 0, 0, 0));
        let mut file = CalendarFile::parse(input).expect("parse");
        file.update_event("one@example.com", &edited, &viewer)
            .expect("update");
        let written = file.to_ical();
        assert!(written.contains("DTSTART:20261214T150000Z"), "{written}");
        assert!(written.contains("DTEND:20261214T160000Z"), "{written}");

        // Moving it an hour later on the viewer's clock writes UTC 16:00.
        edited.time = Some(time(10, 0, 0, 0));
        edited.end = Some(time(11, 0, 0, 0));
        file.update_event("one@example.com", &edited, &viewer)
            .expect("move");
        let written = file.to_ical();
        assert!(written.contains("DTSTART:20261214T160000Z"), "{written}");
        assert!(written.contains("DTEND:20261214T170000Z"), "{written}");
    }

    #[test]
    fn location_and_notes_round_trip_and_clear() {
        let mut with = fields("Lab", date(2026, 12, 14), None);
        with.location = Some("Room 4; east wing".to_owned());
        with.description = Some("Bring the kit.\nAsk about grades.".to_owned());
        let mut file = CalendarFile::from_event("lab@example.com", &with).expect("create");
        let event = parse_event(&file.to_ical());
        assert_eq!(event.location.as_deref(), with.location.as_deref());
        assert_eq!(event.description.as_deref(), with.description.as_deref());

        file.update_event(
            "lab@example.com",
            &fields("Lab", date(2026, 12, 14), None),
            &TimeZone::UTC,
        )
        .expect("clear");
        let event = parse_event(&file.to_ical());
        assert_eq!(event.location, None);
        assert_eq!(event.description, None);
    }

    fn linked(mut fields: EventFields, link: &str) -> EventFields {
        fields.link = Some(link.to_owned());
        fields
    }

    fn categorized(mut fields: EventFields, categories: &[&str]) -> EventFields {
        fields.categories = categories.iter().map(|value| (*value).to_owned()).collect();
        fields
    }

    fn parse_event(text: &str) -> CalendarEvent {
        CalendarFile::parse(text)
            .expect("parse")
            .events()
            .next()
            .expect("event")
            .expect("valid")
    }

    #[test]
    fn retargeting_moves_exact_and_nested_links_only() {
        let event = |uid: &str, link: &str| {
            format!(
                "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\n\
                 DTSTART:20261125T100000\r\nX-SIC-LINK:{link}\r\nEND:VEVENT\r\n"
            )
        };
        let text = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\n{}{}{}{}END:VCALENDAR\r\n",
            event("a", "Uni/CS101/exam.md"),
            event("b", "Uni/CS101/"),
            event("c", "Uni/CS1010"),
            event("d", "Uni/CS101"),
        );
        let mut file = CalendarFile::parse(&text).expect("parse");
        assert_eq!(file.retarget_links("Uni/CS101", "Uni/Algorithms"), 3);
        let links: Vec<_> = file
            .events()
            .map(|event| event.expect("event").link.expect("link"))
            .collect();
        assert_eq!(
            links,
            [
                "Uni/Algorithms/exam.md",
                "Uni/Algorithms/",
                "Uni/CS1010",
                "Uni/Algorithms"
            ]
        );
    }

    #[test]
    fn a_weekly_event_starts_on_its_first_weekday_and_ends_at_until() {
        let fields = fields("Algorithms", date(2026, 12, 11), Some(time(10, 0, 0, 0)));
        let file = CalendarFile::from_weekly_event(
            "algo",
            &fields,
            &[Weekday::Monday, Weekday::Wednesday],
            Some(date(2026, 12, 23)),
        )
        .expect("weekly");

        let ical = file.to_ical();
        // calcard reorders the rule parts when it serializes.
        for part in ["FREQ=WEEKLY", "BYDAY=MO,WE", "UNTIL=20261223T235959"] {
            assert!(ical.contains(part), "{part} in {ical}");
        }
        let starts: Vec<String> = file
            .occurrences()
            .iter()
            .map(|o| o.start.to_string())
            .collect();
        // Friday the 11th moves to Monday the 14th; the 23rd is included.
        assert_eq!(
            starts,
            [
                "2026-12-14T10:00:00",
                "2026-12-16T10:00:00",
                "2026-12-21T10:00:00",
                "2026-12-23T10:00:00"
            ]
        );
    }

    #[test]
    fn creates_all_day_and_timed_events() {
        let all_day = CalendarFile::from_event(
            "all-day@example.com",
            &fields("Release", date(2026, 11, 25), None),
        )
        .expect("create all-day");
        let written = all_day.to_ical();
        assert!(written.contains("DTSTART;VALUE=DATE:20261125"), "{written}");
        assert_eq!(
            parse_event(&written).start,
            EventTime::Date(date(2026, 11, 25))
        );

        let timed = CalendarFile::from_event(
            "timed@example.com",
            &fields("Standup", date(2026, 11, 25), Some(time(9, 5, 0, 0))),
        )
        .expect("create timed");
        let written = timed.to_ical();
        assert!(written.contains("DTSTART:20261125T090500"), "{written}");
        assert_eq!(
            parse_event(&written).start,
            EventTime::DateTime {
                local: date(2026, 11, 25).to_datetime(time(9, 5, 0, 0)),
                zone: EventZone::Floating,
            }
        );
    }

    #[test]
    fn event_link_round_trips_and_clears() {
        let file = CalendarFile::from_event(
            "linked@example.com",
            &linked(
                fields("Lecture", date(2026, 11, 25), None),
                "Uni/2026-fall/CS101",
            ),
        )
        .expect("create");
        let written = file.to_ical();
        assert!(
            written.contains("X-SIC-LINK:Uni/2026-fall/CS101"),
            "{written}"
        );
        assert_eq!(
            parse_event(&written).link.as_deref(),
            Some("Uni/2026-fall/CS101")
        );

        let mut file = CalendarFile::parse(&written).expect("parse");
        file.update_event(
            "linked@example.com",
            &fields("Lecture", date(2026, 11, 25), None),
            &TimeZone::UTC,
        )
        .expect("clear");
        let written = file.to_ical();
        assert!(!written.contains("X-SIC-LINK"), "{written}");
        assert_eq!(parse_event(&written).link, None);
    }

    #[test]
    fn event_link_escapes_semicolons_and_keeps_foreign_properties() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nX-SIC-TEST:keep-me\r\nSUMMARY:Old\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");
        file.update_event(
            "one@example.com",
            &linked(
                fields("New", date(2026, 11, 25), None),
                "Uni/2026-fall/CS;101",
            ),
            &TimeZone::UTC,
        )
        .expect("update");
        let written = file.to_ical();
        assert!(written.contains("X-SIC-TEST:keep-me"), "{written}");
        assert!(
            written.contains("X-SIC-LINK:Uni/2026-fall/CS%3B101"),
            "{written}"
        );
        assert_eq!(
            parse_event(&written).link.as_deref(),
            Some("Uni/2026-fall/CS;101")
        );

        // `%3B` in a real path must survive the decode order: encode `%` first.
        file.update_event(
            "one@example.com",
            &linked(
                fields("New", date(2026, 11, 25), None),
                "Uni/2026-fall/CS%3B101",
            ),
            &TimeZone::UTC,
        )
        .expect("update with a percent path");
        let written = file.to_ical();
        assert!(
            written.contains("X-SIC-LINK:Uni/2026-fall/CS%253B101"),
            "{written}"
        );
        assert_eq!(
            parse_event(&written).link.as_deref(),
            Some("Uni/2026-fall/CS%3B101")
        );
    }

    #[test]
    fn event_categories_round_trip_and_clear() {
        let file = CalendarFile::from_event(
            "cats@example.com",
            &categorized(
                fields("Lecture", date(2026, 11, 25), None),
                &["CS101", "Lecture"],
            ),
        )
        .expect("create");
        let written = file.to_ical();
        assert!(written.contains("CATEGORIES:CS101,Lecture"), "{written}");
        assert_eq!(
            parse_event(&written).categories,
            ["CS101".to_owned(), "Lecture".to_owned()]
        );

        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nCATEGORIES:old\r\nX-SIC-TEST:keep-me\r\n\
             SUMMARY:Old\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");
        file.update_event(
            "one@example.com",
            &categorized(fields("New", date(2026, 11, 25), None), &["created"]),
            &TimeZone::UTC,
        )
        .expect("update");
        let written = file.to_ical();
        assert!(written.contains("CATEGORIES:created"), "{written}");
        assert!(!written.contains("CATEGORIES:old"), "{written}");
        assert!(written.contains("X-SIC-TEST:keep-me"), "{written}");

        file.update_event(
            "one@example.com",
            &fields("New", date(2026, 11, 25), None),
            &TimeZone::UTC,
        )
        .expect("clear");
        let written = file.to_ical();
        assert!(!written.contains("CATEGORIES"), "{written}");
    }

    #[test]
    fn update_preserves_unmodelled_data_and_shifts_the_end() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;TZID=Europe/Berlin:20261125T090000\r\n\
             DTEND;TZID=Europe/Berlin:20261125T100000\r\n\
             RRULE:FREQ=WEEKLY\r\nX-SIC-TEST:keep-me\r\nSUMMARY:Old\r\nSEQUENCE:2\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");

        file.update_event(
            "one@example.com",
            &fields("New", date(2026, 11, 26), Some(time(11, 30, 0, 0))),
            &TimeZone::get("Europe/Berlin").expect("zone"),
        )
        .expect("update");
        let written = file.to_ical();

        for marker in [
            "SUMMARY:New",
            "DTSTART;TZID=Europe/Berlin:20261126T113000",
            "DTEND;TZID=Europe/Berlin:20261126T123000",
            "RRULE:FREQ=WEEKLY",
            "X-SIC-TEST:keep-me",
            "SEQUENCE:3",
            "BEGIN:VALARM",
        ] {
            assert!(written.contains(marker), "missing {marker:?} in {written}");
        }
        assert!(!written.contains("SUMMARY:Old"));
        let event = parse_event(&written);
        assert_eq!(event.summary, "New");
        assert_eq!(
            event.end,
            Some(EventEnd::DateTime {
                local: date(2026, 11, 26).to_datetime(time(12, 30, 0, 0)),
                zone: EventZone::Named("Europe/Berlin".into()),
            })
        );
    }

    #[test]
    fn update_sets_the_end_over_a_stored_duration() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:20261125T090000\r\nDURATION:PT1H\r\nSUMMARY:Workshop\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");
        let mut edited = fields("Workshop", date(2026, 11, 25), Some(time(9, 0, 0, 0)));
        edited.end = Some(time(11, 0, 0, 0));

        file.update_event("one@example.com", &edited, &TimeZone::UTC)
            .expect("update");
        let written = file.to_ical();

        assert!(written.contains("DTEND:20261125T110000"), "{written}");
        assert!(!written.contains("DURATION"), "{written}");
    }

    #[test]
    fn an_end_before_the_start_lands_on_the_next_day() {
        let mut edited = fields("Night shift", date(2026, 11, 25), Some(time(22, 0, 0, 0)));
        edited.end = Some(time(1, 0, 0, 0));
        let file = CalendarFile::from_event("night@example.com", &edited).expect("create");
        let written = file.to_ical();
        assert!(written.contains("DTSTART:20261125T220000"), "{written}");
        assert!(written.contains("DTEND:20261126T010000"), "{written}");

        // Reopening the form shows the same overnight end, not an absent one.
        let event = file.events().next().expect("event").expect("decode");
        assert_eq!(
            event.end,
            Some(EventEnd::DateTime {
                local: jiff::civil::datetime(2026, 11, 26, 1, 0, 0, 0),
                zone: EventZone::Floating,
            })
        );
    }

    #[test]
    fn only_a_bare_frequency_names_a_repeat_choice() {
        use crate::{CalendarFile, Frequency};
        for (rule, repeat) in [
            ("FREQ=WEEKLY", Some(Frequency::Weekly)),
            ("FREQ=WEEKLY;BYDAY=MO,WE;UNTIL=20270530T235959", None),
            ("FREQ=DAILY;INTERVAL=2", None),
            ("FREQ=HOURLY", None),
        ] {
            let input = format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
                 DTSTART:20261125T100000\r\nRRULE:{rule}\r\nSUMMARY:Series\r\n\
                 END:VEVENT\r\nEND:VCALENDAR\r\n"
            );
            let file = CalendarFile::parse(&input).expect("parse");
            let event = file.events().next().expect("event").expect("decode");
            assert_eq!(event.repeat, repeat, "{rule}");
        }
    }

    #[test]
    fn switching_between_all_day_and_timed_drops_the_old_end() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nDTEND;VALUE=DATE:20261127\r\n\
             SUMMARY:Offsite\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");

        file.update_event(
            "one@example.com",
            &fields("Offsite", date(2026, 11, 26), Some(time(9, 0, 0, 0))),
            &TimeZone::UTC,
        )
        .expect("update");
        let written = file.to_ical();

        assert!(written.contains("DTSTART:20261126T090000"), "{written}");
        assert!(!written.contains("DTEND"), "{written}");
        assert_eq!(parse_event(&written).end, None);
    }

    #[test]
    fn keeps_a_duration_event_open_ended_by_the_duration() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:20261125T090000Z\r\nDURATION:PT1H\r\nSUMMARY:Workshop\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");

        file.update_event(
            "one@example.com",
            &fields("Workshop", date(2026, 11, 26), Some(time(10, 0, 0, 0))),
            &TimeZone::UTC,
        )
        .expect("update");
        let written = file.to_ical();

        assert!(written.contains("DTSTART:20261126T100000Z"), "{written}");
        assert!(written.contains("DURATION:PT1H"), "{written}");
        assert_eq!(
            parse_event(&written).end,
            Some(EventEnd::Duration(Span::new().hours(1)))
        );
    }

    #[test]
    fn switching_to_all_day_drops_a_timed_duration_end() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:20261125T090000Z\r\nDURATION:PT1H\r\nSUMMARY:Workshop\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");

        file.update_event(
            "one@example.com",
            &fields("Workshop", date(2026, 11, 26), None),
            &TimeZone::UTC,
        )
        .expect("update");
        let written = file.to_ical();

        assert!(written.contains("DTSTART;VALUE=DATE:20261126"), "{written}");
        assert!(!written.contains("DURATION"), "{written}");
        assert_eq!(parse_event(&written).end, None);
    }

    #[test]
    fn moving_a_recurring_event_with_exceptions_is_refused() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nRRULE:FREQ=WEEKLY\r\n\
             EXDATE;VALUE=DATE:20261209\r\nSUMMARY:Old\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");

        file.update_event(
            "one@example.com",
            &fields("New", date(2026, 11, 25), None),
            &TimeZone::UTC,
        )
        .expect("summary-only edit");
        assert!(file.to_ical().contains("EXDATE;VALUE=DATE:20261209"));

        // A moved series takes its skipped days with it.
        file.update_event(
            "one@example.com",
            &fields("New", date(2026, 11, 26), None),
            &TimeZone::UTC,
        )
        .expect("moving a series with one skipped day");
        assert!(file.to_ical().contains("EXDATE;VALUE=DATE:20261210"));
    }

    #[test]
    fn a_weekday_series_keeps_its_skipped_days_on_their_weekday() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:lab\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART:20261214T100000\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\n\
             EXDATE:20261216T100000\r\nSUMMARY:Lab\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");
        // Monday 10:00 to Tuesday 11:00: Wednesday stays skipped, at the new hour.
        file.update_event(
            "lab",
            &fields(
                "Lab",
                date(2026, 12, 15),
                Some(Time::new(11, 0, 0, 0).expect("time")),
            ),
            &TimeZone::UTC,
        )
        .expect("move");
        let text = file.to_ical();
        assert!(text.contains("EXDATE:20261216T110000"), "{text}");
        assert!(
            !file
                .occurrences()
                .iter()
                .any(|o| o.start.date() == date(2026, 12, 16)),
            "{text}"
        );
    }

    #[test]
    fn a_series_with_a_moved_instance_still_refuses_to_move() {
        let input = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:Old\r\n\
             END:VEVENT\r\n\
             BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
             RECURRENCE-ID;VALUE=DATE:20261202\r\nDTSTART;VALUE=DATE:20261203\r\n\
             SUMMARY:Moved\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let mut file = CalendarFile::parse(input).expect("parse");
        file.update_event(
            "one@example.com",
            &fields("New", date(2026, 11, 25), None),
            &TimeZone::UTC,
        )
        .expect("summary-only edit");
        let error = file
            .update_event(
                "one@example.com",
                &fields("New", date(2026, 11, 26), None),
                &TimeZone::UTC,
            )
            .expect_err("moving a series with a moved instance");
        assert!(error.to_string().contains("moved occurrences"), "{error}");
        assert!(file.to_ical().contains("DTSTART;VALUE=DATE:20261125"));
    }

    #[test]
    fn skipping_one_occurrence_writes_one_exdate_and_nothing_else() {
        use jiff::civil::datetime;
        for dtstart in [
            "DTSTART;TZID=Europe/Berlin:20261125T100000",
            "DTSTART:20261125T100000Z",
            "DTSTART;VALUE=DATE:20261125",
        ] {
            let input = format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 BEGIN:VEVENT\r\nUID:one@example.com\r\nDTSTAMP:20260101T000000Z\r\n\
                 {dtstart}\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\nSUMMARY:Lecture\r\nEND:VEVENT\r\n\
                 END:VCALENDAR\r\n"
            );
            let mut file = CalendarFile::parse(&input).expect("parse");
            let before = file.to_ical();
            let skipped = if dtstart.contains("DATE") {
                datetime(2026, 12, 2, 0, 0, 0, 0)
            } else {
                datetime(2026, 12, 2, 10, 0, 0, 0)
            };
            file.skip_occurrence("one@example.com", skipped)
                .expect("skip");

            let after = file.to_ical();
            assert_eq!(after.matches("EXDATE").count(), 1, "{after}");
            assert_eq!(
                after.replace("EXDATE", "X").lines().count(),
                before.lines().count() + 1
            );
            assert!(
                !file.occurrences().iter().any(|o| o.start == skipped),
                "{after}"
            );
            assert_eq!(file.occurrences().len(), 3, "{after}");
            // a repeated skip names a date that is no longer an occurrence
            assert!(file.skip_occurrence("one@example.com", skipped).is_err());
        }
    }

    #[test]
    fn unknown_and_empty_uids_are_errors() {
        let mut file =
            CalendarFile::from_event("one@example.com", &fields("One", date(2026, 11, 25), None))
                .expect("create");
        assert!(matches!(
            file.update_event(
                "other@example.com",
                &fields("Other", date(2026, 11, 25), None), &TimeZone::UTC),
            Err(Error::EventNotFound(uid)) if uid == "other@example.com"
        ));
        assert!(matches!(
            CalendarFile::from_event(" ", &fields("One", date(2026, 11, 25), None)),
            Err(Error::InvalidEvent(_))
        ));
    }

    #[test]
    fn repeat_reminder_and_end_round_trip_and_clear() {
        use crate::AlarmTrigger;
        let uid = "one@example.com";
        let mut start = fields("Lab", date(2026, 11, 25), Some(time(9, 0, 0, 0)));
        start.end = Some(time(10, 0, 0, 0));
        let mut file = CalendarFile::from_event(uid, &start).expect("create");
        file.set_repeat(uid, Some(Frequency::Weekly))
            .expect("repeat");
        file.set_reminder(uid, Some(Duration::from_secs(90 * 60)))
            .expect("reminder");
        let text = file.to_ical();
        assert!(text.contains("RRULE:FREQ=WEEKLY"), "{text}");
        assert!(text.contains("TRIGGER:-PT1H30M"), "{text}");
        let event = parse_event(&text);
        assert_eq!(event.repeat, Some(Frequency::Weekly));
        assert_eq!(
            event.alarms[0].trigger,
            AlarmTrigger::Before(Duration::from_secs(90 * 60))
        );
        assert_eq!(event.alarms.len(), 1);

        // Replacing keeps one alarm; a day and at-start are written as such.
        let mut file = CalendarFile::parse(&text).expect("parse");
        file.set_reminder(uid, Some(Duration::from_secs(86_400)))
            .expect("day");
        assert!(
            file.to_ical().contains("TRIGGER:-P1D"),
            "{}",
            file.to_ical()
        );
        file.set_reminder(uid, Some(Duration::ZERO)).expect("start");
        let event = parse_event(&file.to_ical());
        assert_eq!(event.alarms.len(), 1, "{}", file.to_ical());
        assert!(matches!(
            event.alarms[0].trigger,
            AlarmTrigger::After(zero) | AlarmTrigger::Before(zero) if zero.is_zero()
        ));

        file.set_repeat(uid, None).expect("stop");
        file.set_reminder(uid, None).expect("none");
        file.clear_end(uid).expect("end");
        let text = file.to_ical();
        let event = parse_event(&text);
        assert!(!event.recurring && event.repeat.is_none(), "{text}");
        assert!(
            event.alarms.is_empty() && !text.contains("VALARM"),
            "{text}"
        );
        assert!(event.end.is_none() && !text.contains("DTEND"), "{text}");
        assert!(file.set_repeat("other@example.com", None).is_err());
    }
}
