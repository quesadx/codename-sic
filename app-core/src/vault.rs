//! Vault discovery and safe note I/O.
//!
//! A vault is a plain folder of Markdown files. This module never writes outside
//! that folder and never rewrites a note without going through the atomic write
//! path.

use crate::fs::{self, File, OpenOptions};
use std::ffi::{OsStr, OsString};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};

/// A note's text plus the hash of the exact bytes that were read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoteContent {
    pub text: String,
    pub hash: blake3::Hash,
}

/// The notes and folders of a vault, both sorted, from one directory walk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VaultEntries {
    pub notes: Vec<String>,
    /// `.svg` files ksic wrote (D-0059), sorted. Any other `.svg` is a plain image.
    pub drawings: Vec<String>,
    pub folders: Vec<String>,
    /// Folders that hold a `.git`, sorted. The vault root is never listed, and the
    /// walk still descends into them: a repository's notes belong to the vault.
    pub repos: Vec<String>,
}

/// The root folder that holds calendar events as `.ics` files.
const PLUMBING_CALENDAR: &str = "calendar";

/// The root folder that holds ksic's own state. The dotfile rule already skips it;
/// naming it keeps it hidden if that rule ever changes.
const PLUMBING_STATE: &str = ".ksic";

/// Where [`Vault::trash`] moves removed entries, matching Obsidian's vault-local bin.
const TRASH_DIR: &str = ".trash";

/// The largest note [`Vault::read_note`] will read, in bytes.
pub const MAX_NOTE_BYTES: u64 = 64 * 1024 * 1024;

/// An opened vault. The root is canonicalized, so all operations compare real paths.
#[derive(Clone, Debug)]
pub struct Vault {
    root: PathBuf,
}

