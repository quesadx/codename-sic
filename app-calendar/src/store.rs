//! Local vdir calendar storage.
//!
//! One calendar collection is one folder with one `.ics` file per event or todo. Reads keep
//! the parsed [`CalendarFile`], so a write preserves properties the typed views do not
//! decode (D-0018). Every write carries a content hash, so a stale editor cannot overwrite a
//! concurrent change.

use app_core::fs::{self, File, OpenOptions};
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use blake3::Hash;

use crate::CalendarFile;

/// One `.ics` resource read from a calendar folder.
pub struct StoredCalendar {
    pub name: String,
    pub calendar: CalendarFile,
    pub hash: Hash,
}

/// A vdir calendar collection: a folder of `.ics` files.
#[derive(Clone, Debug)]
pub struct CalendarStore {
    root: PathBuf,
}

impl CalendarStore {
    /// Open an existing calendar collection folder.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let path = path.into();
        let metadata = fs::metadata(&path).map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => StoreError::FolderNotFound(path.clone()),
            _ => StoreError::Io {
                action: "inspect calendar folder",
                path: path.clone(),
                source,
            },
        })?;
        if !metadata.is_dir() {
            return Err(StoreError::NotADirectory(path));
        }
        let root = fs::canonicalize(&path).map_err(|source| StoreError::Io {
            action: "canonicalize calendar folder",
            path,
            source,
        })?;
        Ok(Self { root })
    }

    /// Create a calendar collection folder if needed, then open it.
    pub fn create(path: impl Into<PathBuf>) -> Result<Self, StoreError> {
        let path = path.into();
        if let Err(source) = fs::create_dir_all(&path) {
            if app_core::fs::is_file(&path) {
                return Err(StoreError::NotADirectory(path));
            }
            return Err(StoreError::Io {
                action: "create calendar folder",
                path,
                source,
            });
        }
        Self::open(path)
    }

    /// Canonical collection folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Sorted names of the visible `.ics` resources.
    ///
    /// vdir metadata (`displayname`, `color`), dotfiles and temp files, other extensions,
    /// directories and symlinks are skipped.
    // shortcut: non-UTF-8 resource names are omitted, upgrade when paths leave `String`.
    pub fn list_calendars(&self) -> Result<Vec<String>, StoreError> {
        let entries = fs::read_dir(&self.root).map_err(|source| StoreError::Io {
            action: "list calendar folder",
            path: self.root.clone(),
            source,
        })?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|source| StoreError::Io {
                action: "list calendar folder",
                path: self.root.clone(),
                source,
            })?;
            let file_type = entry.file_type().map_err(|source| StoreError::Io {
                action: "inspect calendar file",
                path: entry.path(),
                source,
            })?;
            if !file_type.is_file()
                || entry.path().extension() != Some(OsStr::new("ics"))
                || entry.file_name().to_string_lossy().starts_with('.')
            {
                continue;
            }
            if let Some(name) = entry.file_name().to_str() {
                names.push(name.to_string());
            }
        }
        names.sort();
        Ok(names)
    }

    /// Read and parse one resource. The hash covers the exact bytes on disk.
    pub fn read_calendar(&self, name: &str) -> Result<StoredCalendar, StoreError> {
        let path = self.resolve(name)?;
        let text = self.read_text(&path, name)?;
        let calendar = CalendarFile::parse(&text).map_err(|source| StoreError::Parse {
            name: name.to_string(),
            source,
        })?;
        Ok(StoredCalendar {
            name: name.to_string(),
            calendar,
            hash: blake3::hash(text.as_bytes()),
        })
    }

    /// Write a new resource and return its hash. An existing name is never replaced.
    pub fn create_calendar(&self, name: &str, calendar: &CalendarFile) -> Result<Hash, StoreError> {
        let path = self.checked_path(name)?;
        let text = calendar.to_ical();
        atomic_create(&path, text.as_bytes()).map_err(|source| match source.kind() {
            io::ErrorKind::AlreadyExists => StoreError::AlreadyExists(name.to_string()),
            _ => StoreError::Io {
                action: "create calendar file",
                path,
                source,
            },
        })?;
        Ok(blake3::hash(text.as_bytes()))
    }

    /// Replace a resource only if it still has the hash from the last read.
    // shortcut: the hash check and rename are not atomic against a second process; upgrade
    // when one calendar folder is shared by concurrent writers.
    pub fn update_calendar(
        &self,
        name: &str,
        calendar: &CalendarFile,
        expected: &Hash,
    ) -> Result<Hash, StoreError> {
        let path = self.resolve(name)?;
        self.check_hash(&path, name, expected)?;
        let text = calendar.to_ical();
        atomic_write(&path, text.as_bytes()).map_err(|source| StoreError::Io {
            action: "update calendar file",
            path,
            source,
        })?;
        Ok(blake3::hash(text.as_bytes()))
    }

    /// Retarget event links in every resource (see [`CalendarFile::retarget_links`]) and
    /// return how many links changed. Each file is rewritten only when one did, under
    /// the hash check, so a concurrent edit is reported rather than overwritten. Every
    /// resource is tried; the first error is returned after the rest ran.
    pub fn retarget_links(&self, from: &str, to: &str) -> Result<usize, StoreError> {
        let mut changed = 0;
        let mut first_error = None;
        for name in self.list_calendars()? {
            let result = self.read_calendar(&name).and_then(|mut stored| {
                let count = stored.calendar.retarget_links(from, to);
                if count > 0 {
                    self.update_calendar(&name, &stored.calendar, &stored.hash)?;
                }
                Ok(count)
            });
            match result {
                Ok(count) => changed += count,
                Err(error) => {
                    first_error.get_or_insert(error);
                }
            }
        }
        first_error.map_or(Ok(changed), Err)
    }

    /// Delete a resource only if it still has the hash from the last read.
    pub fn delete_calendar(&self, name: &str, expected: &Hash) -> Result<(), StoreError> {
        let path = self.resolve(name)?;
        self.check_hash(&path, name, expected)?;
        fs::remove_file(&path).map_err(|source| StoreError::Io {
            action: "delete calendar file",
            path,
            source,
        })
    }

    fn check_hash(&self, path: &Path, name: &str, expected: &Hash) -> Result<(), StoreError> {
        let text = self.read_text(path, name)?;
        let actual = blake3::hash(text.as_bytes());
        if actual == *expected {
            Ok(())
        } else {
            Err(StoreError::Conflict {
                name: name.to_string(),
                expected: *expected,
                actual,
            })
        }
    }

    fn read_text(&self, path: &Path, name: &str) -> Result<String, StoreError> {
        let bytes = fs::read(path).map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => StoreError::Missing(name.to_string()),
            _ => StoreError::Io {
                action: "read calendar file",
                path: path.to_path_buf(),
                source,
            },
        })?;
        String::from_utf8(bytes).map_err(|_| StoreError::InvalidUtf8(path.to_path_buf()))
    }

    /// Resolve an existing resource. Symlinked resources are not part of a vdir.
    fn resolve(&self, name: &str) -> Result<PathBuf, StoreError> {
        let path = self.checked_path(name)?;
        let metadata = fs::symlink_metadata(&path).map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => StoreError::Missing(name.to_string()),
            _ => StoreError::Io {
                action: "resolve calendar file",
                path: path.clone(),
                source,
            },
        })?;
        if metadata.file_type().is_symlink() {
            return Err(StoreError::Symlink(name.to_string()));
        }
        Ok(path)
    }

    /// A resource name is a single visible `.ics` file name, never a path.
    fn checked_path(&self, name: &str) -> Result<PathBuf, StoreError> {
        if !valid_name(name) {
            return Err(StoreError::InvalidName(name.to_string()));
        }
        Ok(self.root.join(name))
    }
}

