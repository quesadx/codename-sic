//! An in-memory filesystem with the `std::fs` surface ksic uses (D-0058).
//!
//! The web build re-exports this as `app_core::fs`. It is compiled on every target
//! so its tests run on the desktop. One process-wide tree; paths are normalized
//! to absolute (`.` and `..` resolved, relative paths start at `/`). There are no
//! symlinks, and a hard link copies the bytes.
// shortcut: one global tree behind one lock and a linear scan per `read_dir`, fine for
// note vaults, index by parent when a vault outgrows a few thousand entries.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

#[derive(Clone)]
struct Node {
    /// `None` for a directory.
    bytes: Option<Vec<u8>>,
    modified: SystemTime,
    readonly: bool,
}

static TREE: Mutex<BTreeMap<PathBuf, Node>> = Mutex::new(BTreeMap::new());

fn tree() -> MutexGuard<'static, BTreeMap<PathBuf, Node>> {
    // A panic while holding the lock leaves the map consistent: every mutation is
    // a single insert/remove.
    TREE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::from("/");
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::ParentDir => {
                out.pop();
            }
            Component::RootDir | Component::CurDir | Component::Prefix(_) => {}
        }
    }
    out
}

fn error(kind: ErrorKind, path: &Path) -> io::Error {
    io::Error::new(kind, path.display().to_string())
}

fn is_root(path: &Path) -> bool {
    path.parent().is_none()
}

fn dir_node() -> Node {
    Node {
        bytes: None,
        modified: super::now(),
        readonly: false,
    }
}

/// The node at `path`; the root is always a directory.
fn get(map: &BTreeMap<PathBuf, Node>, path: &Path) -> io::Result<Node> {
    if is_root(path) {
        return Ok(dir_node());
    }
    map.get(path)
        .cloned()
        .ok_or_else(|| error(ErrorKind::NotFound, path))
}

fn parent_must_be_dir(map: &BTreeMap<PathBuf, Node>, path: &Path) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| error(ErrorKind::InvalidInput, path))?;
    match get(map, parent)?.bytes {
        None => Ok(()),
        Some(_) => Err(error(ErrorKind::NotADirectory, parent)),
    }
}

fn children<'a>(
    map: &'a BTreeMap<PathBuf, Node>,
    dir: &'a Path,
) -> impl Iterator<Item = &'a PathBuf> + 'a {
    map.range(dir.to_path_buf()..)
        .map(|(path, _)| path)
        .skip_while(move |path| path.as_path() == dir)
        .take_while(move |path| path.starts_with(dir))
}

fn put_file(path: &Path, bytes: Vec<u8>, create_new: bool) -> io::Result<()> {
    let path = normalize(path);
    let mut map = tree();
    parent_must_be_dir(&map, &path)?;
    match map.get(&path) {
        Some(_) if create_new => return Err(error(ErrorKind::AlreadyExists, &path)),
        Some(Node { bytes: None, .. }) => return Err(error(ErrorKind::IsADirectory, &path)),
        Some(Node { readonly: true, .. }) => {
            return Err(error(ErrorKind::PermissionDenied, &path));
        }
        _ => {}
    }
    if is_root(&path) {
        return Err(error(ErrorKind::IsADirectory, &path));
    }
    map.insert(
        path,
        Node {
            bytes: Some(bytes),
            modified: super::now(),
            readonly: false,
        },
    );
    Ok(())
}

pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let path = normalize(path.as_ref());
    get(&tree(), &path)?
        .bytes
        .ok_or_else(|| error(ErrorKind::IsADirectory, &path))
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|source| io::Error::new(ErrorKind::InvalidData, source))
}

pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    put_file(path.as_ref(), contents.as_ref().to_vec(), false)
}

pub fn exists(path: impl AsRef<Path>) -> io::Result<bool> {
    let path = normalize(path.as_ref());
    Ok(is_root(&path) || tree().contains_key(&path))
}

pub fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    let path = normalize(path.as_ref());
    get(&tree(), &path).map(|node| Metadata::of(&node))
}

/// There are no symlinks, so this is [`metadata`].
pub fn symlink_metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    metadata(path)
}

pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    let path = normalize(path.as_ref());
    get(&tree(), &path).map(|_| path)
}

pub fn create_dir(path: impl AsRef<Path>) -> io::Result<()> {
    let path = normalize(path.as_ref());
    let mut map = tree();
    if is_root(&path) || map.contains_key(&path) {
        return Err(error(ErrorKind::AlreadyExists, &path));
    }
    parent_must_be_dir(&map, &path)?;
    map.insert(path, dir_node());
    Ok(())
}

pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let path = normalize(path.as_ref());
    let mut map = tree();
    let mut current = PathBuf::from("/");
    for component in path.components().skip(1) {
        current.push(component);
        match map.get(&current) {
            Some(Node { bytes: None, .. }) => {}
            Some(_) => return Err(error(ErrorKind::NotADirectory, &current)),
            None => {
                map.insert(current.clone(), dir_node());
            }
        }
    }
    Ok(())
}

pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    let path = normalize(path.as_ref());
    let mut map = tree();
    match get(&map, &path)?.bytes {
        Some(_) => {
            map.remove(&path);
            Ok(())
        }
        None => Err(error(ErrorKind::IsADirectory, &path)),
    }
}

pub fn remove_dir(path: impl AsRef<Path>) -> io::Result<()> {
    let path = normalize(path.as_ref());
    let mut map = tree();
    if get(&map, &path)?.bytes.is_some() {
        return Err(error(ErrorKind::NotADirectory, &path));
    }
    if is_root(&path) || children(&map, &path).next().is_some() {
        return Err(error(ErrorKind::DirectoryNotEmpty, &path));
    }
    map.remove(&path);
    Ok(())
}

pub fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let path = normalize(path.as_ref());
    let mut map = tree();
    if get(&map, &path)?.bytes.is_some() {
        return Err(error(ErrorKind::NotADirectory, &path));
    }
    let doomed: Vec<PathBuf> = children(&map, &path).cloned().collect();
    for child in doomed {
        map.remove(&child);
    }
    map.remove(&path);
    Ok(())
}

/// Like POSIX `rename`: a file replaces a file, a directory moves with its contents
/// and may replace only an empty directory.
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    let (from, to) = (normalize(from.as_ref()), normalize(to.as_ref()));
    let mut map = tree();
    let node = get(&map, &from)?;
    if is_root(&from) || is_root(&to) || to.starts_with(&from) && to != from {
        return Err(error(ErrorKind::InvalidInput, &to));
    }
    parent_must_be_dir(&map, &to)?;
    if from == to {
        return Ok(());
    }
    if let Some(existing) = map.get(&to) {
        match (&node.bytes, &existing.bytes) {
            (Some(_), None) => return Err(error(ErrorKind::IsADirectory, &to)),
            (None, Some(_)) => return Err(error(ErrorKind::NotADirectory, &to)),
            (None, None) if children(&map, &to).next().is_some() => {
                return Err(error(ErrorKind::DirectoryNotEmpty, &to));
            }
            _ => {}
        }
    }
    let moved: Vec<PathBuf> = children(&map, &from).cloned().collect();
    for child in moved {
        if let (Some(child_node), Ok(rest)) = (map.remove(&child), child.strip_prefix(&from)) {
            map.insert(to.join(rest), child_node);
        }
    }
    map.remove(&from);
    map.insert(to, node);
    Ok(())
}

pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<u64> {
    let bytes = read(from)?;
    let len = bytes.len() as u64;
    put_file(to.as_ref(), bytes, false)?;
    Ok(len)
}

/// A copy, not a shared inode; ksic links only to publish a finished temp file.
pub fn hard_link(original: impl AsRef<Path>, link: impl AsRef<Path>) -> io::Result<()> {
    put_file(link.as_ref(), read(original)?, true)
}

pub fn set_permissions(path: impl AsRef<Path>, permissions: Permissions) -> io::Result<()> {
    let path = normalize(path.as_ref());
    let mut map = tree();
    let node = map
        .get_mut(&path)
        .ok_or_else(|| error(ErrorKind::NotFound, &path))?;
    node.readonly = permissions.readonly;
    Ok(())
}

pub fn read_dir(path: impl AsRef<Path>) -> io::Result<ReadDir> {
    let path = normalize(path.as_ref());
    let map = tree();
    if get(&map, &path)?.bytes.is_some() {
        return Err(error(ErrorKind::NotADirectory, &path));
    }
    let entries: Vec<io::Result<DirEntry>> = children(&map, &path)
        .filter(|child| child.parent() == Some(path.as_path()))
        .map(|child| {
            Ok(DirEntry {
                path: child.clone(),
            })
        })
        .collect();
    Ok(ReadDir(entries.into_iter()))
}

#[derive(Clone, Debug)]
pub struct Metadata {
    file_type: FileType,
    len: u64,
    modified: SystemTime,
    permissions: Permissions,
}

impl Metadata {
    fn of(node: &Node) -> Self {
        Self {
            file_type: FileType {
                dir: node.bytes.is_none(),
            },
            len: node.bytes.as_ref().map_or(0, |bytes| bytes.len() as u64),
            modified: node.modified,
            permissions: Permissions {
                readonly: node.readonly,
            },
        }
    }

