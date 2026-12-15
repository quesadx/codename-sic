//! ICS import and export between one calendar file and a vdir collection.
//!
//! Import splits a multi-component calendar into one resource per `(type, UID)` group,
//! keeping recurrence exceptions together. Export merges the readable resources into one
//! calendar. Both directions clone parsed components, so unknown properties and nested
//! alarms survive (D-0018). Nothing is ever overwritten.

use app_core::fs;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use calcard::icalendar::{
    ICalendar, ICalendarComponent, ICalendarComponentType, ICalendarProperty,
};

use crate::store::atomic_create;
use crate::{CalendarFile, CalendarStore, Error, StoreError, text};

const PRODID: &str = "-//ksic//calendar//EN";

/// Result of importing one calendar file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Resources created.
    pub resources: usize,
    /// VEVENT/VTODO components written across those resources.
    pub components: usize,
    /// How many of `components` are VTODOs, which no view shows yet.
    pub todos: usize,
    /// UIDs or components that were not imported, one line each.
    pub skipped: Vec<String>,
    /// Resources that could not be read or written; the import kept going.
    pub warnings: Vec<String>,
}

/// Result of exporting the collection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportReport {
    /// VEVENT/VTODO components written.
    pub components: usize,
    /// Unreadable resources that were left out.
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum TransferError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error(transparent)]
    Parse(#[from] Error),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("export file already exists: {0}")]
    Exists(PathBuf),
    #[error("export file must not be inside the calendar folder: {0}")]
    InsideCalendar(PathBuf),
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

/// Import one `.ics` file into the collection.
///
/// A UID already present in the collection is skipped rather than overwritten. Groups
/// that cannot be written are reported and the rest still import.
pub fn import_file(store: &CalendarStore, path: &Path) -> Result<ImportReport, TransferError> {
    let text = fs::read_to_string(path).map_err(|source| TransferError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    import_text(store, &text)
}

/// Import iCalendar text. Kept separate from file I/O so tests and callers can pass a
/// buffer.
pub fn import_text(store: &CalendarStore, input: &str) -> Result<ImportReport, TransferError> {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let source = CalendarFile::parse(input)?;
    let names = store.list_calendars()?;
    let mut report = ImportReport::default();
    let mut used_names = names.iter().cloned().collect::<HashSet<_>>();
    let mut existing = HashSet::new();
    for name in &names {
        match store.read_calendar(name) {
            Ok(stored) => add_uids(&stored.calendar, &mut existing),
            Err(error) => report.warnings.push(format!("{name}: {error}")),
        }
    }

    let top_level = top_level_ids(&source);
    let timezones = top_level
        .iter()
        .copied()
        .filter(|id| {
            component(&source, *id)
                .is_some_and(|c| c.component_type == ICalendarComponentType::VTimezone)
        })
        .collect::<Vec<_>>();

    // Group by type and UID so a recurrence master and its exceptions stay together.
    let mut groups: Vec<(String, Vec<u32>)> = Vec::new();
    let mut indices: HashMap<String, usize> = HashMap::new();
    for id in top_level {
        let Some(component) = component(&source, id) else {
            continue;
        };
        if !matches!(
            component.component_type,
            ICalendarComponentType::VEvent | ICalendarComponentType::VTodo
        ) {
            continue;
        }
        let Some(uid) = text(component, ICalendarProperty::Uid).filter(|uid| !uid.is_empty())
        else {
            report
                .skipped
                .push(format!("{} without UID", component.component_type.as_str()));
            continue;
        };
        let key = format!("{}:{uid}", component.component_type.as_str());
        if let Some(&group) = indices.get(&key) {
            groups[group].1.push(id);
        } else {
            indices.insert(key, groups.len());
            groups.push((uid.to_string(), vec![id]));
        }
    }

    for (uid, ids) in groups {
        if existing.contains(&uid) {
            report.skipped.push(format!("{uid}: already in calendar"));
            continue;
        }
        let name = resource_name(&uid, &mut used_names);
        let calendar = split_calendar(&source.inner, &timezones, &ids);
        match store.create_calendar(&name, &calendar) {
            Ok(_) => {
                report.resources += 1;
                report.components += ids.len();
                report.todos += ids
                    .iter()
                    .filter(|id| {
                        component(&source, **id)
                            .is_some_and(|c| c.component_type == ICalendarComponentType::VTodo)
                    })
                    .count();
                existing.insert(uid);
            }
            Err(error) => report.warnings.push(format!("{name}: {error}")),
        }
    }

    Ok(report)
}

/// Export every readable resource into one new `.ics` file.
///
/// The destination is written atomically and never replaces an existing file, and it
/// must not be inside the collection, where it would be read back as a duplicate event.
pub fn export_file(store: &CalendarStore, path: &Path) -> Result<ExportReport, TransferError> {
    if is_inside(store.root(), path) {
        return Err(TransferError::InsideCalendar(path.to_path_buf()));
    }
    let (calendar, report) = build_export(store)?;
    match atomic_create(path, calendar.to_ical().as_bytes()) {
        Ok(()) => Ok(report),
        Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
            Err(TransferError::Exists(path.to_path_buf()))
        }
        Err(source) => Err(TransferError::Write {
            path: path.to_path_buf(),
            source,
        }),
    }
}

fn build_export(store: &CalendarStore) -> Result<(CalendarFile, ExportReport), TransferError> {
    let mut out = empty_calendar();
    let mut report = ExportReport::default();
    let mut timezones = HashSet::new();
    for name in store.list_calendars()? {
        let stored = match store.read_calendar(&name) {
            Ok(stored) => stored,
            Err(error) => {
                report.warnings.push(format!("{name}: {error}"));
                continue;
            }
        };
        for id in top_level_ids(&stored.calendar) {
            let Some(component) = component(&stored.calendar, id) else {
                continue;
            };
            match component.component_type {
                ICalendarComponentType::VEvent | ICalendarComponentType::VTodo => {
                    if let Some(new_id) = copy_component(&mut out.inner, &stored.calendar.inner, id)
                    {
                        out.inner.components[0].component_ids.push(new_id);
                        report.components += 1;
                    }
                }
                ICalendarComponentType::VTimezone => {
                    let Some(tzid) =
                        text(component, ICalendarProperty::Tzid).filter(|tzid| !tzid.is_empty())
                    else {
                        report
                            .warnings
                            .push(format!("{name}: VTIMEZONE without TZID skipped"));
                        continue;
                    };
                    if timezones.insert(tzid.to_string())
                        && let Some(new_id) =
                            copy_component(&mut out.inner, &stored.calendar.inner, id)
                    {
                        out.inner.components[0].component_ids.push(new_id);
                    }
                }
                _ => {}
            }
        }
    }
    Ok((out, report))
}

fn empty_calendar() -> CalendarFile {
    let mut root = ICalendarComponent::new(ICalendarComponentType::VCalendar);
    root.add_property(ICalendarProperty::Version, "2.0");
    root.add_property(ICalendarProperty::Prodid, PRODID);
    CalendarFile {
        inner: ICalendar {
            components: vec![root],
        },
    }
}

/// One resource holding the chosen top-level components; every source VTIMEZONE is
/// carried along because a timezone definition is cheap and its use is not tracked.
// shortcut: each split resource carries all source VTIMEZONEs, upgrade when imported files
// routinely carry many zones.
fn split_calendar(source: &ICalendar, timezones: &[u32], ids: &[u32]) -> CalendarFile {
    let mut out = empty_calendar();
    for &id in timezones.iter().chain(ids) {
        if let Some(new_id) = copy_component(&mut out.inner, source, id) {
            out.inner.components[0].component_ids.push(new_id);
        }
    }
    out
}

fn top_level_ids(file: &CalendarFile) -> Vec<u32> {
    file.inner
        .components
        .first()
        .map(|root| root.component_ids.clone())
        .unwrap_or_default()
}

fn component(source: &CalendarFile, id: u32) -> Option<&ICalendarComponent> {
    source.inner.components.get(id as usize)
}

/// Deep-copy a component and its children into `out`, returning the new id.
fn copy_component(out: &mut ICalendar, source: &ICalendar, id: u32) -> Option<u32> {
    let component = source.components.get(id as usize)?.clone();
    let children = component.component_ids.clone();
    let new_id = out.components.len() as u32;
    let mut copy = component;
    copy.component_ids.clear();
    out.components.push(copy);
    let ids = children
        .into_iter()
        .filter_map(|child| copy_component(out, source, child))
        .collect();
    out.components[new_id as usize].component_ids = ids;
    Some(new_id)
}

fn add_uids(file: &CalendarFile, out: &mut HashSet<String>) {
    for component in &file.inner.components {
        if matches!(
            component.component_type,
            ICalendarComponentType::VEvent | ICalendarComponentType::VTodo
        ) && let Some(uid) =
            text(component, ICalendarProperty::Uid).filter(|uid| !uid.is_empty())
        {
            out.insert(uid.to_string());
        }
    }
}

/// A visible resource name derived from the UID. The caller passes the names already in
/// use so a different UID never lands on an existing file.
pub(crate) fn resource_name(uid: &str, used: &mut HashSet<String>) -> String {
    let mapped = uid
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@') {
                c
            } else {
                '-'
            }
        })
        .collect::<String>();
    let mut stem = mapped.trim_matches(|c| c == '.' || c == '-').to_string();
    stem.truncate(80);
    let stem = stem.trim_matches(|c| c == '.' || c == '-').to_string();
    let stem = if stem.is_empty() {
        "event".to_string()
    } else {
        stem
    };
    let mut name = format!("{stem}.ics");
    let mut counter = 2;
    while used.contains(&name) {
        name = format!("{stem}-{counter}.ics");
        counter += 1;
    }
    used.insert(name.clone());
    name
}