/// A resource name is a single visible `.ics` file name, never a path.
pub(crate) fn valid_name(name: &str) -> bool {
    name.ends_with(".ics")
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0')
        && Path::new(name).file_name() == Some(OsStr::new(name))
}

fn temp_file(path: &Path) -> io::Result<(PathBuf, File)> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "file has no parent"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "file has no name"))?;

    let mut attempt = 0u32;
    loop {
        let mut temp_name = OsString::from(".");
        temp_name.push(name);
        temp_name.push(format!(".{}.{attempt}.tmp", app_core::fs::process_tag()));
        let candidate = parent.join(temp_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(source) if source.kind() == io::ErrorKind::AlreadyExists && attempt < 100 => {
                attempt += 1;
            }
            Err(source) => return Err(source),
        }
    }
}

/// Create through a temp file plus a hard link, which cannot replace an existing file.
pub(crate) fn atomic_create(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (temp_path, file) = temp_file(path)?;
    let result = (|| {
        write_synced(file, bytes)?;
        fs::hard_link(&temp_path, path)?;
        sync_parent(path)
    })();
    let _ = fs::remove_file(&temp_path);
    result
}

/// Replace through a same-directory temp file, sync, then rename over the target.
fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (temp_path, file) = temp_file(path)?;
    let result = (|| {
        if let Ok(metadata) = fs::metadata(path) {
            // A rename replaces a read-only file without asking.
            if metadata.permissions().readonly() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "the file is read-only",
                ));
            }
            fs::set_permissions(&temp_path, metadata.permissions())?;
        }
        write_synced(file, bytes)?;
        fs::rename(&temp_path, path)?;
        sync_parent(path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

/// Make the new directory entry durable; the file sync alone does not guarantee it.
fn sync_parent(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let parent = path.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "calendar file has no parent")
        })?;
        File::open(parent)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