impl Vault {
    /// Open an existing vault folder.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, VaultError> {
        let path = path.into();
        let metadata = fs::metadata(&path).map_err(|source| match source.kind() {
            io::ErrorKind::NotFound => VaultError::NotFound(path.clone()),
            _ => VaultError::Io {
                action: "inspect vault",
                path: path.clone(),
                source,
            },
        })?;
        if !metadata.is_dir() {
            return Err(VaultError::NotADirectory(path));
        }
        let root = fs::canonicalize(&path).map_err(|source| VaultError::Io {
            action: "canonicalize vault",
            path,
            source,
        })?;
        Ok(Self { root })
    }

    /// Create a vault folder if needed, then open it.
    pub fn create(path: impl Into<PathBuf>) -> Result<Self, VaultError> {
        let path = path.into();
        if let Err(source) = fs::create_dir_all(&path) {
            if crate::fs::is_file(&path) {
                return Err(VaultError::NotADirectory(path));
            }
            return Err(VaultError::Io {
                action: "create vault",
                path,
                source,
            });
        }
        Self::open(path)
    }

    /// Canonical vault root.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// List notes and folders in one walk, each as sorted, `/`-separated paths.
    ///
    /// `.git`, `.obsidian` and `target` are skipped, as are `.gitignore` matches. So
    /// are ksic's own root `calendar/` and `.ksic/` folders, which are plumbing.
    /// Dotfiles elsewhere are skipped too, matching Obsidian's file browser, and
    /// symlinked entries are not followed or listed. An empty folder is listed so
    /// the sidebar can show it before it holds a note.
    ///
    /// The list is sorted, which callers may rely on for binary search.
    // shortcut: non-UTF-8 note names are omitted, upgrade when paths leave `String`.
    pub fn list_entries(&self) -> Result<VaultEntries, VaultError> {
        let mut entries = VaultEntries::default();
        self.walk(&self.root, "", &[], &mut entries)?;
        entries.notes.sort();
        entries.drawings.sort();
        entries.folders.sort();
        entries.repos.sort();
        // The lists live as long as the vault is open; drop the growth slack.
        entries.notes.shrink_to_fit();
        entries.drawings.shrink_to_fit();
        entries.folders.shrink_to_fit();
        entries.repos.shrink_to_fit();
        Ok(entries)
    }

    /// List Markdown notes as sorted, `/`-separated paths relative to the root.
    pub fn list_notes(&self) -> Result<Vec<String>, VaultError> {
        self.list_entries().map(|entries| entries.notes)
    }

    /// List folders as sorted, `/`-separated paths relative to the root.
    pub fn list_folders(&self) -> Result<Vec<String>, VaultError> {
        self.list_entries().map(|entries| entries.folders)
    }

    /// One folder of the walk, then its subfolders. Notes and folders share this one
    /// policy. `rules` are the ignore files of the folders above, outermost first;
    /// only the vault's own files count, because a parent repository's rules must not
    /// hide notes (sync treats unlisted notes as local deletions).
    ///
    /// This is our own walk, not the `ignore` crate's, because that reads the disk
    /// itself and the web build has none (D-0058); only its matcher is used.
    fn walk(
        &self,
        dir: &Path,
        relative: &str,
        rules: &[Gitignore],
        out: &mut VaultEntries,
    ) -> Result<(), VaultError> {
        let listing = match fs::read_dir(dir) {
            Ok(listing) => listing,
            // An unreadable root means there is no vault to list; a folder deeper down
            // (no permission, deleted mid-walk) loses only itself.
            Err(source) if relative.is_empty() => {
                return Err(VaultError::Io {
                    action: "list vault",
                    path: dir.to_path_buf(),
                    source,
                });
            }
            Err(error) => {
                tracing::warn!(%error, "skipping unreadable vault folder");
                return Ok(());
            }
        };
        let mut rules = rules.to_vec();
        rules.extend(ignore_rules(dir));
        for entry in listing {
            let Ok(entry) = entry else {
                tracing::warn!("skipping unreadable vault entry");
                continue;
            };
            // `file_type` does not follow symlinks, so a link is neither dir nor file.
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            // shortcut: non-UTF-8 names are omitted, upgrade when paths leave `String`.
            let Some(name) = path.file_name().and_then(OsStr::to_str) else {
                continue;
            };
            let hidden = name.starts_with('.');
            // ksic plumbing: events live in the root `calendar/` and app state in
            // `.ksic/`. Neither is a note or a folder the user browses. Only the
            // root one: a `calendar` folder deeper down is the user's own.
            let plumbing =
                relative.is_empty() && matches!(name, PLUMBING_CALENDAR | PLUMBING_STATE);
            if hidden || plumbing || name == "target" || ignored(&rules, &path, kind.is_dir()) {
                continue;
            }
            let child = if relative.is_empty() {
                name.to_owned()
            } else {
                format!("{relative}/{name}")
            };
            if kind.is_dir() {
                if fs::path_exists(path.join(".git")) {
                    out.repos.push(child.clone());
                }
                out.folders.push(child.clone());
                self.walk(&path, &child, &rules, out)?;
            } else if kind.is_file() {
                match path.extension().and_then(OsStr::to_str) {
                    Some("md") => out.notes.push(child),
                    Some("svg") if is_drawing(&path) => out.drawings.push(child),
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Read a note as UTF-8. The hash covers the exact on-disk bytes.
    pub fn read_note(&self, relative: &str) -> Result<NoteContent, VaultError> {
        self.read_note_with_metadata(relative)
            .map(|(content, _)| content)
    }

    /// Read a note and the metadata of the same open file.
    ///
    /// One `open` serves both, so a caller that needs the size or mtime does not
    /// pay a second path lookup.
    pub fn read_note_with_metadata(
        &self,
        relative: &str,
    ) -> Result<(NoteContent, fs::Metadata), VaultError> {
        let path = self.resolve(relative)?;
        let file = File::open(&path).map_err(|source| VaultError::Io {
            action: "read note",
            path: path.clone(),
            source,
        })?;
        let metadata = file.metadata().map_err(|source| VaultError::Io {
            action: "read note",
            path: path.clone(),
            source,
        })?;
        // shortcut: notes over 64 MiB are refused rather than read whole into memory,
        // upgrade when a streaming reader exists.
        if metadata.len() > MAX_NOTE_BYTES {
            return Err(VaultError::TooLarge {
                path,
                size: metadata.len(),
            });
        }
        let mut bytes = Vec::with_capacity(metadata.len() as usize);
        // The file may grow after the stat; the cap holds for what is actually read.
        file.take(MAX_NOTE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|source| VaultError::Io {
                action: "read note",
                path: path.clone(),
                source,
            })?;
        if bytes.len() as u64 > MAX_NOTE_BYTES {
            return Err(VaultError::TooLarge {
                path,
                size: bytes.len() as u64,
            });
        }
        let text = String::from_utf8(bytes).map_err(|_| VaultError::InvalidUtf8(path))?;
        let hash = blake3::hash(text.as_bytes());
        Ok((NoteContent { text, hash }, metadata))
    }

    /// Atomically replace a note and return the hash of the written text.
    ///
    /// The note's parent directory must already exist. The temporary file lives in
    /// that directory; the rename preserves an existing file's permissions. Callers
    /// compare the returned hash with the one from `read_note` to spot a concurrent
    /// change.
    pub fn write_note(&self, relative: &str, text: &str) -> Result<blake3::Hash, VaultError> {
        let path = self.resolve(relative)?;
        atomic_write(&path, text.as_bytes()).map_err(|source| VaultError::Io {
            action: "write note",
            path,
            source,
        })?;
        Ok(blake3::hash(text.as_bytes()))
    }

    /// Atomically create a note that must not exist yet.
    ///
    /// The parent directory must already exist, as with [`Vault::write_note`]. The
    /// write fails with [`VaultError::AlreadyExists`] instead of replacing a file.
    pub fn create_note(&self, relative: &str, text: &str) -> Result<blake3::Hash, VaultError> {
        self.create_note_bytes(relative, text.as_bytes())
    }

    /// Create a note from bytes that must not exist yet, for conflict copies.
    pub fn create_note_bytes(
        &self,
        relative: &str,
        bytes: &[u8],
    ) -> Result<blake3::Hash, VaultError> {
        let path = self.resolve(relative)?;
        atomic_create(&path, bytes).map_err(|source| match source.kind() {
            io::ErrorKind::AlreadyExists => VaultError::AlreadyExists(relative.to_owned()),
            _ => VaultError::Io {
                action: "create note",
                path,
                source,
            },
        })?;
        Ok(blake3::hash(bytes))
    }

    /// Create a folder inside the vault; its parent must already exist.
    pub fn create_folder(&self, relative: &str) -> Result<(), VaultError> {
        let path = self.resolve(relative)?;
        fs::create_dir(&path).map_err(|source| match source.kind() {
            io::ErrorKind::AlreadyExists => VaultError::AlreadyExists(relative.to_owned()),
            _ => VaultError::Io {
                action: "create folder",
                path,
                source,
            },
        })
    }

    /// Rename a note or folder inside the vault; the target must not exist yet.
    pub fn rename(&self, from: &str, to: &str) -> Result<(), VaultError> {
        let source = self.resolve(from)?;
        let target = self.resolve(to)?;
        // On a case-insensitive file system `foo.md` -> `Foo.md` finds the target "existing"
        // because it is the source itself; that rename is allowed and is a plain one.
        let same_file = from != to
            && from.eq_ignore_ascii_case(to)
            && matches!(
                (fs::canonicalize(&source), fs::canonicalize(&target)),
                (Ok(a), Ok(b)) if a == b
            );
        if same_file {
            return fs::rename(&source, &target).map_err(|source_error| VaultError::Io {
                action: "rename",
                path: source,
                source: source_error,
            });
        }
        if fs::symlink_metadata(&target).is_ok() {
            return Err(VaultError::AlreadyExists(to.to_owned()));
        }
        // `fs::rename` replaces an existing file, so a file created at `target` after
        // the check above would be lost. A hard link fails instead of replacing.
        // shortcut: folders cannot be hard-linked, so they keep check-then-rename and a
        // narrow race remains, upgrade when a portable renameat2(RENAME_NOREPLACE) is
        // in `std`.
        if fs::symlink_metadata(&source).is_ok_and(|metadata| metadata.is_file()) {
            match fs::hard_link(&source, &target) {
                Ok(()) => {
                    return fs::remove_file(&source).map_err(|source_error| VaultError::Io {
                        action: "rename",
                        path: source,
                        source: source_error,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    return Err(VaultError::AlreadyExists(to.to_owned()));
                }
                // No hard links on this filesystem: fall back to the plain rename.
                Err(_) => {}
            }
        }
        fs::rename(&source, &target).map_err(|source_error| VaultError::Io {
            action: "rename",
            path: source,
            source: source_error,
        })
    }

    /// Move a note or folder into `.trash/` in the vault and return its new path.
    ///
    /// Nothing is deleted: the entry keeps its name, with a counter when the bin
    /// already holds that name.
    pub fn trash(&self, relative: &str) -> Result<String, VaultError> {
        let source = self.resolve(relative)?;
        let name = source
            .file_name()
            .ok_or_else(|| VaultError::InvalidPath(relative.to_owned()))?;
        let bin = self.root.join(TRASH_DIR);
        fs::create_dir_all(&bin).map_err(|source| VaultError::Io {
            action: "create trash folder",
            path: bin.clone(),
            source,
        })?;
        let target = free_name(&bin, Path::new(name))
            .ok_or_else(|| VaultError::TrashFull(relative.to_owned()))?;
        fs::rename(&source, &target).map_err(|source_error| VaultError::Io {
            action: "move to trash",
            path: source,
            source: source_error,
        })?;
        Ok(
            relative_string(target.strip_prefix(&self.root).unwrap_or(&target))
                .unwrap_or_else(|| relative.to_owned()),
        )
    }

    /// Resolve an untrusted relative path, rejecting traversal and symlink escapes.
    fn resolve(&self, relative: &str) -> Result<PathBuf, VaultError> {
        let requested = Path::new(relative);
        if relative.is_empty() || requested.is_absolute() {
            return Err(VaultError::InvalidPath(relative.to_owned()));
        }

        let mut clean = PathBuf::new();
        for component in requested.components() {
            match component {
                Component::Normal(part) => clean.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(VaultError::InvalidPath(relative.to_owned()));
                }
            }
        }
        if clean.as_os_str().is_empty() {
            return Err(VaultError::InvalidPath(relative.to_owned()));
        }

        let joined = self.root.join(clean);
        let resolved = match fs::canonicalize(&joined) {
            Ok(path) => path,
            Err(source) if source.kind() == io::ErrorKind::NotFound => {
                // A new note: the parent must exist and must resolve inside the vault.
                let parent = joined
                    .parent()
                    .ok_or_else(|| VaultError::InvalidPath(relative.to_owned()))?;
                let parent = fs::canonicalize(parent).map_err(|source| VaultError::Io {
                    action: "resolve note directory",
                    path: parent.to_path_buf(),
                    source,
                })?;
                let name = joined
                    .file_name()
                    .ok_or_else(|| VaultError::InvalidPath(relative.to_owned()))?;
                parent.join(name)
            }
            Err(source) => {
                return Err(VaultError::Io {
                    action: "resolve note",
                    path: joined,
                    source,
                });
            }
        };

        if resolved.starts_with(&self.root) {
            Ok(resolved)
        } else {
            Err(VaultError::OutsideVault(relative.to_owned()))
        }
    }
}

/// Is this `.svg` one ksic wrote? Only its first bytes are read.
// shortcut: one small read per .svg on every walk, upgrade to an mtime-keyed cache if a
// vault holds thousands of SVGs.
fn is_drawing(path: &Path) -> bool {
    let mut head = Vec::with_capacity(512);
    File::open(path)
        .and_then(|file| file.take(512).read_to_end(&mut head))
        .is_ok_and(|_| app_draw::sniff(&head))
}

/// The first free name in `dir` for `name`, then `name 2`, `name 3`, …
///
/// `None` when every candidate is taken: returning a taken name would let the rename
/// that follows overwrite an earlier trashed file.
fn free_name(dir: &Path, name: &Path) -> Option<PathBuf> {
    let candidate = dir.join(name);
    if fs::symlink_metadata(&candidate).is_err() {
        return Some(candidate);
    }
    let stem = name
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("file");
    let extension = name.extension().and_then(|extension| extension.to_str());
    for counter in 2..1000 {
        let mut file_name = format!("{stem} {counter}");
        if let Some(extension) = extension {
            file_name.push('.');
            file_name.push_str(extension);
        }
        let candidate = dir.join(file_name);
        if fs::symlink_metadata(&candidate).is_err() {
            return Some(candidate);
        }
    }
    None
}

/// The `.gitignore` and `.ignore` files of one folder, in precedence order: the last
/// one wins, as in git tooling, where `.ignore` outranks `.gitignore`.
fn ignore_rules(dir: &Path) -> Vec<Gitignore> {
    [".gitignore", ".ignore"]
        .into_iter()
        .filter_map(|name| {
            let text = fs::read_to_string(dir.join(name)).ok()?;
            let mut builder = GitignoreBuilder::new(dir);
            for line in text.lines() {
                // A malformed pattern drops only itself.
                let _ = builder.add_line(None, line);
            }
            builder.build().ok()
        })
        .collect()
}

/// The nearest rule that matches decides; no match means listed.
fn ignored(rules: &[Gitignore], path: &Path, is_dir: bool) -> bool {
    rules
        .iter()
        .rev()
        .find_map(|rules| match rules.matched(path, is_dir) {
            Match::None => None,
            matched => Some(matched.is_ignore()),
        })
        .unwrap_or(false)
}

fn relative_string(relative: &Path) -> Option<String> {
    let mut result = String::new();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return None;
        };
        if !result.is_empty() {
            result.push('/');
        }
        result.push_str(part.to_str()?);
    }
    Some(result)
}

/// Write via a same-directory temp file, sync it, then rename over the target.
fn atomic_write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (temp_path, file) = temp_file(path)?;
    match write_and_rename(path, &temp_path, file, bytes) {
        Ok(()) => Ok(()),
        Err(source) => {
            let _ = fs::remove_file(&temp_path);
            Err(source)
        }
    }
}

/// Write via a same-directory temp file, then hard-link it into place so an existing
/// target makes the operation fail instead of being replaced.
fn atomic_create(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let (temp_path, mut file) = temp_file(path)?;
    let result = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::hard_link(&temp_path, path)?;
        sync_parent(path)
    })();
    drop(file);
    let _ = fs::remove_file(&temp_path);
    result
}