    pub fn file_type(&self) -> FileType {
        self.file_type
    }

    pub fn is_dir(&self) -> bool {
        self.file_type.dir
    }

    pub fn is_file(&self) -> bool {
        !self.file_type.dir
    }

    pub fn is_symlink(&self) -> bool {
        false
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn modified(&self) -> io::Result<SystemTime> {
        Ok(self.modified)
    }

    pub fn permissions(&self) -> Permissions {
        self.permissions.clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileType {
    dir: bool,
}

impl FileType {
    pub fn is_dir(&self) -> bool {
        self.dir
    }

    pub fn is_file(&self) -> bool {
        !self.dir
    }

    pub fn is_symlink(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permissions {
    readonly: bool,
}

impl Permissions {
    pub fn readonly(&self) -> bool {
        self.readonly
    }

    pub fn set_readonly(&mut self, readonly: bool) {
        self.readonly = readonly;
    }
}

#[derive(Debug)]
pub struct DirEntry {
    path: PathBuf,
}

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.path.clone()
    }

    pub fn file_name(&self) -> OsString {
        self.path.file_name().unwrap_or_default().to_owned()
    }

    pub fn file_type(&self) -> io::Result<FileType> {
        self.metadata().map(|metadata| metadata.file_type())
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        metadata(&self.path)
    }
}

#[derive(Debug)]
pub struct ReadDir(std::vec::IntoIter<io::Result<DirEntry>>);

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

impl OpenOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn read(&mut self, read: bool) -> &mut Self {
        self.read = read;
        self
    }

    pub fn write(&mut self, write: bool) -> &mut Self {
        self.write = write;
        self
    }

    pub fn append(&mut self, append: bool) -> &mut Self {
        self.append = append;
        self
    }

    pub fn truncate(&mut self, truncate: bool) -> &mut Self {
        self.truncate = truncate;
        self
    }

    pub fn create(&mut self, create: bool) -> &mut Self {
        self.create = create;
        self
    }

    pub fn create_new(&mut self, create_new: bool) -> &mut Self {
        self.create_new = create_new;
        self
    }

    pub fn open(&self, path: impl AsRef<Path>) -> io::Result<File> {
        let path = normalize(path.as_ref());
        let writes = self.write || self.append;
        let found = get(&tree(), &path);
        match found {
            Ok(node) => {
                if self.create_new {
                    return Err(error(ErrorKind::AlreadyExists, &path));
                }
                if writes && node.bytes.is_none() {
                    return Err(error(ErrorKind::IsADirectory, &path));
                }
                if writes && node.readonly {
                    return Err(error(ErrorKind::PermissionDenied, &path));
                }
                if self.truncate && writes {
                    put_file(&path, Vec::new(), false)?;
                }
            }
            Err(missing) => {
                if !(writes && (self.create || self.create_new)) {
                    return Err(missing);
                }
                put_file(&path, Vec::new(), self.create_new)?;
            }
        }
        Ok(File {
            path,
            position: 0,
            append: self.append,
        })
    }
}

/// A handle that reads and writes the tree directly; nothing is buffered, so
/// `sync_all` has nothing to do.
#[derive(Debug)]
pub struct File {
    path: PathBuf,
    position: usize,
    append: bool,
}

impl File {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        OpenOptions::new().read(true).open(path)
    }

    pub fn create(path: impl AsRef<Path>) -> io::Result<Self> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
    }

    pub fn create_new(path: impl AsRef<Path>) -> io::Result<Self> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        metadata(&self.path)
    }

    pub fn sync_all(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn sync_data(&self) -> io::Result<()> {
        Ok(())
    }
}

impl io::Read for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let bytes = read(&self.path)?;
        let rest = bytes.get(self.position..).unwrap_or_default();
        let count = rest.len().min(buf.len());
        buf[..count].copy_from_slice(&rest[..count]);
        self.position += count;
        Ok(count)
    }
}

