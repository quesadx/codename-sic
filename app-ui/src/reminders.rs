//! Desktop reminders while ksic runs.
//!
//! The vdir files stay the source of truth: a background thread re-reads
//! `<vault>/calendar` every 30 s and turns `VALARM` entries into desktop notifications.
//! A reminder is delivered only if it came due in the last minute, so starting the app
//! never replays old alarms. Recurring events fire per occurrence; all-day relative alarms
//! and end-relative alarms are not expanded yet (D-0023).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use app_calendar::{
    Alarm, AlarmTrigger, CalendarEvent, CalendarStore, EventStatus, EventTime, EventZone,
    StoreError,
};
use jiff::{Timestamp, tz::TimeZone};

use crate::calendar_view::CALENDAR_DIR;

const POLL: Duration = Duration::from_secs(30);
/// Up to this late still fires; anything older was missed while the app was not polling.
const LATE: Duration = Duration::from_secs(60);
/// How long a delivered key is remembered for dedupe.
const MEMORY: i64 = 3_600;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DueReminder {
    /// Dedupe key: resource, UID and due second.
    pub key: String,
    pub summary: String,
    pub body: String,
}

/// The vault the reminder loop reads; a vault switch updates it in place.
static VAULT: Mutex<Option<PathBuf>> = Mutex::new(None);
static POLLER: OnceLock<()> = OnceLock::new();

/// Start the reminder loop for a vault, or move it when the vault changes.
/// The thread exits with the process.
pub(crate) fn set_vault(vault: Option<PathBuf>) {
    let has_vault = vault.is_some();
    let mut current = VAULT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *current = vault;
    drop(current);
    if !has_vault {
        return;
    }
    POLLER.get_or_init(|| {
        let spawned = std::thread::Builder::new()
            .name("ksic-reminders".to_string())
            .spawn(|| {
                let mut scheduler = Scheduler::default();
                loop {
                    let now = Timestamp::now();
                    let root = VAULT
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .clone();
                    if let Some(root) = root {
                        for reminder in scheduler.due(&root.join(CALENDAR_DIR), now) {
                            match notify(&reminder) {
                                Ok(()) => scheduler.mark(reminder.key, now),
                                Err(error) => {
                                    tracing::warn!(%error, summary = %reminder.summary, "reminder notification failed");
                                }
                            }
                        }
                    }
                    std::thread::sleep(POLL);
                }
            });
        if let Err(error) = spawned {
            tracing::error!(%error, "could not start the reminder thread");
        }
    });
}

#[derive(Default)]
struct Scheduler {
    /// Key to when it was last delivered.
    fired: HashMap<String, Timestamp>,
}

impl Scheduler {
    fn due(&mut self, root: &Path, now: Timestamp) -> Vec<DueReminder> {
        self.fired
            .retain(|_, due| now.as_second() - due.as_second() <= MEMORY);
        let mut seen = HashSet::new();
        scan(root, now)
            .into_iter()
            .filter(|reminder| {
                !self.fired.contains_key(&reminder.key) && seen.insert(reminder.key.clone())
            })
            .collect()
    }

    fn mark(&mut self, key: String, now: Timestamp) {
        self.fired.insert(key, now);
    }
}

/// Every alarm due within the late window, sorted by summary.
fn scan(root: &Path, now: Timestamp) -> Vec<DueReminder> {
    let store = match CalendarStore::open(root) {
        Ok(store) => store,
        Err(StoreError::FolderNotFound(_)) => return Vec::new(),
        Err(error) => {
            tracing::warn!(%error, "could not open the calendar for reminders");
            return Vec::new();
        }
    };
    let names = match store.list_calendars() {
        Ok(names) => names,
        Err(error) => {
            tracing::warn!(%error, "could not list calendars for reminders");
            return Vec::new();
        }
    };
    let mut due = Vec::new();
    for name in names {
        let stored = match store.read_calendar(&name) {
            Ok(stored) => stored,
            Err(error) => {
                tracing::warn!(%error, resource = %name, "could not read a calendar for reminders");
                continue;
            }
        };
        let occurrences = stored.calendar.occurrences();
        for event in stored.calendar.events() {
            let Ok(event) = event else {
                tracing::warn!(resource = %name, "skipping a malformed event for reminders");
                continue;
            };
            if !event.recurring {
                collect(&name, &event, &event.start, now, &mut due);
                continue;
            }
            // Each expanded occurrence keeps the stored start's kind and zone.
            for occurrence in occurrences.iter().filter(|o| o.uid == event.uid) {
                let start = match &event.start {
                    EventTime::Date(_) => EventTime::Date(occurrence.start.date()),
                    EventTime::DateTime { zone, .. } => EventTime::DateTime {
                        local: occurrence.start,
                        zone: zone.clone(),
                    },
                };
                collect(&name, &event, &start, now, &mut due);
            }
        }
    }
    due.sort_by(|a, b| a.summary.cmp(&b.summary).then_with(|| a.key.cmp(&b.key)));
    due
}