fn temp_file(path: &Path) -> io::Result<(PathBuf, File)> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "note has no parent"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "note has no file name"))?;

    let mut attempt = 0u32;
    loop {
        let mut temp_name = OsString::from(".");
        temp_name.push(name);
        temp_name.push(format!(".{}.{attempt}.tmp", crate::fs::process_tag()));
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

fn write_and_rename(path: &Path, temp_path: &Path, mut file: File, bytes: &[u8]) -> io::Result<()> {
    if let Ok(metadata) = fs::metadata(path) {
        // A rename replaces a read-only file without asking; the user marked it so
        // ksic would not write it.
        if metadata.permissions().readonly() {
            return Err(read_only());
        }
        fs::set_permissions(temp_path, metadata.permissions())?;
    }
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp_path, path)?;
    sync_parent(path)
}

fn read_only() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only")
}

/// Make the new directory entry durable; POSIX does not guarantee it with the file sync.
fn sync_parent(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "note has no parent"))?;
        File::open(parent)?.sync_all()
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

/// Errors from vault I/O and path validation.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("vault does not exist: {0}")]
    NotFound(PathBuf),
    #[error("vault path is not a directory: {0}")]
    NotADirectory(PathBuf),
    #[error("note path must stay relative and inside the vault: {0:?}")]
    InvalidPath(String),
    #[error("note path resolves outside the vault: {0:?}")]
    OutsideVault(String),
    #[error("{0} already exists.")]
    AlreadyExists(String),
    // The file name only: these reach notices, where an absolute path is noise.
    #[error("{} is not UTF-8 text, so ksic leaves it untouched", .0.file_name().unwrap_or_default().to_string_lossy())]
    InvalidUtf8(PathBuf),
    #[error("{} is too large to open ({size} bytes)", .path.file_name().unwrap_or_default().to_string_lossy())]
    TooLarge { path: PathBuf, size: u64 },
    #[error("the trash already holds too many entries named like {0:?}")]
    TrashFull(String),
    #[error("could not {action} {}: {source}", .path.file_name().unwrap_or(.path.as_os_str()).to_string_lossy())]
    Io {
        action: &'static str,
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}
