//! Rebuildable SQLite index of a vault.
//!
//! Files are the source of truth. Every row here is derived from note bytes, so the
//! database can be deleted and rebuilt at any time. Bodies live only in the FTS
//! tables; the other tables hold lookup facts.

use crate::fs;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use rusqlite::{Connection, OptionalExtension, params};
use rusqlite_migration::{M, Migrations};
use serde_json::{Value, json};

use crate::frontmatter::{self, Frontmatter};
use crate::markdown;
use crate::task::{self, TaskStatus};
use crate::vault::{NoteContent, Vault, VaultError};

const SCHEMA: &str = "
CREATE TABLE notes (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    hash TEXT NOT NULL,
    mtime_ns INTEGER NOT NULL,
    size INTEGER NOT NULL
);

CREATE TABLE headings (
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    level INTEGER NOT NULL,
    text TEXT NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    PRIMARY KEY (note_id, ordinal)
);

CREATE TABLE links (
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('markdown', 'wikilink')),
    ordinal INTEGER NOT NULL,
    target TEXT NOT NULL,
    text TEXT,
    resolved_path TEXT,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    PRIMARY KEY (note_id, kind, ordinal)
);
CREATE INDEX links_resolved ON links(resolved_path);

CREATE TABLE tags (
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    tag TEXT NOT NULL,
    PRIMARY KEY (note_id, tag)
);
CREATE INDEX tags_tag ON tags(tag);

CREATE TABLE frontmatter (
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (note_id, key)
);

CREATE VIRTUAL TABLE notes_fts USING fts5(
    title,
    body,
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE VIRTUAL TABLE notes_fts_trigram USING fts5(
    title,
    body,
    tokenize = 'trigram'
);
";

const TASKS_SCHEMA: &str = "
CREATE TABLE tasks (
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('todo', 'done', 'cancelled')),
    title TEXT NOT NULL,
    start INTEGER NOT NULL,
    end INTEGER NOT NULL,
    title_start INTEGER NOT NULL,
    title_end INTEGER NOT NULL,
    scheduled TEXT,
    due TEXT,
    priority TEXT,
    project TEXT,
    repo TEXT,
    follow_up TEXT,
    PRIMARY KEY (note_id, ordinal)
);
CREATE INDEX tasks_due ON tasks(due);
CREATE INDEX tasks_project ON tasks(project);
";

/// M10-004: old metadata is stripped by the parser but never stored or queried.
const TASKS_DROP_METADATA: &str = "
DROP INDEX IF EXISTS tasks_project;
ALTER TABLE tasks DROP COLUMN project;
ALTER TABLE tasks DROP COLUMN repo;
ALTER TABLE tasks DROP COLUMN follow_up;
";

/// M15-005: the task parser now reads `due:` and `[due:: ...]`. Forget every note's
/// hash and stat so the next scan re-reads each note and picks those dates up.
const TASKS_REREAD: &str = "
UPDATE notes SET hash = '', mtime_ns = -1, size = -1;
";

const SYNC_STATE_SCHEMA: &str = "
CREATE TABLE sync_state (
    path TEXT PRIMARY KEY,
    local_hash TEXT NOT NULL,
    remote_etag TEXT NOT NULL,
    base BLOB NOT NULL,
    synced_at TEXT NOT NULL
);
";

const SEARCH_UNICODE: &str = "
SELECT n.path, n.title, snippet(notes_fts, -1, '[', ']', '…', 32), bm25(notes_fts)
FROM notes_fts JOIN notes n ON n.id = notes_fts.rowid
WHERE notes_fts MATCH ?1
ORDER BY 4, n.path
LIMIT ?2";

const SEARCH_TRIGRAM: &str = "
SELECT n.path, n.title, snippet(notes_fts_trigram, -1, '[', ']', '…', 32),
       bm25(notes_fts_trigram)
FROM notes_fts_trigram JOIN notes n ON n.id = notes_fts_trigram.rowid
WHERE notes_fts_trigram MATCH ?1
ORDER BY 4, n.path
LIMIT ?2";

fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(SCHEMA),
        M::up(TASKS_SCHEMA),
        M::up(SYNC_STATE_SCHEMA),
        M::up(TASKS_DROP_METADATA),
        M::up(TASKS_REREAD),
    ])
}

/// One note row in the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteRecord {
    pub path: String,
    pub title: String,
    /// Lowercase hex of the note's `blake3` hash.
    pub hash: String,
    pub mtime_ns: i64,
    pub size: u64,
}

/// One note row for a whole-vault read, with its frontmatter `created` value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteSummary {
    pub path: String,
    pub title: String,
    pub size: u64,
    pub mtime_ns: i64,
    pub created: Option<String>,
}

/// A resolved link edge: `target` is the vault path the link lands on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkEdge {
    pub source: String,
    pub target: Option<String>,
}

/// A link or embed leaving a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRecord {
    /// `markdown` for `[text](target)`, `wikilink` for `[[target]]`.
    pub kind: String,
    pub target: String,
    pub text: Option<String>,
    /// Vault path this target resolves to, if the note exists.
    pub resolved_path: Option<String>,
    pub start: usize,
    pub end: usize,
}

/// One bounded full-text search result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHit {
    pub path: String,
    pub title: String,
    pub snippet: String,
}

/// A task row in the index.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskRecord {
    pub path: String,
    /// `todo`, `done` or `cancelled`.
    pub status: String,
    pub title: String,
    pub scheduled: Option<String>,
    pub due: Option<String>,
    pub priority: Option<String>,
    pub start: usize,
    pub end: usize,
    pub title_start: usize,
    pub title_end: usize,
}

/// Optional filters for [`Index::tasks`]. Every set field must match.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskQuery {
    pub status: Option<TaskStatus>,
    /// Matches tasks due on or before this ISO date; undated tasks are excluded.
    pub due_on_or_before: Option<String>,
}

/// What an incremental update or rescan changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SyncStats {
    pub indexed: usize,
    pub unchanged: usize,
    pub removed: usize,
}

/// The last known agreement between one local note and its remote file.
///
/// `base` holds the bytes both sides had at `synced_at`; it is the common ancestor for a
/// three-way merge. Deleting the index loses this history, never a note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncStateRecord {
    pub path: String,
    /// Hex blake3 of the local bytes at the last successful sync.
    pub local_hash: String,
    pub remote_etag: String,
    pub base: Vec<u8>,
    /// RFC 3339 timestamp of the last successful sync.
    pub synced_at: String,
}

/// An open index. Migrations run on open; `rebuild` replaces all content.
pub struct Index {
    connection: Connection,
}