fn write_synced(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

/// Errors from calendar folder I/O and resource validation.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("calendar folder does not exist: {0}")]
    FolderNotFound(PathBuf),
    #[error("calendar folder path is not a directory: {0}")]
    NotADirectory(PathBuf),
    #[error("calendar file name must be one relative .ics file: {0:?}")]
    InvalidName(String),
    #[error("calendar file is a symlink: {0:?}")]
    Symlink(String),
    #[error("calendar file already exists: {0:?}")]
    AlreadyExists(String),
    #[error("calendar file does not exist: {0:?}")]
    Missing(String),
    #[error("{} is not UTF-8 text, so ksic leaves it untouched", .0.file_name().unwrap_or(.0.as_os_str()).to_string_lossy())]
    InvalidUtf8(PathBuf),
    #[error("calendar file {name:?} changed since it was read")]
    Conflict {
        name: String,
        expected: Hash,
        actual: Hash,
    },
    #[error("cannot parse calendar file {name:?}: {source}")]
    Parse {
        name: String,
        #[source]
        source: crate::Error,
    },
    #[error("could not {action} {}: {source}", .path.file_name().unwrap_or(.path.as_os_str()).to_string_lossy())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn vevent(uid: &str, summary: &str) -> CalendarFile {
        let text = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//sic//test//EN\r\n\
             BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261120T120000Z\r\n\
             DTSTART;VALUE=DATE:20261125\r\nSUMMARY:{summary}\r\nX-SIC-TEST:keep-me\r\n\
             END:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        CalendarFile::parse(&text).expect("parse fixture")
    }

    fn store(dir: &tempfile::TempDir) -> CalendarStore {
        CalendarStore::create(dir.path().join("calendar")).expect("create store")
    }

    #[test]
    fn opens_and_creates_a_folder() {
        let dir = tempdir().expect("tempdir");
        let missing = dir.path().join("missing");
        assert!(matches!(
            CalendarStore::open(&missing),
            Err(StoreError::FolderNotFound(_))
        ));

        let file_path = dir.path().join("file");
        fs::write(&file_path, "x").expect("write file");
        assert!(matches!(
            CalendarStore::open(&file_path),
            Err(StoreError::NotADirectory(_))
        ));
        assert!(matches!(
            CalendarStore::create(&file_path),
            Err(StoreError::NotADirectory(_))
        ));

        let created = CalendarStore::create(dir.path().join("nested/calendar"))
            .expect("create nested folder");
        assert!(created.root().is_dir());
        CalendarStore::open(created.root()).expect("reopen");
    }

    #[test]
    fn lists_only_visible_ics_resources_sorted() {
        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        for name in [
            "b.ics",
            "a.ics",
            "displayname",
            "color",
            "notes.txt",
            ".hidden.ics",
            ".a.ics.1.tmp",
        ] {
            fs::write(store.root().join(name), "x").expect("write entry");
        }
        fs::create_dir(store.root().join("nested")).expect("create nested");
        fs::write(store.root().join("nested/c.ics"), "x").expect("write nested");

        assert_eq!(
            store.list_calendars().expect("list"),
            vec!["a.ics", "b.ics"]
        );
    }

    #[cfg(unix)]
    #[test]
    fn skips_and_rejects_symlinks() {
        use std::os::unix::fs::symlink;

        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        let real = store.root().join("real.ics");
        fs::write(&real, vevent("real@example.com", "Real").to_ical()).expect("write real");

        let outside = dir.path().join("outside.ics");
        fs::write(&outside, vevent("out@example.com", "Out").to_ical()).expect("write outside");
        symlink(&outside, store.root().join("link.ics")).expect("symlink");

        assert_eq!(store.list_calendars().expect("list"), vec!["real.ics"]);
        assert!(matches!(
            store.read_calendar("link.ics"),
            Err(StoreError::Symlink(_))
        ));
    }

    #[test]
    fn creates_and_reads_a_calendar_with_unmodelled_data() {
        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        let original = vevent("one@example.com", "One");

        let hash = store
            .create_calendar("one.ics", &original)
            .expect("create calendar");
        let stored = store.read_calendar("one.ics").expect("read calendar");

        assert_eq!(stored.name, "one.ics");
        assert_eq!(stored.hash, hash);
        assert_eq!(stored.calendar.to_ical(), original.to_ical());
        let text = fs::read_to_string(store.root().join("one.ics")).expect("read file");
        assert!(text.contains("X-SIC-TEST:keep-me"));
    }

    #[test]
    fn create_never_replaces_an_existing_file() {
        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        store
            .create_calendar("same.ics", &vevent("old@example.com", "Old"))
            .expect("create old");

        assert!(matches!(
            store.create_calendar("same.ics", &vevent("new@example.com", "New")),
            Err(StoreError::AlreadyExists(_))
        ));
        let stored = store.read_calendar("same.ics").expect("read old");
        assert_eq!(
            stored
                .calendar
                .events()
                .next()
                .expect("event")
                .expect("valid")
                .summary,
            "Old"
        );

        let temps: Vec<String> = fs::read_dir(store.root())
            .expect("list dir")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(temps.is_empty(), "leftover temp files: {temps:?}");
    }

    #[test]
    fn update_requires_the_matching_hash() {
        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        store
            .create_calendar("one.ics", &vevent("one@example.com", "One"))
            .expect("create");
        let before = store.read_calendar("one.ics").expect("read");
        let changed = vevent("one@example.com", "Changed");

        assert!(matches!(
            store.update_calendar("one.ics", &changed, &blake3::hash(b"other")),
            Err(StoreError::Conflict { .. })
        ));
        assert_eq!(
            store.read_calendar("one.ics").expect("read unchanged").hash,
            before.hash
        );

        let new_hash = store
            .update_calendar("one.ics", &changed, &before.hash)
            .expect("update");
        let after = store.read_calendar("one.ics").expect("read changed");
        assert_eq!(after.hash, new_hash);
        assert_ne!(after.hash, before.hash);
        assert_eq!(
            after
                .calendar
                .events()
                .next()
                .expect("event")
                .expect("valid")
                .summary,
            "Changed"
        );

        assert!(matches!(
            store.update_calendar("missing.ics", &changed, &new_hash),
            Err(StoreError::Missing(_))
        ));
    }

    #[test]
    fn delete_requires_the_matching_hash() {
        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        let hash = store
            .create_calendar("one.ics", &vevent("one@example.com", "One"))
            .expect("create");

        assert!(matches!(
            store.delete_calendar("one.ics", &blake3::hash(b"other")),
            Err(StoreError::Conflict { .. })
        ));
        store.read_calendar("one.ics").expect("file still there");

        store
            .delete_calendar("one.ics", &hash)
            .expect("delete matching hash");
        assert!(matches!(
            store.read_calendar("one.ics"),
            Err(StoreError::Missing(_))
        ));
        assert!(matches!(
            store.delete_calendar("one.ics", &hash),
            Err(StoreError::Missing(_))
        ));
    }

    #[test]
    fn rejects_names_that_are_not_one_ics_file() {
        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        let calendar = vevent("one@example.com", "One");

        for name in [
            "",
            ".hidden.ics",
            "../escape.ics",
            "nested/one.ics",
            "/tmp/one.ics",
            "one.txt",
            "one.ics/",
            "one\\two.ics",
        ] {
            assert!(
                matches!(
                    store.create_calendar(name, &calendar),
                    Err(StoreError::InvalidName(_))
                ),
                "name {name:?}"
            );
            assert!(
                matches!(store.read_calendar(name), Err(StoreError::InvalidName(_))),
                "name {name:?}"
            );
        }
    }

    #[test]
    fn one_bad_file_does_not_hide_valid_siblings() {
        let dir = tempdir().expect("tempdir");
        let store = store(&dir);
        fs::write(store.root().join("bad.ics"), "not a calendar").expect("write bad");
        store
            .create_calendar("good.ics", &vevent("good@example.com", "Good"))
            .expect("create good");

        let Err(error) = store.read_calendar("bad.ics") else {
            panic!("expected parse error");
        };
        assert!(matches!(
            error,
            StoreError::Parse { ref name, .. } if name == "bad.ics"
        ));
        assert_eq!(
            store
                .read_calendar("good.ics")
                .expect("read good")
                .calendar
                .events()
                .next()
                .expect("event")
                .expect("valid")
                .summary,
            "Good"
        );
    }
}