/// Whether `path`'s parent is the collection folder.
fn is_inside(root: &Path, path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::canonicalize(parent).is_ok_and(|parent| parent == root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn calendar(body: &str) -> String {
        format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             {body}END:VCALENDAR\r\n"
        )
    }

    fn vevent(uid: &str, summary: &str, extra: &str) -> String {
        format!(
            "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART;TZID=Europe/Berlin:20261125T090000\r\nSUMMARY:{summary}\r\n\
             {extra}END:VEVENT\r\n"
        )
    }

    fn vtodo(uid: &str, summary: &str) -> String {
        format!(
            "BEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\n\
             SUMMARY:{summary}\r\nEND:VTODO\r\n"
        )
    }

    const TIMEZONE: &str = "BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nBEGIN:STANDARD\r\n\
         DTSTART:19701025T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\n\
         END:STANDARD\r\nEND:VTIMEZONE\r\n";

    fn store(dir: &tempfile::TempDir) -> CalendarStore {
        CalendarStore::create(dir.path().join("calendar")).expect("create store")
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).expect("read file")
    }

    #[test]
    fn import_splits_groups_by_uid_and_keeps_components() {
        let temp = tempdir().expect("tempdir");
        let dir = tempdir().expect("source dir");
        let store = store(&temp);
        let source = calendar(&format!(
            "{TIMEZONE}{}{}{}",
            vevent(
                "one@example.com",
                "One",
                "RRULE:FREQ=WEEKLY\r\nX-SIC-TEST:keep-me\r\n\
                 BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\n"
            ),
            vevent(
                "one@example.com",
                "One moved",
                "RECURRENCE-ID;TZID=Europe/Berlin:20261202T090000\r\n"
            ),
            vtodo("todo@example.com", "Task"),
        ));
        let path = dir.path().join("import.ics");
        fs::write(&path, format!("\u{feff}{source}")).expect("write source");

        let report = import_file(&store, &path).expect("import");

        assert_eq!(
            report,
            ImportReport {
                resources: 2,
                components: 3,
                todos: 1,
                ..ImportReport::default()
            }
        );
        let mut names = store.list_calendars().expect("list");
        names.sort();
        assert_eq!(names.len(), 2);

        let event_text = read(&store.root().join("one@example.com.ics"));
        for marker in [
            "BEGIN:VTIMEZONE",
            "BEGIN:VEVENT",
            "SUMMARY:One",
            "SUMMARY:One moved",
            "RRULE:FREQ=WEEKLY",
            "BEGIN:VALARM",
            "X-SIC-TEST:keep-me",
            "RECURRENCE-ID;TZID=Europe/Berlin:20261202T090000",
        ] {
            assert!(
                event_text.contains(marker),
                "missing {marker:?} in {event_text}"
            );
        }
        let todo_text = read(&store.root().join("todo@example.com.ics"));
        assert!(todo_text.contains("BEGIN:VTODO"), "{todo_text}");
        assert!(todo_text.contains("BEGIN:VTIMEZONE"), "{todo_text}");

        let imported = store.read_calendar("one@example.com.ics").expect("read");
        assert_eq!(imported.calendar.events().count(), 2);
    }

    #[test]
    fn import_skips_existing_uids_and_does_not_touch_their_files() {
        let temp = tempdir().expect("tempdir");
        let store = store(&temp);
        store
            .create_calendar(
                "existing.ics",
                &CalendarFile::parse(&calendar(&vevent("one@example.com", "Original", "")))
                    .expect("parse existing"),
            )
            .expect("create existing");
        let before = read(&store.root().join("existing.ics"));
        let dir = tempdir().expect("source dir");
        let path = dir.path().join("import.ics");
        fs::write(
            &path,
            calendar(&format!(
                "{}{}",
                vevent("one@example.com", "Changed", ""),
                vevent("two@example.com", "New", "")
            )),
        )
        .expect("write source");

        let report = import_file(&store, &path).expect("import");

        assert_eq!(report.resources, 1);
        assert_eq!(report.components, 1);
        assert_eq!(report.skipped, ["one@example.com: already in calendar"]);
        assert_eq!(read(&store.root().join("existing.ics")), before);
        assert_eq!(store.list_calendars().expect("list").len(), 2);

        let again = import_file(&store, &path).expect("re-import");
        assert_eq!(again.resources, 0);
        assert_eq!(again.skipped.len(), 2);
        assert_eq!(store.list_calendars().expect("list").len(), 2);
    }

    #[test]
    fn import_reports_uidless_components_and_rejects_bad_input() {
        let temp = tempdir().expect("tempdir");
        let dir = tempdir().expect("source dir");
        let store = store(&temp);
        let path = dir.path().join("import.ics");
        fs::write(
            &path,
            calendar(&format!(
                "BEGIN:VEVENT\r\nDTSTAMP:20261120T120000Z\r\n\
                 DTSTART:20261125T090000Z\r\nSUMMARY:No UID\r\nEND:VEVENT\r\n{}",
                vevent("good@example.com", "Good", "")
            )),
        )
        .expect("write source");

        let report = import_file(&store, &path).expect("import");
        assert_eq!(report.resources, 1);
        assert_eq!(report.skipped, ["VEVENT without UID"]);
        fs::write(store.root().join("bad.ics"), "not a calendar").expect("write bad resource");
        let report = import_file(&store, &path).expect("import beside bad resource");
        assert_eq!(report.resources, 0);
        assert!(
            report
                .skipped
                .iter()
                .any(|skipped| skipped.starts_with("good@example.com"))
        );
        assert!(
            report
                .skipped
                .iter()
                .any(|skipped| skipped.contains("VEVENT without UID"))
        );
        assert_eq!(report.warnings.len(), 1);
        assert!(
            report.warnings[0].contains("bad.ics"),
            "{:?}",
            report.warnings
        );

        let before = store.list_calendars().expect("list");
        fs::write(&path, "not a calendar").expect("write bad source");
        assert!(matches!(
            import_file(&store, &path),
            Err(TransferError::Parse(Error::Parse(_)))
        ));
        assert_eq!(store.list_calendars().expect("list"), before);
    }

    #[test]
    fn import_name_collisions_get_a_suffix() {
        let temp = tempdir().expect("tempdir");
        let dir = tempdir().expect("source dir");
        let store = store(&temp);
        store
            .create_calendar(
                "one.ics",
                &CalendarFile::parse(&calendar(&vevent("other@example.com", "Other", "")))
                    .expect("parse existing"),
            )
            .expect("create existing");
        let path = dir.path().join("import.ics");
        fs::write(&path, calendar(&vevent("one", "One", ""))).expect("write source");

        let report = import_file(&store, &path).expect("import");

        assert_eq!(report.resources, 1);
        assert_eq!(
            store.list_calendars().expect("list"),
            ["one-2.ics", "one.ics"]
        );
        assert!(read(&store.root().join("one.ics")).contains("SUMMARY:Other"));
        assert!(read(&store.root().join("one-2.ics")).contains("SUMMARY:One"));
    }

    #[test]
    fn export_merges_events_todos_and_one_timezone() {
        let temp = tempdir().expect("tempdir");
        let store = store(&temp);
        store
            .create_calendar(
                "one.ics",
                &CalendarFile::parse(&calendar(&format!(
                    "{TIMEZONE}{}",
                    vevent("one@example.com", "One", "X-SIC-TEST:keep-me\r\n")
                )))
                .expect("parse one"),
            )
            .expect("create one");
        store
            .create_calendar(
                "two.ics",
                &CalendarFile::parse(&calendar(&format!(
                    "{TIMEZONE}{}",
                    vtodo("todo@example.com", "Task")
                )))
                .expect("parse two"),
            )
            .expect("create two");
        fs::write(store.root().join("bad.ics"), "not a calendar").expect("write bad");

        let path = temp.path().join("export.ics");
        let report = export_file(&store, &path).expect("export");

        assert_eq!(report.components, 2);
        assert_eq!(report.warnings.len(), 1);
        assert!(report.warnings[0].contains("bad.ics"));
        let text = read(&path);
        assert_eq!(text.matches("BEGIN:VTIMEZONE").count(), 1);
        assert_eq!(text.matches("BEGIN:VEVENT").count(), 1);
        assert_eq!(text.matches("BEGIN:VTODO").count(), 1);
        assert!(text.contains("X-SIC-TEST:keep-me"));
        let parsed = CalendarFile::parse(&text).expect("parse export");
        assert_eq!(parsed.events().count(), 1);
        assert_eq!(parsed.todos().count(), 1);
    }

    #[test]
    fn export_never_overwrites_or_writes_into_the_collection() {
        let temp = tempdir().expect("tempdir");
        let store = store(&temp);
        store
            .create_calendar(
                "one.ics",
                &CalendarFile::parse(&calendar(&vevent("one@example.com", "One", "")))
                    .expect("parse"),
            )
            .expect("create");
        let path = temp.path().join("export.ics");
        fs::write(&path, "mine").expect("write destination");

        assert!(matches!(
            export_file(&store, &path),
            Err(TransferError::Exists(existing)) if existing == path
        ));
        assert_eq!(read(&path), "mine");

        let inside = store.root().join("export.ics");
        assert!(matches!(
            export_file(&store, &inside),
            Err(TransferError::InsideCalendar(existing)) if existing == inside
        ));
        assert!(!inside.exists());
    }

    #[test]
    fn export_then_import_round_trips_components() {
        let temp = tempdir().expect("tempdir");
        let target = tempdir().expect("target dir");
        let store = store(&temp);
        store
            .create_calendar(
                "one.ics",
                &CalendarFile::parse(&calendar(&format!(
                    "{TIMEZONE}{}{}",
                    vevent("one@example.com", "One", ""),
                    vevent("two@example.com", "Two", "")
                )))
                .expect("parse"),
            )
            .expect("create");
        let path = temp.path().join("export.ics");
        export_file(&store, &path).expect("export");

        let imported = store_of(&target);
        let report = import_file(&imported, &path).expect("import");

        assert_eq!(report.resources, 2);
        assert_eq!(report.components, 2);
        let mut summaries = imported
            .list_calendars()
            .expect("list")
            .into_iter()
            .map(|name| {
                imported
                    .read_calendar(&name)
                    .expect("read")
                    .calendar
                    .events()
                    .next()
                    .expect("event")
                    .expect("valid")
                    .summary
            })
            .collect::<Vec<_>>();
        summaries.sort();
        assert_eq!(summaries, ["One", "Two"]);
    }

    fn store_of(dir: &tempfile::TempDir) -> CalendarStore {
        CalendarStore::create(dir.path().join("imported")).expect("create import store")
    }

    #[test]
    fn resource_names_stay_visible_and_bounded() {
        let mut used = HashSet::from(["event.ics".to_string()]);
        assert_eq!(resource_name("", &mut used), "event-2.ics");
        assert_eq!(resource_name("../../x y", &mut used), "x-y.ics");
        assert_eq!(resource_name(".hidden", &mut used), "hidden.ics");
        let long = "a".repeat(200);
        assert_eq!(
            resource_name(&long, &mut used),
            format!("{}.ics", "a".repeat(80))
        );
    }
}