impl Index {
    /// Open or create an index file and bring its schema up to date.
    ///
    /// A file that is not a database, is corrupt, or comes from a newer schema is moved
    /// aside to `<name>.corrupt` and replaced by a fresh index: every row is derived
    /// from the notes, so the next rebuild restores it. A locked or unreadable file
    /// stays an error.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, IndexError> {
        let path = path.as_ref();
        match Self::open_file(path) {
            Err(error) if error.is_unusable_file() => {
                tracing::warn!(%error, path = %path.display(), "index file is unusable, starting a fresh one");
                move_aside(path)?;
                Self::open_file(path)
            }
            result => result,
        }
    }

    fn open_file(path: &Path) -> Result<Self, IndexError> {
        Self::from_connection(Connection::open(path)?)
    }

    /// Open a throwaway in-memory index (tests, previews).
    pub fn open_in_memory() -> Result<Self, IndexError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(mut connection: Connection) -> Result<Self, IndexError> {
        // The CLI, the app, the watcher and the sidebar share one index file; wait out a
        // short writer instead of failing with SQLITE_BUSY. This must come before the
        // WAL switch and the migrations: both take locks, and on a first open several
        // connections race to create the file and switch its journal mode.
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        // WAL returns "memory" for in-memory databases; only the journal mode matters.
        connection.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        // Two first opens can both read schema version 0; the loser then fails on
        // "already exists". Threads of this process queue on a mutex; other processes
        // (the CLI) are covered by re-reading the version the winner committed.
        // shortcut: bounded retry across processes, upgrade to a BEGIN IMMEDIATE around
        // the migration if the library ever exposes it.
        static MIGRATING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = MIGRATING
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut attempt = 1;
        while let Err(error) = migrations().to_latest(&mut connection) {
            if attempt == 5 || error_is_unusable(&error) {
                return Err(error.into());
            }
            attempt += 1;
            std::thread::sleep(std::time::Duration::from_millis(20 * attempt));
        }
        Ok(Self { connection })
    }

    /// Replace the whole index with a fresh parse of every note, atomically.
    ///
    /// Notes that cannot be read (invalid UTF-8, too large, permissions, removed
    /// mid-walk) are logged and left out; the rest are indexed. Invalid YAML only
    /// loses that note's frontmatter rows.
    pub fn rebuild(&mut self, vault: &Vault) -> Result<usize, IndexError> {
        let paths = vault.list_notes()?;
        let resolver = Resolver::new(&paths);

        let transaction = self.connection.transaction()?;
        execute_cached(&transaction, "DELETE FROM notes_fts", [])?;
        execute_cached(&transaction, "DELETE FROM notes_fts_trigram", [])?;
        execute_cached(&transaction, "DELETE FROM notes", [])?;

        let mut indexed = 0;
        for path in &paths {
            let Some((content, metadata)) = read_note_or_skip(vault, path) else {
                continue;
            };
            insert_note(&transaction, path, &content, &metadata, &resolver)?;
            indexed += 1;
        }

        transaction.commit()?;
        Ok(indexed)
    }

    /// Update only the listed paths, skipping notes whose bytes did not change.
    ///
    /// Paths that are no longer notes are removed when the index has them and
    /// ignored otherwise, so watcher events for unrelated files are harmless.
    pub fn sync_paths(&mut self, vault: &Vault, paths: &[String]) -> Result<SyncStats, IndexError> {
        let current = vault.list_notes()?;
        let current_set: BTreeSet<&str> = current.iter().map(String::as_str).collect();
        let indexed: BTreeSet<String> = self.note_paths()?.into_iter().collect();

        let mut upserts = BTreeSet::new();
        let mut removals = BTreeSet::new();
        for path in paths {
            if current_set.contains(path.as_str()) {
                upserts.insert(path.clone());
            } else if indexed.contains(path) {
                removals.insert(path.clone());
            }
        }
        let upserts: Vec<String> = upserts.into_iter().collect();
        let removals: Vec<String> = removals.into_iter().collect();
        // A watcher event names a path that just changed, so read it whatever its
        // mtime says.
        self.apply(vault, &current, &upserts, &removals, true)
    }

    /// Compare the whole vault with the index and update only what differs.
    ///
    /// This is the fallback when native watching is unavailable or unreliable.
    pub fn rescan(&mut self, vault: &Vault) -> Result<SyncStats, IndexError> {
        let current = vault.list_notes()?;
        let current_set: BTreeSet<&str> = current.iter().map(String::as_str).collect();
        let removals: Vec<String> = self
            .note_paths()?
            .into_iter()
            .filter(|path| !current_set.contains(path.as_str()))
            .collect();
        self.apply(vault, &current, &current, &removals, false)
    }

    /// Indexed note paths in sorted order.
    pub fn note_paths(&self) -> Result<Vec<String>, IndexError> {
        let mut statement = self
            .connection
            .prepare("SELECT path FROM notes ORDER BY path")?;
        let rows = statement.query_map([], |row| row.get(0))?;
        rows.collect::<Result<_, _>>().map_err(IndexError::from)
    }

    /// The last sync state for one path.
    pub fn sync_state(&self, path: &str) -> Result<Option<SyncStateRecord>, IndexError> {
        self.connection
            .query_row(
                "SELECT path, local_hash, remote_etag, base, synced_at
                 FROM sync_state WHERE path = ?1",
                [path],
                sync_state_from_row,
            )
            .optional()
            .map_err(IndexError::from)
    }

    /// Every sync state row, ordered by path.
    pub fn sync_states(&self) -> Result<Vec<SyncStateRecord>, IndexError> {
        let mut statement = self.connection.prepare(
            "SELECT path, local_hash, remote_etag, base, synced_at
             FROM sync_state ORDER BY path",
        )?;
        let rows = statement.query_map([], sync_state_from_row)?;
        rows.collect::<Result<_, _>>().map_err(IndexError::from)
    }

    /// Insert or replace the sync state for one path.
    pub fn put_sync_state(&mut self, state: &SyncStateRecord) -> Result<(), IndexError> {
        self.connection.execute(
            "INSERT OR REPLACE INTO sync_state (path, local_hash, remote_etag, base, synced_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                state.path,
                state.local_hash,
                state.remote_etag,
                state.base,
                state.synced_at
            ],
        )?;
        Ok(())
    }

    /// Forget one path's sync state.
    pub fn remove_sync_state(&mut self, path: &str) -> Result<(), IndexError> {
        self.connection
            .execute("DELETE FROM sync_state WHERE path = ?1", [path])?;
        Ok(())
    }

    fn apply(
        &mut self,
        vault: &Vault,
        current: &[String],
        upserts: &[String],
        removals: &[String],
        force: bool,
    ) -> Result<SyncStats, IndexError> {
        let resolver = Resolver::new(current);
        let transaction = self.connection.transaction()?;
        let mut stats = SyncStats::default();
        let mut structural = false;

        for path in removals {
            if delete_note(&transaction, path)? {
                stats.removed += 1;
                structural = true;
            }
        }

        for path in upserts {
            let existing = query_cached(
                &transaction,
                "SELECT id, hash, mtime_ns, size FROM notes WHERE path = ?1",
                [path],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()?;
            // A stat is enough to skip a file that still has the indexed size and
            // mtime, so a rescan costs one syscall per note instead of a full read.
            if !force
                && existing.as_ref().is_some_and(|(_, _, mtime, size)| {
                    unchanged_on_disk(vault, path, *mtime, *size)
                })
            {
                stats.unchanged += 1;
                continue;
            }
            // An unreadable note keeps whatever row it had; one bad file must not
            // abort the update for the rest.
            let Some((content, metadata)) = read_note_or_skip(vault, path) else {
                continue;
            };
            let hash = content.hash.to_hex().to_string();
            if let Some((id, previous, _, _)) = &existing
                && previous == &hash
            {
                // Same text, new stat (a touch, a checkout, a sync): keep the stat
                // current, or the note's age stays wrong and every rescan rereads it.
                transaction.execute(
                    "UPDATE notes SET mtime_ns = ?1, size = ?2 WHERE id = ?3",
                    params![mtime_ns(&metadata), metadata.len() as i64, id],
                )?;
                stats.unchanged += 1;
                continue;
            }
            if let Some((id, _, _, _)) = existing {
                delete_note_rows(&transaction, id)?;
            } else {
                structural = true;
            }
            insert_note(&transaction, path, &content, &metadata, &resolver)?;
            stats.indexed += 1;
        }

        // A new or removed path can make links in untouched notes resolve or stop
        // resolving, so redo resolution once for the whole vault.
        if structural {
            resolve_all_links(&transaction, current)?;
        }

        transaction.commit()?;
        Ok(stats)
    }

    /// One note by exact vault path.
    pub fn note(&self, path: &str) -> Result<Option<NoteRecord>, IndexError> {
        self.connection
            .query_row(
                "SELECT path, title, hash, mtime_ns, size FROM notes WHERE path = ?1",
                [path],
                |row| {
                    Ok(NoteRecord {
                        path: row.get(0)?,
                        title: row.get(1)?,
                        hash: row.get(2)?,
                        mtime_ns: row.get(3)?,
                        size: row.get::<_, i64>(4)?.max(0) as u64,
                    })
                },
            )
            .optional()
            .map_err(IndexError::from)
    }

    /// Every note's display facts and frontmatter `created` date in one read.
    pub fn note_summaries(&self) -> Result<Vec<NoteSummary>, IndexError> {
        let mut statement = self.connection.prepare(
            "SELECT n.path, n.title, n.size, n.mtime_ns,
                    (SELECT f.value FROM frontmatter f
                     WHERE f.note_id = n.id AND f.key = 'created')
             FROM notes n ORDER BY n.path",
        )?;
        let rows = statement.query_map([], |row| {
            let created: Option<String> = row.get(4)?;
            Ok(NoteSummary {
                path: row.get(0)?,
                title: row.get(1)?,
                size: row.get::<_, i64>(2)?.max(0) as u64,
                mtime_ns: row.get(3)?,
                // Frontmatter values are JSON, so a scalar string arrives quoted.
                created: created
                    .map(|value| serde_json::from_str::<String>(&value).unwrap_or(value)),
            })
        })?;
        rows.collect::<Result<_, _>>().map_err(IndexError::from)
    }

    /// Every resolved or unresolved link edge, with its source path.
    pub fn link_edges(&self) -> Result<Vec<LinkEdge>, IndexError> {
        let mut statement = self.connection.prepare(
            "SELECT n.path, l.resolved_path
             FROM links l JOIN notes n ON n.id = l.note_id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(LinkEdge {
                source: row.get(0)?,
                target: row.get(1)?,
            })
        })?;
        rows.collect::<Result<_, _>>().map_err(IndexError::from)
    }

    /// Notes whose indexed title matches exactly (ASCII case-insensitive).
    pub fn notes_by_title(&self, title: &str) -> Result<Vec<String>, IndexError> {
        query_paths(
            &self.connection,
            "SELECT path FROM notes WHERE title = ?1 COLLATE NOCASE ORDER BY path",
            title,
        )
    }

    /// Notes carrying a tag, with or without a leading `#`.
    pub fn notes_with_tag(&self, tag: &str) -> Result<Vec<String>, IndexError> {
        let Some(tag) = normalized_tag(tag) else {
            return Ok(Vec::new());
        };
        query_paths(
            &self.connection,
            "SELECT n.path FROM tags t JOIN notes n ON n.id = t.note_id
             WHERE t.tag = ?1 ORDER BY n.path",
            tag,
        )
    }

    /// Notes whose frontmatter `key` has the given scalar string `value`.
    ///
    /// The comparison is ASCII case-insensitive and ignores surrounding quotes and
    /// spaces on the stored scalar string; a list or non-string value does not match.
    pub fn notes_with_frontmatter(
        &self,
        key: &str,
        value: &str,
    ) -> Result<Vec<String>, IndexError> {
        let value = value.trim();
        let mut statement = self.connection.prepare(
            "SELECT n.path FROM frontmatter f JOIN notes n ON n.id = f.note_id
             WHERE f.key = ?1 AND lower(trim(f.value, '\" ')) = lower(?2) ORDER BY n.path",
        )?;
        let rows = statement.query_map(params![key, value], |row| row.get(0))?;
        rows.collect::<Result<_, _>>().map_err(IndexError::from)
    }

    /// Links and embeds leaving a note, in source order.
    pub fn outgoing(&self, path: &str) -> Result<Vec<LinkRecord>, IndexError> {
        let mut statement = self.connection.prepare(
            "SELECT kind, target, text, resolved_path, start, end
             FROM links
             WHERE note_id = (SELECT id FROM notes WHERE path = ?1)
             ORDER BY kind, ordinal",
        )?;
        let rows = statement.query_map([path], |row| {
            Ok(LinkRecord {
                kind: row.get(0)?,
                target: row.get(1)?,
                text: row.get(2)?,
                resolved_path: row.get(3)?,
                start: row.get::<_, i64>(4)?.max(0) as usize,
                end: row.get::<_, i64>(5)?.max(0) as usize,
            })
        })?;
        rows.collect::<Result<_, _>>().map_err(IndexError::from)
    }

    /// Notes that link to `path` through a resolved Markdown or wiki link.
    pub fn backlinks(&self, path: &str) -> Result<Vec<String>, IndexError> {
        query_paths(
            &self.connection,
            "SELECT DISTINCT n.path FROM links l JOIN notes n ON n.id = l.note_id
             WHERE l.resolved_path = ?1 ORDER BY n.path",
            path,
        )
    }

    /// Tasks matching every set filter, ordered by note path and source order.
    pub fn tasks(&self, query: &TaskQuery) -> Result<Vec<TaskRecord>, IndexError> {
        let status = query.status.map(TaskStatus::as_str);
        let mut statement = self.connection.prepare(
            "SELECT n.path, t.status, t.title, t.scheduled, t.due, t.priority,
                    t.start, t.end, t.title_start, t.title_end
             FROM tasks t JOIN notes n ON n.id = t.note_id
             WHERE (?1 IS NULL OR t.status = ?1)
               AND (?2 IS NULL OR t.due <= ?2)
             ORDER BY n.path, t.ordinal",
        )?;
        let rows = statement.query_map(params![status, query.due_on_or_before], |row| {
            Ok(TaskRecord {
                path: row.get(0)?,
                status: row.get(1)?,
                title: row.get(2)?,
                scheduled: row.get(3)?,
                due: row.get(4)?,
                priority: row.get(5)?,
                start: row.get::<_, i64>(6)?.max(0) as usize,
                end: row.get::<_, i64>(7)?.max(0) as usize,
                title_start: row.get::<_, i64>(8)?.max(0) as usize,
                title_end: row.get::<_, i64>(9)?.max(0) as usize,
            })
        })?;
        let mut tasks = rows.collect::<Result<Vec<_>, _>>()?;
        // Collecting doubles the capacity as it grows; the list is kept for the whole
        // session, so give the slack back (about 40% of a 10,000-task list).
        tasks.shrink_to_fit();
        Ok(tasks)
    }

    /// Full-text search over titles and bodies with bounded snippets.
    ///
    /// Word matches come first, then substring-only matches from the trigram index.
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, IndexError> {
        let Some(query) = match_query(query) else {
            return Ok(Vec::new());
        };
        let fetch = limit.try_into().unwrap_or(i64::MAX);
        let mut hits = search_table(&self.connection, SEARCH_UNICODE, &query, fetch)?;
        if hits.len() < limit {
            let seen: BTreeSet<&str> = hits.iter().map(|hit| hit.path.as_str()).collect();
            let mut extra = search_table(&self.connection, SEARCH_TRIGRAM, &query, fetch)?;
            extra.retain(|hit| !seen.contains(hit.path.as_str()));
            hits.extend(extra);
            hits.truncate(limit);
        }
        Ok(hits)
    }
}