impl io::Write for File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut map = tree();
        let node = map
            .get_mut(&self.path)
            .ok_or_else(|| error(ErrorKind::NotFound, &self.path))?;
        let bytes = node
            .bytes
            .as_mut()
            .ok_or_else(|| error(ErrorKind::IsADirectory, &self.path))?;
        if self.append {
            self.position = bytes.len();
        }
        let end = self.position + buf.len();
        if bytes.len() < end {
            bytes.resize(end, 0);
        }
        bytes[self.position..end].copy_from_slice(buf);
        self.position = end;
        node.modified = super::now();
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};

    use super::*;

    /// One root per test: the tree is process-wide and tests run in parallel.
    fn root(name: &str) -> PathBuf {
        let root = PathBuf::from("/mem-test").join(name);
        let _ = remove_dir_all(&root);
        create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn write_read_and_metadata() {
        let root = root("write_read");
        let note = root.join("a.md");
        write(&note, "hello").expect("write");
        assert_eq!(read_to_string(&note).expect("read"), "hello");
        let meta = metadata(&note).expect("meta");
        assert!(meta.is_file() && meta.len() == 5);
        assert!(metadata(&root).expect("dir").is_dir());
        assert_eq!(
            read(root.join("missing")).map_err(|e| e.kind()),
            Err(ErrorKind::NotFound)
        );
        assert_eq!(
            write(root.join("no/parent.md"), "x").map_err(|e| e.kind()),
            Err(ErrorKind::NotFound)
        );
    }

    #[test]
    fn paths_normalize() {
        let root = root("normalize");
        write(root.join("a.md"), "x").expect("write");
        assert_eq!(
            canonicalize(root.join("./sub/../a.md")).expect("canon"),
            root.join("a.md")
        );
        assert!(canonicalize(root.join("b.md")).is_err());
    }

    #[test]
    fn dirs_list_and_remove() {
        let root = root("dirs");
        create_dir_all(root.join("x/y")).expect("dirs");
        write(root.join("x/one.md"), "1").expect("write");
        write(root.join("x/y/two.md"), "2").expect("write");
        // A sibling whose name shares the prefix must not show up as a child.
        create_dir(root.join("x-other")).expect("sibling");
        let mut names: Vec<_> = read_dir(root.join("x"))
            .expect("list")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        names.sort();
        assert_eq!(names, ["one.md", "y"]);
        assert_eq!(
            create_dir(root.join("x")).map_err(|e| e.kind()),
            Err(ErrorKind::AlreadyExists)
        );
        assert_eq!(
            remove_dir(root.join("x")).map_err(|e| e.kind()),
            Err(ErrorKind::DirectoryNotEmpty)
        );
        remove_dir_all(root.join("x")).expect("remove all");
        assert!(!exists(root.join("x/y/two.md")).expect("exists"));
        assert!(exists(root.join("x-other")).expect("exists"));
    }

    #[test]
    fn rename_moves_trees_and_keeps_dirs_safe() {
        let root = root("rename");
        create_dir_all(root.join("a/b")).expect("dirs");
        write(root.join("a/b/n.md"), "n").expect("write");
        rename(root.join("a"), root.join("c")).expect("move dir");
        assert_eq!(read_to_string(root.join("c/b/n.md")).expect("moved"), "n");
        assert!(!exists(root.join("a")).expect("exists"));
        write(root.join("f.md"), "f").expect("write");
        assert_eq!(
            rename(root.join("f.md"), root.join("c")).map_err(|e| e.kind()),
            Err(ErrorKind::IsADirectory)
        );
        assert!(rename(root.join("c"), root.join("c/inside")).is_err());
        write(root.join("g.md"), "g").expect("write");
        rename(root.join("g.md"), root.join("f.md")).expect("replace file");
        assert_eq!(read_to_string(root.join("f.md")).expect("read"), "g");
    }

    #[test]
    fn open_options_follow_std() {
        let root = root("open");
        let path = root.join("t.md");
        assert!(File::open(&path).is_err());
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("create_new");
        file.write_all(b"abc").expect("write");
        assert_eq!(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .err()
                .map(|e| e.kind()),
            Some(ErrorKind::AlreadyExists)
        );
        let mut log = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
            .expect("append");
        log.write_all(b"de").expect("append");
        let mut text = String::new();
        File::open(&path)
            .expect("open")
            .read_to_string(&mut text)
            .expect("read");
        assert_eq!(text, "abcde");
        File::create(&path).expect("truncate");
        assert_eq!(read(&path).expect("read"), b"");
        // Opening a directory to sync it works; writing to it does not.
        File::open(&root)
            .expect("dir handle")
            .sync_all()
            .expect("sync");
        assert!(File::create(&root).is_err());
    }

    #[test]
    fn links_and_read_only() {
        let root = root("links");
        write(root.join("tmp"), "x").expect("write");
        hard_link(root.join("tmp"), root.join("note.md")).expect("link");
        assert_eq!(
            hard_link(root.join("tmp"), root.join("note.md")).map_err(|e| e.kind()),
            Err(ErrorKind::AlreadyExists)
        );
        let mut permissions = metadata(root.join("note.md")).expect("meta").permissions();
        permissions.set_readonly(true);
        set_permissions(root.join("note.md"), permissions).expect("chmod");
        assert_eq!(
            write(root.join("note.md"), "y").map_err(|e| e.kind()),
            Err(ErrorKind::PermissionDenied)
        );
    }
}