/// Alarms of one occurrence (`start`; the stored start for a plain event). A relative
/// alarm's deadline differs per occurrence, so the key's deadline already separates them.
fn collect(
    name: &str,
    event: &CalendarEvent,
    occurrence: &EventTime,
    now: Timestamp,
    due: &mut Vec<DueReminder>,
) {
    if event.status == Some(EventStatus::Cancelled) {
        return;
    }
    let start = instant(occurrence);
    for alarm in &event.alarms {
        let Some(deadline) = deadline(alarm, start) else {
            continue;
        };
        if now < deadline || now.as_second() - deadline.as_second() > LATE.as_secs() as i64 {
            continue;
        }
        due.push(DueReminder {
            key: format!("{name}|{}|{}", event.uid, deadline.as_second()),
            summary: if event.summary.trim().is_empty() {
                "(untitled event)".to_string()
            } else {
                event.summary.clone()
            },
            body: alarm
                .description
                .clone()
                .unwrap_or_else(|| format!("Starts at {}", start_label(occurrence))),
        });
    }
}

fn deadline(alarm: &Alarm, start: Option<Timestamp>) -> Option<Timestamp> {
    match &alarm.trigger {
        AlarmTrigger::Before(offset) => start?.checked_sub(*offset).ok(),
        AlarmTrigger::After(offset) => start?.checked_add(*offset).ok(),
        AlarmTrigger::Absolute(time) => instant(time),
    }
}

/// Resolve an event start; all-day dates and unknown zones have no instant.
fn instant(time: &EventTime) -> Option<Timestamp> {
    let zoned = match time {
        EventTime::Date(_) => return None,
        EventTime::DateTime { local, zone } => match zone {
            EventZone::Floating => local.to_zoned_datetime(TimeZone::system()).ok()?,
            EventZone::Utc | EventZone::Named(_) => match time.to_zoned() {
                Ok(zoned) => zoned?,
                Err(error) => {
                    tracing::warn!(%error, "skipping a reminder with an unknown time zone");
                    return None;
                }
            },
        },
    };
    Some(zoned.timestamp())
}

/// The start on the viewer's clock, as the grid shows it (D-0055).
fn start_label(time: &EventTime) -> String {
    match time.to_viewer(&TimeZone::system()) {
        EventTime::Date(date) => date.strftime("%-d %b").to_string(),
        EventTime::DateTime { local, .. } => local.strftime("%H:%M").to_string(),
    }
}

#[cfg(not(target_family = "wasm"))]
fn notify(reminder: &DueReminder) -> Result<(), notify_rust::error::Error> {
    notify_rust::Notification::new()
        .appname("ksic")
        .summary(&reminder.summary)
        .body(&reminder.body)
        .show()?;
    Ok(())
}