fn sync_state_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SyncStateRecord> {
    Ok(SyncStateRecord {
        path: row.get(0)?,
        local_hash: row.get(1)?,
        remote_etag: row.get(2)?,
        base: row.get(3)?,
        synced_at: row.get(4)?,
    })
}

/// Read one note, or log and return `None` so the caller skips it.
fn read_note_or_skip(vault: &Vault, path: &str) -> Option<(NoteContent, fs::Metadata)> {
    match vault.read_note_with_metadata(path) {
        Ok(read) => Some(read),
        Err(error) => {
            tracing::warn!(%error, note = path, "skipping unreadable note");
            None
        }
    }
}

/// Move an unusable index file and its WAL side files next to it as `*.corrupt`,
/// never over an earlier `.corrupt` copy. A stale WAL left behind would be replayed
/// into the fresh database.
fn move_aside(path: &Path) -> Result<(), IndexError> {
    let suffix = (0..100)
        .map(|attempt| {
            if attempt == 0 {
                ".corrupt".to_owned()
            } else {
                format!(".corrupt.{attempt}")
            }
        })
        .find(|suffix| fs::symlink_metadata(with_suffix(path, suffix)).is_err())
        .unwrap_or_else(|| ".corrupt".to_owned());
    for side in ["", "-wal", "-shm"] {
        let from = with_suffix(path, side);
        if fs::symlink_metadata(&from).is_err() {
            continue;
        }
        let to = with_suffix(path, &format!("{suffix}{side}"));
        fs::rename(&from, &to).map_err(|source| IndexError::MoveAside { path: from, source })?;
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Whether the file on disk still matches the size and mtime the index holds.
///
/// shortcut: a rewrite that keeps both size and mtime looks unchanged, upgrade
/// when a tool in the vault restores mtimes.
fn unchanged_on_disk(vault: &Vault, path: &str, mtime: i64, size: i64) -> bool {
    fs::metadata(vault.root().join(path))
        .is_ok_and(|metadata| mtime_ns(&metadata) == mtime && metadata.len() as i64 == size)
}

fn insert_note(
    transaction: &rusqlite::Transaction<'_>,
    path: &str,
    content: &NoteContent,
    metadata: &fs::Metadata,
    resolver: &Resolver,
) -> Result<(), IndexError> {
    let split = frontmatter::split(&content.text);
    let data = split.frontmatter.as_ref().and_then(|block| {
        match frontmatter::parse(&content.text[block.yaml.clone()]) {
            Ok(data) => Some(data),
            Err(error) => {
                tracing::warn!(%error, note = path, "ignoring invalid frontmatter");
                None
            }
        }
    });
    let facts = markdown::parse_at(split.body, split.body_offset);
    let title = data
        .as_ref()
        .and_then(|data| data.title.clone())
        .or_else(|| facts.headings.first().map(|heading| heading.text.clone()))
        .unwrap_or_else(|| {
            Path::new(path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(path)
                .to_owned()
        });

    execute_cached(
        transaction,
        "INSERT INTO notes (path, title, hash, mtime_ns, size) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            path,
            title,
            content.hash.to_hex().to_string(),
            mtime_ns(metadata),
            metadata.len() as i64
        ],
    )?;
    let note_id = transaction.last_insert_rowid();

    for (ordinal, heading) in facts.headings.iter().enumerate() {
        execute_cached(
            transaction,
            "INSERT INTO headings (note_id, ordinal, level, text, start, end)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                note_id,
                ordinal as i64,
                heading.level,
                heading.text,
                heading.range.start as i64,
                heading.range.end as i64
            ],
        )?;
    }

    for (ordinal, link) in facts.links.iter().enumerate() {
        execute_cached(
            transaction,
            "INSERT INTO links (note_id, kind, ordinal, target, text, resolved_path, start, end)
             VALUES (?1, 'markdown', ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                note_id,
                ordinal as i64,
                link.destination,
                link.text,
                resolver.markdown(path, &link.destination),
                link.range.start as i64,
                link.range.end as i64
            ],
        )?;
    }
    for (ordinal, link) in facts.wikilinks.iter().enumerate() {
        execute_cached(
            transaction,
            "INSERT INTO links (note_id, kind, ordinal, target, text, resolved_path, start, end)
             VALUES (?1, 'wikilink', ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                note_id,
                ordinal as i64,
                link.target,
                link.alias,
                resolver.wikilink(&link.target),
                link.range.start as i64,
                link.range.end as i64
            ],
        )?;
    }

    if let Some(data) = &data {
        for tag in data.tags.iter().filter_map(|tag| normalized_tag(tag)) {
            insert_tag(transaction, note_id, tag)?;
        }
        insert_frontmatter(transaction, note_id, data)?;
    }
    for tag in &facts.tags {
        insert_tag(transaction, note_id, &tag.tag)?;
    }

    for (ordinal, task) in task::parse_at_with_facts(split.body, split.body_offset, &facts)
        .iter()
        .enumerate()
    {
        execute_cached(
            transaction,
            "INSERT INTO tasks (note_id, ordinal, status, title, start, end, title_start,
                                title_end, scheduled, due, priority)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                note_id,
                ordinal as i64,
                task.status.as_str(),
                task.title,
                task.range.start as i64,
                task.range.end as i64,
                task.title_range.start as i64,
                task.title_range.end as i64,
                task.metadata
                    .scheduled
                    .as_ref()
                    .map(|f| f.value.to_string()),
                task.metadata.due.as_ref().map(|f| f.value.to_string()),
                task.metadata.priority.as_ref().map(|f| f.value.as_str()),
            ],
        )?;
    }

    execute_cached(
        transaction,
        "INSERT INTO notes_fts (rowid, title, body) VALUES (?1, ?2, ?3)",
        params![note_id, title, split.body],
    )?;
    execute_cached(
        transaction,
        "INSERT INTO notes_fts_trigram (rowid, title, body) VALUES (?1, ?2, ?3)",
        params![note_id, title, split.body],
    )?;
    Ok(())
}

/// Run one statement from the connection's statement cache.
///
/// A rebuild runs these statements once per row, so parsing each SQL string once
/// instead of per row is most of the difference between a slow and a fast index.
fn execute_cached(
    transaction: &rusqlite::Transaction<'_>,
    sql: &str,
    params: impl rusqlite::Params,
) -> rusqlite::Result<usize> {
    transaction.prepare_cached(sql)?.execute(params)
}

/// Read one row through the statement cache.
fn query_cached<T, P, F>(
    transaction: &rusqlite::Transaction<'_>,
    sql: &str,
    params: P,
    map: F,
) -> rusqlite::Result<T>
where
    P: rusqlite::Params,
    F: FnOnce(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
{
    transaction.prepare_cached(sql)?.query_row(params, map)
}

fn delete_note(transaction: &rusqlite::Transaction<'_>, path: &str) -> rusqlite::Result<bool> {
    let id = query_cached(
        transaction,
        "SELECT id FROM notes WHERE path = ?1",
        [path],
        |row| row.get::<_, i64>(0),
    )
    .optional()?;
    match id {
        Some(id) => {
            delete_note_rows(transaction, id)?;
            Ok(true)
        }
        None => Ok(false),
    }
}

fn delete_note_rows(transaction: &rusqlite::Transaction<'_>, note_id: i64) -> rusqlite::Result<()> {
    execute_cached(
        transaction,
        "DELETE FROM notes_fts WHERE rowid = ?1",
        [note_id],
    )?;
    execute_cached(
        transaction,
        "DELETE FROM notes_fts_trigram WHERE rowid = ?1",
        [note_id],
    )?;
    execute_cached(transaction, "DELETE FROM notes WHERE id = ?1", [note_id])?;
    Ok(())
}

fn resolve_all_links(
    transaction: &rusqlite::Transaction<'_>,
    paths: &[String],
) -> Result<(), IndexError> {
    let resolver = Resolver::new(paths);
    let links = {
        let mut statement = transaction.prepare(
            "SELECT l.rowid, n.path, l.kind, l.target, l.resolved_path
             FROM links l JOIN notes n ON n.id = l.note_id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
            ))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for (rowid, source, kind, target, old) in links {
        let resolved = if kind == "markdown" {
            resolver.markdown(&source, &target)
        } else {
            resolver.wikilink(&target)
        };
        // Adding one note changes few links; an unchanged row is no write.
        if resolved == old.as_deref() {
            continue;
        }
        execute_cached(
            transaction,
            "UPDATE links SET resolved_path = ?1 WHERE rowid = ?2",
            params![resolved, rowid],
        )?;
    }
    Ok(())
}

fn search_table(
    connection: &Connection,
    sql: &str,
    query: &str,
    limit: i64,
) -> Result<Vec<SearchHit>, IndexError> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map(params![query, limit], |row| {
        Ok(SearchHit {
            path: row.get(0)?,
            title: row.get(1)?,
            snippet: row.get(2)?,
        })
    })?;
    rows.collect::<Result<_, _>>().map_err(IndexError::from)
}

fn query_paths(
    connection: &Connection,
    sql: &str,
    parameter: &str,
) -> Result<Vec<String>, IndexError> {
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map([parameter], |row| row.get(0))?;
    rows.collect::<Result<_, _>>().map_err(IndexError::from)
}

fn insert_tag(
    transaction: &rusqlite::Transaction<'_>,
    note_id: i64,
    tag: &str,
) -> rusqlite::Result<()> {
    execute_cached(
        transaction,
        "INSERT OR IGNORE INTO tags (note_id, tag) VALUES (?1, ?2)",
        params![note_id, tag],
    )?;
    Ok(())
}

fn insert_frontmatter(
    transaction: &rusqlite::Transaction<'_>,
    note_id: i64,
    data: &Frontmatter,
) -> rusqlite::Result<()> {
    let mut fields: Vec<(&str, Value)> = Vec::new();
    if let Some(title) = &data.title {
        fields.push(("title", Value::String(title.clone())));
    }
    if !data.tags.is_empty() {
        let tags: Vec<&str> = data
            .tags
            .iter()
            .filter_map(|tag| normalized_tag(tag))
            .collect();
        fields.push(("tags", json!(tags)));
    }
    if !data.aliases.is_empty() {
        fields.push(("aliases", json!(data.aliases)));
    }
    if let Some(created) = &data.created {
        fields.push(("created", Value::String(created.clone())));
    }
    if let Some(updated) = &data.updated {
        fields.push(("updated", Value::String(updated.clone())));
    }
    for (key, value) in &data.extra {
        fields.push((key.as_str(), value.clone()));
    }
    for (key, value) in fields {
        execute_cached(
            transaction,
            "INSERT OR REPLACE INTO frontmatter (note_id, key, value) VALUES (?1, ?2, ?3)",
            params![note_id, key, value.to_string()],
        )?;
    }
    Ok(())
}

fn normalized_tag(tag: &str) -> Option<&str> {
    let tag = tag.trim().trim_start_matches('#');
    (!tag.is_empty()).then_some(tag)
}

fn mtime_ns(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| i64::try_from(duration.as_nanos()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Quote every term so FTS5 syntax characters in user input cannot break the query.
fn match_query(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" AND "))
}

/// Maps link targets to vault paths so backlinks need no query-time resolution.
pub struct Resolver {
    /// Lowercase path without `.md`, or file stem, to vault path.
    by_name: BTreeMap<String, String>,
}

impl Resolver {
    /// Build from the vault's note paths.
    pub fn new(paths: &[String]) -> Self {
        let mut by_name = BTreeMap::new();
        for path in paths {
            let without_extension = path.strip_suffix(".md").unwrap_or(path);
            by_name
                .entry(without_extension.to_lowercase())
                .or_insert_with(|| path.clone());
            if let Some(stem) = Path::new(path).file_stem().and_then(|stem| stem.to_str()) {
                by_name
                    .entry(stem.to_lowercase())
                    .or_insert_with(|| path.clone());
            }
        }
        Self { by_name }
    }

    /// Resolve a wikilink target, ignoring `#heading` and `^block` suffixes.
    pub fn wikilink(&self, target: &str) -> Option<&str> {
        let target = target.split(['#', '^']).next().unwrap_or_default().trim();
        self.lookup(target)
    }

    /// Resolve a Markdown link destination relative to `source`; schemes and
    /// paths escaping the vault root resolve to `None`.
    pub fn markdown(&self, source: &str, destination: &str) -> Option<&str> {
        let destination = destination
            .split(['#', '?'])
            .next()
            .unwrap_or_default()
            .trim();
        if destination.is_empty() || has_scheme(destination) {
            return None;
        }
        // shortcut: only `%20` is decoded (what Obsidian writes for a space), upgrade
        // when notes link with other percent escapes.
        let decoded = destination.replace("%20", " ");
        let destination = decoded.as_str();
        let joined = match destination.strip_prefix('/') {
            Some(absolute) => PathBuf::from(absolute),
            None => Path::new(source).parent().map_or_else(
                || PathBuf::from(destination),
                |parent| parent.join(destination),
            ),
        };
        let normalized = normalize(&joined)?;
        self.lookup(normalized.to_str()?)
    }

    /// Rewrite links in `text` that resolve into `renamed`, returning the new text.
    ///
    /// `renamed` maps old vault paths to their new paths; `new` resolves the post-change
    /// vault so a bare wikilink stays bare only while the stem still lands on the same
    /// note. `source` is mapped through `renamed` first, so relative Markdown links in a
    /// moved note stay relative to its new folder. Links that cannot be located
    /// byte-for-byte, such as reference-style or escaped destinations, are left alone.
    pub fn rewrite_links(
        &self,
        new: &Resolver,
        source: &str,
        text: &str,
        renamed: &BTreeMap<String, String>,
    ) -> Option<String> {
        if renamed.is_empty() {
            return None;
        }
        let facts = markdown::parse(text);
        let new_source = renamed.get(source).map_or(source, String::as_str);
        let mut edits: Vec<(Range<usize>, String)> = Vec::new();

        for link in &facts.wikilinks {
            let Some(old) = self.wikilink(&link.target) else {
                continue;
            };
            let Some(target) = renamed.get(old) else {
                continue;
            };
            let (path, _) = split_link_suffix(&link.target, &['#', '^']);
            if path.is_empty() {
                continue;
            }
            let replacement = wiki_link_target(new, path, target);
            if replacement == path {
                continue;
            }
            let open = link.range.start + if link.embed { 3 } else { 2 };
            let Some(close) = link.range.end.checked_sub(2) else {
                continue;
            };
            let Some(inner) = text.get(open..close) else {
                continue;
            };
            let Some(start) = inner.find(path) else {
                continue;
            };
            edits.push((open + start..open + start + path.len(), replacement));
        }

        for link in &facts.links {
            let Some(old) = self.markdown(source, &link.destination) else {
                continue;
            };
            let target = renamed.get(old);
            // A moved note's untouched relative links still need their `../` depth
            // updated, even when the target itself did not move.
            if target.is_none() && new_source == source {
                continue;
            }
            let (path, suffix) = split_link_suffix(&link.destination, &['#', '?']);
            if path.is_empty() {
                continue;
            }
            let target = target.map_or(old, String::as_str);
            let mut replacement = markdown_link_target(new_source, path, target);
            // A link that spelled its spaces `%20` keeps doing so.
            if path.contains("%20") {
                replacement = replacement.replace(' ', "%20");
            }
            if replacement == path {
                continue;
            }
            let Some(raw) = text.get(link.range.clone()) else {
                continue;
            };
            let Some(open) = raw.rfind("](").map(|open| open + 2) else {
                continue;
            };
            let Some(destination) = raw.get(open..) else {
                continue;
            };
            let padding = destination.len() - destination.trim_start().len();
            // Angle-bracket, escaped or reference-style destinations are not rewritten.
            let Some(destination) = destination.get(padding..) else {
                continue;
            };
            if !destination.starts_with(link.destination.as_str()) {
                continue;
            }
            let start = link.range.start + open + padding;
            edits.push((
                start..start + link.destination.len(),
                format!("{replacement}{suffix}"),
            ));
        }

        if edits.is_empty() {
            return None;
        }
        edits.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
        let mut updated = text.to_owned();
        for (range, replacement) in edits {
            updated.replace_range(range, &replacement);
        }
        Some(updated)
    }