// shortcut: no reminder pop-ups on web, use the browser Notification API when asked for.
#[cfg(target_family = "wasm")]
fn notify(_reminder: &DueReminder) -> Result<(), std::convert::Infallible> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::fs;

    #[test]
    fn the_start_in_a_reminder_is_on_the_viewers_clock() {
        let utc = EventTime::DateTime {
            local: jiff::civil::datetime(2026, 12, 14, 15, 0, 0, 0),
            zone: EventZone::Utc,
        };
        let expected = jiff::civil::datetime(2026, 12, 14, 15, 0, 0, 0)
            .to_zoned_datetime(TimeZone::UTC)
            .expect("utc")
            .with_time_zone(TimeZone::system())
            .strftime("%H:%M")
            .to_string();
        assert_eq!(start_label(&utc), expected);
    }

    fn write_event(root: &Path, name: &str, event: &str) {
        fs::create_dir_all(root).expect("calendar dir");
        fs::write(
            root.join(name),
            format!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
                 {event}END:VCALENDAR\r\n"
            ),
        )
        .expect("calendar file");
    }

    fn timed(uid: &str, start: &str, extra: &str) -> String {
        format!(
            "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART:{start}\r\nSUMMARY:{uid}\r\n{extra}END:VEVENT\r\n"
        )
    }

    fn display(trigger: &str, description: &str) -> String {
        format!(
            "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:{trigger}\r\n\
             DESCRIPTION:{description}\r\nEND:VALARM\r\n"
        )
    }

    fn at(value: &str) -> Timestamp {
        value.parse().expect("timestamp")
    }

    #[test]
    fn fires_inside_the_late_window_only() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_event(
            &root,
            "one.ics",
            &timed("Standup", "20261125T100000Z", &display("-PT15M", "Join")),
        );

        let due = scan(&root, at("2026-11-25T09:45:00Z"));
        assert_eq!(due.len(), 1);
        assert_eq!(due[0].summary, "Standup");
        assert_eq!(due[0].body, "Join");
        assert_eq!(due[0].key, "one.ics|Standup|1795599900");

        assert!(scan(&root, at("2026-11-25T09:44:59Z")).is_empty());
        assert_eq!(scan(&root, at("2026-11-25T09:46:00Z")).len(), 1);
        assert!(scan(&root, at("2026-11-25T09:46:01Z")).is_empty());
    }

    #[test]
    fn delivered_reminders_are_not_repeated() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_event(
            &root,
            "one.ics",
            &timed(
                "Standup",
                "20261125T100000Z",
                &format!(
                    "{}{}",
                    display("-PT15M", "Join"),
                    display("-PT15M", "Join again")
                ),
            ),
        );
        let now = at("2026-11-25T09:45:10Z");
        let mut scheduler = Scheduler::default();

        let due = scheduler.due(&root, now);
        assert_eq!(due.len(), 1);
        scheduler.mark(due[0].key.clone(), now);

        assert!(scheduler.due(&root, at("2026-11-25T09:45:40Z")).is_empty());
    }

    #[test]
    fn absolute_triggers_fire_and_unsupported_events_are_skipped() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        let all_day = format!(
            "BEGIN:VEVENT\r\nUID:AllDay\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nSUMMARY:AllDay\r\n\
             {}\
             END:VEVENT\r\n",
            display("-PT15M", "All day")
        );
        let cancelled = timed(
            "Cancelled",
            "20261125T100000Z",
            &format!("STATUS:CANCELLED\r\n{}", display("-PT15M", "Cancelled")),
        );
        let absolute = "BEGIN:VEVENT\r\nUID:Absolute\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART:20261125T100000Z\r\nSUMMARY:Absolute\r\n\
             BEGIN:VALARM\r\nACTION:DISPLAY\r\n\
             TRIGGER;VALUE=DATE-TIME:20261125T093000Z\r\n\
             DESCRIPTION:Absolute alarm\r\nEND:VALARM\r\nEND:VEVENT\r\n";
        write_event(&root, "all.ics", &format!("{all_day}{cancelled}{absolute}"));

        let due = scan(&root, at("2026-11-25T09:30:00Z"));

        assert_eq!(due.len(), 1);
        assert_eq!(due[0].summary, "Absolute");
        assert_eq!(due[0].body, "Absolute alarm");
        assert_eq!(due[0].key, "all.ics|Absolute|1795599000");
    }

    #[test]
    fn a_weekly_event_fires_each_week_once_and_not_for_a_skipped_one() {
        let temp = tempfile::tempdir().expect("temp");
        let root = temp.path().join("calendar");
        write_event(
            &root,
            "weekly.ics",
            &timed(
                "Lecture",
                "20261125T100000Z",
                &format!(
                    "RRULE:FREQ=WEEKLY;COUNT=4\r\nEXDATE:20261209T100000Z\r\n{}",
                    display("-PT15M", "Lecture soon")
                ),
            ),
        );
        let mut scheduler = Scheduler::default();

        // week 1, then week 2 an hour of polling later: each fires once
        for (now, fires) in [
            ("2026-11-25T09:45:10Z", true),
            ("2026-11-25T09:45:40Z", false),
            ("2026-12-02T09:45:10Z", true),
            ("2026-12-02T09:45:40Z", false),
            // the skipped week is silent; the one after fires again
            ("2026-12-09T09:45:10Z", false),
            ("2026-12-16T09:45:10Z", true),
        ] {
            let now = at(now);
            let due = scheduler.due(&root, now);
            assert_eq!(!due.is_empty(), fires, "{now}");
            for reminder in due {
                scheduler.mark(reminder.key, now);
            }
        }
    }

    #[test]
    fn missing_folder_and_malformed_resources_are_empty() {
        let temp = tempfile::tempdir().expect("temp");

        assert!(scan(&temp.path().join("calendar"), at("2026-11-25T09:45:00Z")).is_empty());

        let root = temp.path().join("calendar");
        fs::create_dir_all(&root).expect("calendar dir");
        fs::write(root.join("bad.ics"), "not a calendar").expect("bad file");
        assert!(scan(&root, at("2026-11-25T09:45:00Z")).is_empty());
    }
}