    fn lookup(&self, name: &str) -> Option<&str> {
        let name = name.strip_suffix(".md").unwrap_or(name);
        self.by_name.get(&name.to_lowercase()).map(String::as_str)
    }
}

/// Split a link target at its heading, block or query suffix.
fn split_link_suffix<'a>(target: &'a str, markers: &[char]) -> (&'a str, &'a str) {
    let end = target.find(markers).unwrap_or(target.len());
    (&target[..end], &target[end..])
}

/// The path part of a wikilink target after `old` became `target`.
fn wiki_link_target(new: &Resolver, old_path: &str, target: &str) -> String {
    let extension = old_path.ends_with(".md");
    let stem = target.strip_suffix(".md").unwrap_or(target);
    let path = if old_path.contains('/') {
        stem
    } else {
        // Keep `[[Stem]]` bare unless the renamed note would lose that name to
        // another note; then spell out the path that still resolves to it.
        let name = stem.rsplit('/').next().unwrap_or(stem);
        if new.wikilink(name) == Some(target) {
            name
        } else {
            stem
        }
    };
    if extension {
        format!("{path}.md")
    } else {
        path.to_owned()
    }
}

/// The destination of a Markdown link after `old` became `target`.
fn markdown_link_target(new_source: &str, old: &str, target: &str) -> String {
    let file = if old.ends_with(".md") {
        target.to_owned()
    } else {
        target.strip_suffix(".md").unwrap_or(target).to_owned()
    };
    if old.starts_with('/') {
        return format!("/{file}");
    }
    let parent = new_source.rsplit_once('/').map_or("", |(parent, _)| parent);
    relative_path(parent, &file)
}

/// A vault-relative path from `from_dir` to `target`, both `/`-separated.
fn relative_path(from_dir: &str, target: &str) -> String {
    let from: Vec<&str> = from_dir
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    let to: Vec<&str> = target.split('/').filter(|part| !part.is_empty()).collect();
    let common = from
        .iter()
        .zip(&to)
        .take_while(|(from, to)| from == to)
        .count();
    let mut parts: Vec<&str> = vec![".."; from.len() - common];
    parts.extend(&to[common..]);
    parts.join("/")
}

fn has_scheme(destination: &str) -> bool {
    destination.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
            })
    })
}

fn normalize(path: &Path) -> Option<PathBuf> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!normalized.as_os_str().is_empty()).then_some(normalized)
}

/// Errors from opening, rebuilding or querying the index.
#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error("index schema update failed: {}", migration_summary(.0))]
    Migration(#[from] rusqlite_migration::Error),
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error("failed to move the unusable index aside ({path}): {source}")]
    MoveAside {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// The migration error without the SQL it carries: the full statement is a whole
/// schema file and floods any message box.
fn migration_summary(error: &rusqlite_migration::Error) -> String {
    match error {
        rusqlite_migration::Error::RusqliteError { err, .. } => err.to_string(),
        other => other.to_string(),
    }
}

/// Whether a migration error means the file is bad rather than raced or busy.
fn error_is_unusable(error: &rusqlite_migration::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    match error {
        rusqlite_migration::Error::RusqliteError { err, .. } => matches!(
            err.sqlite_error_code(),
            Some(NotADatabase | DatabaseCorrupt)
        ),
        rusqlite_migration::Error::SpecifiedSchemaVersion(_)
        | rusqlite_migration::Error::InvalidUserVersion => true,
        _ => false,
    }
}

impl IndexError {
    /// Whether the file itself is bad (not a database, corrupt, or from an unsupported
    /// schema), as opposed to busy, locked or unreadable.
    fn is_unusable_file(&self) -> bool {
        use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
        match self {
            Self::Sql(error) => matches!(
                error.sqlite_error_code(),
                Some(NotADatabase | DatabaseCorrupt)
            ),
            Self::Migration(error) => error_is_unusable(error),
            _ => false,
        }
    }

    fn is_busy(&self) -> bool {
        use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked};
        let busy = |error: &rusqlite::Error| {
            matches!(
                error.sqlite_error_code(),
                Some(DatabaseBusy | DatabaseLocked)
            )
        };
        match self {
            Self::Sql(error) => busy(error),
            Self::Migration(rusqlite_migration::Error::RusqliteError { err, .. }) => busy(err),
            _ => false,
        }
    }

    /// A message safe to show in the UI: friendly when the index is busy, and never
    /// longer than a couple of lines whatever the driver put in the error.
    pub fn user_message(&self) -> String {
        const MAX: usize = 200;
        if self.is_busy() {
            return "The index is busy. Try again in a moment.".to_owned();
        }
        let text = self.to_string();
        match text.char_indices().nth(MAX) {
            Some((end, _)) => format!("{}…", text[..end].trim_end()),
            None => text,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fs;

    use tempfile::{TempDir, tempdir};

    use super::*;
    use crate::note;

    const DAILY: &str = include_str!("../tests/fixtures/obsidian/daily-note.md");
    const PLAIN: &str = include_str!("../tests/fixtures/obsidian/plain.md");
    const UNCLOSED: &str = include_str!("../tests/fixtures/obsidian/unclosed.md");

    fn fixture_vault() -> (TempDir, Vault) {
        let directory = tempdir().expect("temp dir");
        let root = directory.path().join("vault");
        let write = |relative: &str, text: &str| {
            let path = root.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("note directory");
            }
            fs::write(path, text).expect("write note");
        };

        write("daily-note.md", DAILY);
        write("plain.md", PLAIN);
        write("unclosed.md", UNCLOSED);
        write(
            "Home.md",
            "# Home\n\nSee [[Projects/Sic]] and [plain](plain.md).\n",
        );
        write(
            "Projects/Sic.md",
            "# Sic\n\nfn someVeryLongIdentifier() {}\n",
        );
        write(
            "long.md",
            &format!("{} needle {}", "filler ".repeat(500), "tail ".repeat(500)),
        );

        let vault = Vault::open(&root).expect("vault");
        (directory, vault)
    }

    fn open_index(directory: &TempDir) -> (PathBuf, Index) {
        let path = directory.path().join("index.sqlite3");
        let index = Index::open(&path).expect("index");
        (path, index)
    }

    fn version(index: &Index) -> i64 {
        index
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("schema version")
    }

    #[test]
    fn a_non_database_index_file_is_moved_aside_and_replaced() {
        let directory = tempdir().expect("temp dir");
        let path = directory.path().join("index.sqlite3");
        fs::write(
            &path,
            b"this is definitely not a sqlite database, just text padding",
        )
        .expect("garbage index");

        let index = Index::open(&path).expect("fresh index after move aside");

        assert!(index.note_paths().expect("paths").is_empty());
        assert_eq!(
            fs::read(directory.path().join("index.sqlite3.corrupt")).expect("kept copy"),
            b"this is definitely not a sqlite database, just text padding"
        );
    }

    #[test]
    fn a_second_corrupt_index_does_not_overwrite_the_first_copy() {
        let directory = tempdir().expect("temp dir");
        let path = directory.path().join("index.sqlite3");
        fs::write(directory.path().join("index.sqlite3.corrupt"), b"first").expect("old copy");
        fs::write(
            &path,
            b"second garbage that is not sqlite either, padded out",
        )
        .expect("garbage index");

        Index::open(&path).expect("fresh index");

        assert_eq!(
            fs::read(directory.path().join("index.sqlite3.corrupt")).expect("first"),
            b"first"
        );
        assert!(directory.path().join("index.sqlite3.corrupt.1").exists());
    }

    #[test]
    fn a_busy_database_is_not_treated_as_corrupt() {
        let busy = IndexError::Sql(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            None,
        ));
        let corrupt = IndexError::Sql(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_NOTADB),
            None,
        ));
        assert!(!busy.is_unusable_file());
        assert!(corrupt.is_unusable_file());
    }

    #[test]
    fn rebuild_skips_a_note_that_cannot_be_read() {
        let (directory, vault) = fixture_vault();
        fs::write(vault.root().join("bad.md"), [0xff, 0xfe, 0xfd]).expect("invalid utf-8 note");
        let (_, mut index) = open_index(&directory);

        let indexed = index
            .rebuild(&vault)
            .expect("rebuild survives one bad note");

        let paths = index.note_paths().expect("paths");
        assert_eq!(indexed, paths.len());
        assert!(paths.contains(&"Home.md".to_owned()));
        assert!(!paths.contains(&"bad.md".to_owned()));
    }

    #[test]
    fn rescan_and_sync_paths_skip_a_note_that_cannot_be_read() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");
        fs::write(vault.root().join("bad.md"), [0xff, 0xfe]).expect("bad note");
        fs::write(vault.root().join("new.md"), "# New\n").expect("good note");

        let stats = index.rescan(&vault).expect("rescan survives one bad note");
        assert_eq!(stats.indexed, 1);
        index
            .sync_paths(&vault, &["bad.md".to_owned(), "new.md".to_owned()])
            .expect("sync survives one bad note");
        assert!(index.note("new.md").expect("lookup").is_some());
        assert!(index.note("bad.md").expect("lookup").is_none());
    }

    #[test]
    fn migration_drops_the_old_task_metadata() {
        use rusqlite_migration::{M, Migrations};

        let mut connection = Connection::open_in_memory().expect("connection");
        let old = Migrations::new(vec![
            M::up(SCHEMA),
            M::up(TASKS_SCHEMA),
            M::up(SYNC_STATE_SCHEMA),
        ]);
        old.to_version(&mut connection, 3).expect("old schema");
        connection
            .execute(
                "INSERT INTO notes (id, path, title, hash, mtime_ns, size)
                 VALUES (1, 'x.md', 'x', 'h', 0, 0)",
                [],
            )
            .expect("old note");
        connection
            .execute(
                "INSERT INTO tasks (note_id, ordinal, status, title, start, end, title_start,
                                    title_end, project, repo, follow_up)
                 VALUES (1, 0, 'todo', 'old', 0, 1, 0, 0, 'M3', 'sic', '#1')",
                [],
            )
            .expect("old row");

        migrations().to_latest(&mut connection).expect("migrate");

        let columns = dump_table(&connection, "SELECT name FROM pragma_table_info('tasks')");
        assert!(!columns.iter().any(|column| column == "project"));
        assert!(!columns.iter().any(|column| column == "repo"));
        assert!(!columns.iter().any(|column| column == "follow_up"));
        let indexes = dump_table(
            &connection,
            "SELECT name FROM sqlite_master WHERE type = 'index' AND name = 'tasks_project'",
        );
        assert!(indexes.is_empty());
    }

    #[test]
    fn migration_makes_the_next_rescan_re_read_every_note() {
        use rusqlite_migration::{M, Migrations};

        let directory = tempdir().expect("temp dir");
        let vault_root = directory.path().join("vault");
        fs::create_dir(&vault_root).expect("vault dir");
        fs::write(vault_root.join("a.md"), "- [ ] pay due:2026-12-14\n").expect("note");
        let vault = Vault::open(&vault_root).expect("vault");
        let path = directory.path().join("index.sqlite3");

        // An index written before the migration holds the note without its due date.
        {
            let mut connection = Connection::open(&path).expect("connection");
            Migrations::new(vec![
                M::up(SCHEMA),
                M::up(TASKS_SCHEMA),
                M::up(SYNC_STATE_SCHEMA),
                M::up(TASKS_DROP_METADATA),
            ])
            .to_latest(&mut connection)
            .expect("old schema");
        }
        {
            let mut index = Index::open(&path).expect("open before reread");
            index.rescan(&vault).expect("first scan");
            index
                .connection
                .execute("UPDATE tasks SET due = NULL", [])
                .expect("simulate the old parser");
        }
        {
            // Reopening at the current version changes nothing; a plain rescan
            // still sees the note as unchanged.
            let mut index = Index::open(&path).expect("reopen");
            index.rescan(&vault).expect("rescan");
            let due: Option<String> = index
                .connection
                .query_row("SELECT due FROM tasks", [], |row| row.get(0))
                .expect("task");
            assert_eq!(due, None);
        }
        {
            let connection = Connection::open(&path).expect("connection");
            connection
                .execute_batch(TASKS_REREAD)
                .expect("run the migration body");
            drop(connection);
            let mut index = Index::open(&path).expect("reopen");
            index.rescan(&vault).expect("rescan after migration");
            let due: Option<String> = index
                .connection
                .query_row("SELECT due FROM tasks", [], |row| row.get(0))
                .expect("task");
            assert_eq!(due.as_deref(), Some("2026-12-14"));
        }
    }

    #[test]
    fn index_waits_for_a_concurrent_writer() {
        let index = Index::open_in_memory().expect("index");
        let timeout: i64 = index
            .connection
            .query_row("PRAGMA busy_timeout", [], |row| row.get(0))
            .expect("busy timeout");

        assert_eq!(timeout, 5_000);
    }

    #[test]
    fn concurrent_first_opens_do_not_report_a_locked_database() {
        let dir = tempdir().expect("dir");
        let path = dir.path().join("index.db");
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || Index::open(&path).map(|_| ()))
            })
            .collect();
        for handle in handles {
            handle.join().expect("thread").expect("open");
        }
    }

    #[test]
    fn migration_errors_do_not_carry_the_schema_sql() {
        let error = IndexError::Migration(rusqlite_migration::Error::RusqliteError {
            query: "CREATE TABLE x (".repeat(500),
            err: rusqlite::Error::InvalidQuery,
        });
        assert!(error.to_string().len() < 200, "{error}");
    }

    #[test]
    fn user_message_is_short_and_friendly_when_busy() {
        let long = IndexError::Vault(VaultError::Io {
            action: "read",
            path: "x".repeat(1000).into(),
            source: std::io::Error::other("y".repeat(1000)),
        });
        assert!(long.user_message().chars().count() <= 201);

        let busy = IndexError::Sql(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            None,
        ));
        assert_eq!(
            busy.user_message(),
            "The index is busy. Try again in a moment."
        );
    }

    fn dump(index: &Index) -> Vec<String> {
        [
            "SELECT id, path, title, hash, mtime_ns, size FROM notes ORDER BY path",
            "SELECT n.path, h.ordinal, h.level, h.text, h.start, h.end
             FROM headings h JOIN notes n ON n.id = h.note_id
             ORDER BY n.path, h.ordinal",
            "SELECT n.path, l.kind, l.ordinal, l.target, coalesce(l.text, ''),
                    coalesce(l.resolved_path, ''), l.start, l.end
             FROM links l JOIN notes n ON n.id = l.note_id
             ORDER BY n.path, l.kind, l.ordinal",
            "SELECT n.path, t.tag FROM tags t JOIN notes n ON n.id = t.note_id
             ORDER BY n.path, t.tag",
            "SELECT n.path, f.key, f.value FROM frontmatter f JOIN notes n ON n.id = f.note_id
             ORDER BY n.path, f.key",
            "SELECT n.path, t.ordinal, t.status, t.title, t.start, t.end, t.title_start,
                    t.title_end, coalesce(t.scheduled, ''), coalesce(t.due, ''),
                    coalesce(t.priority, '')
             FROM tasks t JOIN notes n ON n.id = t.note_id ORDER BY n.path, t.ordinal",
            "SELECT rowid FROM notes_fts ORDER BY rowid",
            "SELECT rowid FROM notes_fts_trigram ORDER BY rowid",
        ]
        .into_iter()
        .flat_map(|sql| dump_table(&index.connection, sql))
        .collect()
    }

    fn dump_table(connection: &Connection, sql: &str) -> Vec<String> {
        let mut statement = connection.prepare(sql).expect("prepare dump");
        let columns = statement.column_count();
        let rows = statement
            .query_map([], |row| {
                let mut values = Vec::with_capacity(columns);
                for column in 0..columns {
                    values.push(match row.get_ref(column)? {
                        rusqlite::types::ValueRef::Null => "NULL".to_owned(),
                        rusqlite::types::ValueRef::Integer(value) => value.to_string(),
                        rusqlite::types::ValueRef::Real(value) => value.to_string(),
                        rusqlite::types::ValueRef::Text(value) => {
                            String::from_utf8_lossy(value).into_owned()
                        }
                        rusqlite::types::ValueRef::Blob(value) => format!("{value:?}"),
                    });
                }
                Ok(values.join("|"))
            })
            .expect("query dump");
        rows.map(|row| row.expect("dump row")).collect()
    }

    #[test]
    fn index_migrations_run_on_empty_and_existing_files() {
        let directory = tempdir().expect("temp dir");
        let path = directory.path().join("index.sqlite3");

        {
            let index = Index::open(&path).expect("create index");
            assert_eq!(version(&index), 5);
        }
        {
            let index = Index::open(&path).expect("reopen index");
            assert_eq!(version(&index), 5);
        }
    }

    #[test]
    fn index_sync_state_survives_rebuild_and_rescan() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");
        let record = SyncStateRecord {
            path: "plain.md".to_owned(),
            local_hash: "abc".to_owned(),
            remote_etag: "\"etag\"".to_owned(),
            base: b"# plain\n".to_vec(),
            synced_at: "2026-11-26T03:00:00Z".to_owned(),
        };
        index.put_sync_state(&record).expect("put state");
        assert_eq!(
            index.sync_state("plain.md").expect("get state"),
            Some(record.clone())
        );

        index.rescan(&vault).expect("rescan");
        assert_eq!(
            index.sync_state("plain.md").expect("state after rescan"),
            Some(record.clone())
        );
        index.rebuild(&vault).expect("rebuild again");
        assert_eq!(index.sync_states().expect("all state"), [record]);

        index.remove_sync_state("plain.md").expect("remove state");
        assert_eq!(index.sync_state("plain.md").expect("gone"), None);
        assert!(index.sync_states().expect("empty").is_empty());
    }

    #[test]
    fn index_rebuild_is_deterministic_and_survives_deletion() {
        let (directory, vault) = fixture_vault();
        let (path, mut index) = open_index(&directory);

        assert_eq!(index.rebuild(&vault).expect("first rebuild"), 6);
        let first = dump(&index);
        assert_eq!(index.rebuild(&vault).expect("second rebuild"), 6);
        assert_eq!(first, dump(&index));

        drop(index);
        for suffix in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{suffix}", path.display()));
        }
        let mut index = Index::open(&path).expect("reopen after deletion");
        assert_eq!(index.rebuild(&vault).expect("rebuild after deletion"), 6);
        assert_eq!(first, dump(&index));
    }

    #[test]
    fn index_queries_match_parser_facts() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");

        let daily = index.note("daily-note.md").expect("query").expect("note");
        assert_eq!(daily.title, "Daily note");
        assert_eq!(daily.hash.len(), 64);
        assert_eq!(
            index.notes_by_title("daily note").expect("title"),
            ["daily-note.md"]
        );
        assert_eq!(
            index.note("plain.md").expect("query").expect("note").title,
            "Plain note"
        );

        let parsed = note::parse(DAILY).expect("parse fixture");
        for tag in &parsed.facts.tags {
            assert_eq!(
                index.notes_with_tag(&tag.tag).expect("body tag"),
                ["daily-note.md"],
                "tag {}",
                tag.tag
            );
        }
        for tag in &parsed.frontmatter.as_ref().expect("frontmatter").tags {
            assert_eq!(
                index.notes_with_tag(tag).expect("frontmatter tag"),
                ["daily-note.md"],
                "tag {tag}"
            );
        }
        assert_eq!(
            index.notes_with_tag("work/deep").expect("tag"),
            ["daily-note.md"]
        );
        assert!(index.notes_with_tag("missing").expect("tag").is_empty());

        let outgoing = index.outgoing("daily-note.md").expect("outgoing");
        let resolved: Vec<_> = outgoing
            .iter()
            .filter_map(|link| link.resolved_path.as_deref())
            .collect();
        assert!(resolved.contains(&"Home.md"), "{resolved:?}");
        assert!(resolved.contains(&"Projects/Sic.md"), "{resolved:?}");
        assert_eq!(
            index.backlinks("Home.md").expect("backlinks"),
            ["daily-note.md"]
        );
        assert_eq!(
            index.backlinks("Projects/Sic.md").expect("backlinks"),
            ["Home.md", "daily-note.md"]
        );
        assert_eq!(index.backlinks("plain.md").expect("backlinks"), ["Home.md"]);
    }

    #[test]
    fn frontmatter_query_matches_scalar_strings_case_insensitively() {
        let directory = tempdir().expect("temp dir");
        let root = directory.path().join("vault");
        fs::create_dir_all(&root).expect("vault dir");
        fs::write(
            root.join("project.md"),
            "---\ntype: Project\nstatus: active\n---\n",
        )
        .expect("project");
        fs::write(root.join("note.md"), "---\ntype: note\n---\n").expect("note");
        fs::write(root.join("plain.md"), "# Plain\n").expect("plain");
        fs::write(root.join("list.md"), "---\ntype: [project]\n---\n").expect("list");

        let vault = Vault::open(&root).expect("vault");
        let mut index = Index::open_in_memory().expect("index");
        index.rebuild(&vault).expect("rebuild");

        assert_eq!(
            index
                .notes_with_frontmatter("type", "project")
                .expect("query"),
            ["project.md"]
        );
        assert_eq!(
            index.notes_with_frontmatter("type", "note").expect("query"),
            ["note.md"]
        );
        assert!(
            index
                .notes_with_frontmatter("status", "missing")
                .expect("query")
                .is_empty()
        );
    }

    #[test]
    fn frontmatter_query_ignores_whitespace_around_a_scalar() {
        let directory = tempdir().expect("temp dir");
        let root = directory.path().join("vault");
        fs::create_dir_all(&root).expect("vault dir");
        fs::write(root.join("spaced.md"), "---\ntype: \" Project \"\n---\n").expect("spaced");

        let vault = Vault::open(&root).expect("vault");
        let mut index = Index::open_in_memory().expect("index");
        index.rebuild(&vault).expect("rebuild");

        assert_eq!(
            index
                .notes_with_frontmatter("type", "project")
                .expect("query"),
            ["spaced.md"]
        );
    }

    #[test]
    fn index_search_finds_words_identifiers_and_substrings() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");

        let hits = index.search("someVeryLongIdentifier", 10).expect("search");
        assert_eq!(hits[0].path, "Projects/Sic.md");
        assert!(hits[0].snippet.contains("someVeryLongIdentifier"));

        let hits = index.search("LongIdent", 10).expect("substring search");
        assert_eq!(hits[0].path, "Projects/Sic.md");

        let hits = index.search("needle", 10).expect("search");
        assert_eq!(hits[0].path, "long.md");
        assert!(hits[0].snippet.contains("needle"));
        assert!(
            hits[0].snippet.split_whitespace().count() <= 40,
            "snippet is not bounded: {}",
            hits[0].snippet
        );

        assert_eq!(index.search("needle", 1).expect("limited search").len(), 1);
        assert!(index.search("no-such-word", 10).expect("search").is_empty());
        assert!(index.search("   ", 10).expect("empty search").is_empty());
    }

    #[test]
    fn index_deleted_notes_disappear() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");
        assert!(index.note("daily-note.md").expect("query").is_some());

        fs::remove_file(vault.root().join("daily-note.md")).expect("delete note");
        index.rebuild(&vault).expect("rebuild");

        assert!(index.note("daily-note.md").expect("query").is_none());
        assert!(index.notes_with_tag("work/deep").expect("tag").is_empty());
        assert!(index.backlinks("Home.md").expect("backlinks").is_empty());
        assert!(
            index
                .search("Daily", 10)
                .expect("search")
                .iter()
                .all(|hit| hit.path != "daily-note.md")
        );
    }

    #[test]
    fn index_tasks_filter_by_status_and_due() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        let tasks = "- [ ] open task 📅 2026-11-25 project: M3 repo: sic\n\
                     - [x] done task project: M3\n\
                     - [ ] other repo: other\n";
        fs::write(vault.root().join("tasks.md"), tasks).expect("write tasks");
        index.rebuild(&vault).expect("rebuild");

        let all = index.tasks(&TaskQuery::default()).expect("tasks");
        assert_eq!(all.len(), 5, "{all:#?}");
        assert!(
            all.iter()
                .any(|task| task.title == "task one" && task.status == "todo"),
            "{all:#?}"
        );
        let text = fs::read_to_string(vault.root().join("tasks.md")).expect("read tasks");
        for task in all.iter().filter(|task| task.path == "tasks.md") {
            assert!(text.is_char_boundary(task.start) && text.is_char_boundary(task.end));
            assert!(!text[task.start..task.end].is_empty());
            assert!(!text[task.title_start..task.title_end].is_empty());
        }

        let todo = TaskQuery {
            status: Some(TaskStatus::Todo),
            ..TaskQuery::default()
        };
        assert_eq!(index.tasks(&todo).expect("todo").len(), 3);

        let done = TaskQuery {
            status: Some(TaskStatus::Done),
            ..TaskQuery::default()
        };
        assert_eq!(index.tasks(&done).expect("done").len(), 2);

        assert_eq!(all.len(), 5, "{all:#?}");
        assert_eq!(
            all.iter()
                .filter(|task| task.path == "tasks.md")
                .map(|task| task.title.as_str())
                .collect::<Vec<_>>(),
            ["open task", "done task", "other"],
            "old metadata stays stripped from titles"
        );

        let due = TaskQuery {
            due_on_or_before: Some("2026-11-25".to_owned()),
            ..TaskQuery::default()
        };
        assert_eq!(index.tasks(&due).expect("due").len(), 1);

        fs::write(vault.root().join("tasks.md"), "- [ ] replacement\n").expect("edit tasks");
        index
            .sync_paths(&vault, &["tasks.md".to_owned()])
            .expect("sync tasks");
        let all = index.tasks(&TaskQuery::default()).expect("after sync");
        assert_eq!(all.len(), 3, "{all:#?}");
        assert!(all.iter().any(|task| task.title == "replacement"));

        fs::remove_file(vault.root().join("tasks.md")).expect("delete tasks");
        index
            .sync_paths(&vault, &["tasks.md".to_owned()])
            .expect("sync delete");
        let all = index.tasks(&TaskQuery::default()).expect("after delete");
        assert_eq!(all.len(), 2, "{all:#?}");
        assert!(all.iter().all(|task| task.path != "tasks.md"));
    }

    fn note_id(index: &Index, path: &str) -> i64 {
        index
            .connection
            .query_row("SELECT id FROM notes WHERE path = ?1", [path], |row| {
                row.get(0)
            })
            .expect("note id")
    }

    fn fts_count(index: &Index) -> i64 {
        index
            .connection
            .query_row("SELECT count(*) FROM notes_fts", [], |row| row.get(0))
            .expect("fts count")
    }

    #[test]
    fn a_new_mtime_on_the_same_text_updates_the_row_without_reindexing() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");
        let id = note_id(&index, "plain.md");
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        fs::File::options()
            .write(true)
            .open(vault.root().join("plain.md"))
            .expect("open note")
            .set_times(fs::FileTimes::new().set_modified(old))
            .expect("touch");

        let stats = index
            .sync_paths(&vault, &["plain.md".to_owned()])
            .expect("touched sync");
        assert_eq!(stats.unchanged, 1);
        assert_eq!(note_id(&index, "plain.md"), id, "same text kept its rows");
        let record = index.note("plain.md").expect("query").expect("row");
        assert_eq!(record.mtime_ns, 1_600_000_000 * 1_000_000_000);
    }

    #[test]
    fn index_sync_paths_updates_changed_notes_and_skips_unchanged_bytes() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");
        let id = note_id(&index, "plain.md");

        let stats = index
            .sync_paths(&vault, &["plain.md".to_owned()])
            .expect("unchanged sync");
        assert_eq!(
            stats,
            SyncStats {
                indexed: 0,
                unchanged: 1,
                removed: 0
            }
        );
        assert_eq!(
            note_id(&index, "plain.md"),
            id,
            "unchanged save rewrote rows"
        );

        fs::write(
            vault.root().join("plain.md"),
            "## Plain note\n\nA fresh needle.\n",
        )
        .expect("edit note");
        let stats = index
            .sync_paths(&vault, &["plain.md".to_owned()])
            .expect("changed sync");
        assert_eq!(
            stats,
            SyncStats {
                indexed: 1,
                unchanged: 0,
                removed: 0
            }
        );
        assert_eq!(
            index.search("fresh", 10).expect("search")[0].path,
            "plain.md"
        );
        assert!(index.search("real-tag", 10).expect("old tag").is_empty());
    }

    #[test]
    fn index_sync_paths_removes_deleted_and_renamed_notes_without_stale_fts() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");

        fs::remove_file(vault.root().join("daily-note.md")).expect("delete note");
        let stats = index
            .sync_paths(&vault, &["daily-note.md".to_owned()])
            .expect("delete sync");
        assert_eq!(stats.removed, 1);
        assert!(index.note("daily-note.md").expect("note").is_none());
        assert!(
            index
                .search("journal", 10)
                .expect("search")
                .iter()
                .all(|hit| hit.path != "daily-note.md")
        );

        fs::rename(
            vault.root().join("Projects/Sic.md"),
            vault.root().join("Projects/Renamed.md"),
        )
        .expect("rename note");
        let stats = index
            .sync_paths(
                &vault,
                &[
                    "Projects/Sic.md".to_owned(),
                    "Projects/Renamed.md".to_owned(),
                ],
            )
            .expect("rename sync");
        assert_eq!(
            stats,
            SyncStats {
                indexed: 1,
                unchanged: 0,
                removed: 1
            }
        );
        assert!(index.note("Projects/Sic.md").expect("old").is_none());
        assert!(index.note("Projects/Renamed.md").expect("new").is_some());
        assert!(
            index
                .backlinks("Projects/Sic.md")
                .expect("links")
                .is_empty()
        );
        assert_eq!(
            index.search("someVeryLongIdentifier", 10).expect("search")[0].path,
            "Projects/Renamed.md"
        );
        assert_eq!(
            fts_count(&index),
            index.note_paths().expect("paths").len() as i64
        );
    }

    #[test]
    fn index_rescan_diffs_changes_without_a_watcher() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");

        fs::write(vault.root().join("plain.md"), "## Plain note\n\nedited\n").expect("edit");
        fs::write(vault.root().join("added.md"), "# Added\n\nnew body\n").expect("add");
        fs::remove_file(vault.root().join("unclosed.md")).expect("delete");

        let stats = index.rescan(&vault).expect("rescan");
        assert_eq!(
            stats,
            SyncStats {
                indexed: 2,
                unchanged: 4,
                removed: 1
            }
        );
        assert!(index.note("unclosed.md").expect("deleted").is_none());
        assert!(index.note("added.md").expect("added").is_some());
        assert_eq!(index.search("new", 10).expect("search")[0].path, "added.md");

        let stats = index.rescan(&vault).expect("second rescan");
        assert_eq!(
            stats,
            SyncStats {
                indexed: 0,
                unchanged: 6,
                removed: 0
            }
        );
    }

    #[test]
    fn index_rescan_trusts_mtime_but_a_watcher_event_reads_the_note() {
        let (directory, vault) = fixture_vault();
        let path = vault.root().join("plain.md");
        fs::write(&path, "## Plain note\n").expect("write");
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");

        // Same length and the mtime put back, so only the bytes differ.
        let original = fs::metadata(&path).expect("metadata");
        fs::write(&path, "## Plain line\n").expect("edit");
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("open")
            .set_times(fs::FileTimes::new().set_modified(original.modified().expect("mtime")))
            .expect("restore mtime");

        // A rescan trusts size and mtime: one stat per note instead of a read.
        let stats = index.rescan(&vault).expect("rescan");
        assert_eq!(stats.indexed, 0);
        assert_eq!(
            index.note("plain.md").expect("note").expect("row").title,
            "Plain note"
        );

        // A watcher event names the path that changed, so it is always re-read.
        let stats = index
            .sync_paths(&vault, &["plain.md".to_owned()])
            .expect("sync");
        assert_eq!(stats.indexed, 1);
        assert_eq!(
            index.note("plain.md").expect("note").expect("row").title,
            "Plain line"
        );
    }

    #[test]
    fn rewrite_links_updates_wikilinks_and_markdown_destinations() {
        let old_paths = vec![
            "alpha.md".to_owned(),
            "folder/beta.md".to_owned(),
            "gamma.md".to_owned(),
        ];
        let old = Resolver::new(&old_paths);
        let mut renamed = BTreeMap::new();
        renamed.insert("alpha.md".to_owned(), "renamed.md".to_owned());
        let new = Resolver::new(&[
            "folder/beta.md".to_owned(),
            "gamma.md".to_owned(),
            "renamed.md".to_owned(),
        ]);

        let text = "[[alpha]] [[Alpha|alias]] ![[alpha#Heading]] [[alpha.md]]\n\
                    [[folder/beta]] [a](../alpha.md) [b](/alpha.md) [c](alpha.md)\n\
                    [same](../folder/beta.md) [web](https://example.com/alpha.md)\n";
        let updated = old
            .rewrite_links(&new, "folder/beta.md", text, &renamed)
            .expect("links changed");

        assert_eq!(
            updated,
            "[[renamed]] [[renamed|alias]] ![[renamed#Heading]] [[renamed.md]]\n\
             [[folder/beta]] [a](../renamed.md) [b](/renamed.md) [c](alpha.md)\n\
             [same](../folder/beta.md) [web](https://example.com/alpha.md)\n"
        );

        // A root note keeps a root-relative destination relative.
        assert_eq!(
            old.rewrite_links(
                &new,
                "gamma.md",
                "[one](alpha.md) [two](alpha.md#H)",
                &renamed
            )
            .expect("links changed"),
            "[one](renamed.md) [two](renamed.md#H)"
        );
        assert_eq!(
            old.rewrite_links(&new, "gamma.md", "[[folder/beta]]", &renamed),
            None
        );
    }

    #[test]
    fn percent_encoded_spaces_resolve_and_survive_a_rename() {
        let old = Resolver::new(&["My Note.md".to_owned(), "gamma.md".to_owned()]);
        assert_eq!(old.markdown("gamma.md", "My%20Note.md"), Some("My Note.md"));
        assert_eq!(
            old.markdown("gamma.md", "My%20Note.md#Top"),
            Some("My Note.md")
        );

        let mut renamed = BTreeMap::new();
        renamed.insert("My Note.md".to_owned(), "Your Note.md".to_owned());
        let new = Resolver::new(&["Your Note.md".to_owned(), "gamma.md".to_owned()]);
        assert_eq!(
            old.rewrite_links(&new, "gamma.md", "[x](My%20Note.md)", &renamed)
                .as_deref(),
            Some("[x](Your%20Note.md)")
        );
    }

    #[test]
    fn rewrite_links_handles_a_renamed_folder() {
        let old_paths = vec![
            "course/index.md".to_owned(),
            "course/notes.md".to_owned(),
            "guide.md".to_owned(),
            "index.md".to_owned(),
            "other/notes.md".to_owned(),
        ];
        let old = Resolver::new(&old_paths);
        let mut renamed = BTreeMap::new();
        renamed.insert(
            "course/index.md".to_owned(),
            "archive/course/index.md".to_owned(),
        );
        renamed.insert(
            "course/notes.md".to_owned(),
            "archive/course/notes.md".to_owned(),
        );
        let new = Resolver::new(&[
            "archive/course/index.md".to_owned(),
            "archive/course/notes.md".to_owned(),
            "guide.md".to_owned(),
            "index.md".to_owned(),
            "other/notes.md".to_owned(),
        ]);

        let text = "[[course/notes]] [[notes]] [sibling](notes.md) [root](/course/notes.md) \
                    [guide](../guide.md)";
        let updated = old
            .rewrite_links(&new, "course/index.md", text, &renamed)
            .expect("links changed");

        // `[[notes]]` still resolves to the moved note, so it stays bare; the relative
        // guide link gains one `..` because the source moved down a level.
        assert_eq!(
            updated,
            "[[archive/course/notes]] [[notes]] [sibling](notes.md) \
             [root](/archive/course/notes.md) [guide](../../guide.md)"
        );
    }

    #[test]
    fn index_sync_resolves_links_after_a_target_appears() {
        let (directory, vault) = fixture_vault();
        fs::write(vault.root().join("Home.md"), "# Home\n\nSee [[Target]].\n").expect("home");
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");
        assert!(index.backlinks("Target.md").expect("backlinks").is_empty());

        fs::write(vault.root().join("Target.md"), "# Target\n").expect("new target");
        let stats = index
            .sync_paths(&vault, &["Target.md".to_owned()])
            .expect("sync");
        assert_eq!(stats.indexed, 1);
        assert_eq!(
            index.backlinks("Target.md").expect("backlinks"),
            ["Home.md"]
        );
    }

    #[test]
    fn index_rebuild_skips_an_unreadable_note_and_keeps_the_rest() {
        let (directory, vault) = fixture_vault();
        let (_, mut index) = open_index(&directory);
        index.rebuild(&vault).expect("rebuild");
        let before = dump(&index);

        fs::write(vault.root().join("broken.md"), [0xff, 0xfe]).expect("write broken note");
        index
            .rebuild(&vault)
            .expect("rebuild skips the broken note");
        assert_eq!(before, dump(&index));
    }
}
