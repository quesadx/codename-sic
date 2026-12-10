//! Project folders: a folder containing `_project.md`, plus legacy `type: project`
//! notes.
//!
//! The folder is the identity of a project: the marker note is a normal note with an
//! optional `repo:` key, and every Markdown note under the folder belongs to it. The
//! files stay the source of truth; this crate only reads and creates them.

use std::path::{Path, PathBuf};

use app_core::frontmatter::{Frontmatter, FrontmatterError};
use app_core::index::{Index, IndexError};
use app_core::note;
use app_core::vault::{Vault, VaultError};
use jiff::civil::Date;
use serde_json::Value;

/// The note that makes a folder a project. The exact filename is the marker.
pub const MARKER: &str = "_project.md";

/// A project identified by its folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderProject {
    /// Vault-relative folder path; empty for the vault root.
    pub folder: String,
    /// Vault-relative path of the marker note.
    pub path: String,
    /// The folder name; the vault directory name for the root.
    pub title: String,
    /// The optional `repo:` string, verbatim.
    pub repo: Option<String>,
    /// Every indexed `.md` under the folder, including the marker, sorted.
    pub notes: Vec<String>,
}

/// A legacy project note's typed frontmatter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// Frontmatter title, else the first heading, else the file stem.
    pub title: String,
    /// Trimmed and lowercased; `active`, `paused` and `done` are documented.
    pub status: String,
    pub owners: Vec<String>,
    /// Kept verbatim; resolving paths or URLs is the caller's job.
    pub repos: Vec<String>,
    pub milestones: Vec<Milestone>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Milestone {
    pub name: String,
    pub due: Option<Date>,
    pub done: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error(transparent)]
    Frontmatter(#[from] FrontmatterError),
    #[error("frontmatter field `{field}` must be a string or a list of strings")]
    FieldType { field: &'static str },
    #[error("frontmatter field `milestones` must be a list")]
    MilestoneList,
    #[error("milestone {index} must be a name or a mapping with a name")]
    MilestoneShape { index: usize },
    #[error("milestone {index} needs a non-empty name")]
    MilestoneName { index: usize },
    #[error("milestone {index} has an invalid due date {value:?}; use YYYY-MM-DD")]
    MilestoneDue { index: usize, value: String },
    #[error("milestone {index} field `done` must be true or false")]
    MilestoneDone { index: usize },
}

/// Parse one note. `path` supplies the title fallback.
///
/// `Ok(None)` means the note is not a project; malformed project frontmatter is an
/// error so the caller can report it without hiding other projects.
pub fn parse(path: &str, text: &str) -> Result<Option<Project>, ProjectError> {
    let parsed_note = note::parse(text)?;
    let Some(frontmatter) = &parsed_note.frontmatter else {
        return Ok(None);
    };
    if !is_project(frontmatter) {
        return Ok(None);
    }

    let title = frontmatter
        .title
        .clone()
        .or_else(|| {
            parsed_note
                .facts
                .headings
                .first()
                .map(|heading| heading.text.clone())
        })
        .unwrap_or_else(|| {
            Path::new(path)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(path)
                .to_owned()
        });
    let status = frontmatter
        .extra
        .get("status")
        .and_then(Value::as_str)
        .map(|status| status.trim().to_lowercase())
        .filter(|status| !status.is_empty())
        .unwrap_or_else(|| "active".to_owned());

    Ok(Some(Project {
        title,
        status,
        owners: string_list(frontmatter.extra.get("owners"), "owners")?,
        repos: string_list(frontmatter.extra.get("repos"), "repos")?,
        milestones: milestones(frontmatter.extra.get("milestones"))?,
    }))
}

fn is_project(frontmatter: &Frontmatter) -> bool {
    frontmatter
        .extra
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("project"))
}

fn string_list(value: Option<&Value>, field: &'static str) -> Result<Vec<String>, ProjectError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let items = match value {
        Value::String(_) => std::slice::from_ref(value),
        Value::Array(items) => items.as_slice(),
        _ => return Err(ProjectError::FieldType { field }),
    };
    let mut strings = Vec::with_capacity(items.len());
    for item in items {
        let Value::String(text) = item else {
            return Err(ProjectError::FieldType { field });
        };
        let text = text.trim();
        if !text.is_empty() {
            strings.push(text.to_owned());
        }
    }
    Ok(strings)
}

fn milestones(value: Option<&Value>) -> Result<Vec<Milestone>, ProjectError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let Some(items) = value.as_array() else {
        return Err(ProjectError::MilestoneList);
    };

    let mut milestones = Vec::with_capacity(items.len());
    for (offset, item) in items.iter().enumerate() {
        let index = offset + 1;
        let milestone = match item {
            Value::String(name) => Milestone {
                name: name.trim().to_owned(),
                due: None,
                done: false,
            },
            Value::Object(fields) => {
                let name = fields
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .ok_or(ProjectError::MilestoneName { index })?;
                let due =
                    match fields.get("due") {
                        None | Some(Value::Null) => None,
                        Some(Value::String(value)) => Some(value.parse::<Date>().map_err(
                            |_| ProjectError::MilestoneDue {
                                index,
                                value: value.clone(),
                            },
                        )?),
                        Some(other) => {
                            return Err(ProjectError::MilestoneDue {
                                index,
                                value: other.to_string(),
                            });
                        }
                    };
                let done = match fields.get("done") {
                    None | Some(Value::Null) => false,
                    Some(Value::Bool(done)) => *done,
                    Some(_) => return Err(ProjectError::MilestoneDone { index }),
                };
                Milestone {
                    name: name.to_owned(),
                    due,
                    done,
                }
            }
            _ => return Err(ProjectError::MilestoneShape { index }),
        };
        if milestone.name.is_empty() {
            return Err(ProjectError::MilestoneName { index });
        }
        milestones.push(milestone);
    }
    Ok(milestones)
}

/// One project note and its parsed frontmatter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectRecord {
    pub path: String,
    pub project: Project,
}

/// Projects found in a vault plus the files that failed to load.
#[derive(Debug, Default)]
pub struct ProjectList {
    /// Legacy `type: project` notes outside any project folder.
    pub projects: Vec<ProjectRecord>,
    /// Folder projects, sorted by title (case-insensitive) then path.
    pub folders: Vec<FolderProject>,
    pub errors: Vec<ProjectFileError>,
}

#[derive(Debug)]
pub struct ProjectFileError {
    pub path: String,
    pub error: ProjectLoadError,
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectLoadError {
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error(transparent)]
    Project(#[from] ProjectError),
    #[error("nested project marker ignored; belongs to project {ancestor}")]
    Nested { ancestor: String },
}

/// Why a project folder could not be created.
#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error("a project marker already exists in this folder")]
    Exists,
    #[error("folders do not nest: {folder} is inside project {ancestor}")]
    Nested { folder: String, ancestor: String },
    #[error("use a folder name without empty or dot-prefixed segments")]
    InvalidName,
}

/// Load folder projects and legacy project notes.
pub fn load(vault: &Vault, index: &Index) -> Result<ProjectList, IndexError> {
    let paths = index.note_paths()?;
    let legacy = index.notes_with_frontmatter("type", "project")?;
    Ok(load_indexed(vault, &paths, &legacy))
}

fn load_indexed(vault: &Vault, paths: &[String], legacy: &[String]) -> ProjectList {
    let mut list = ProjectList::default();
    let mut markers: Vec<(&str, &str)> = paths
        .iter()
        .filter_map(|path| marker_folder(path).map(|folder| (folder, path.as_str())))
        .collect();
    // Shallow folders first, so a parent is known before its nested markers.
    markers.sort_by_key(|(folder, path)| (folder.matches('/').count(), *path));

    for (folder, path) in markers {
        if let Some(ancestor) = list
            .folders
            .iter()
            .find(|project| is_under(folder, &project.folder))
        {
            list.errors.push(ProjectFileError {
                path: path.to_owned(),
                error: ProjectLoadError::Nested {
                    ancestor: ancestor.folder.clone(),
                },
            });
            continue;
        }
        let loaded = vault
            .read_note(path)
            .map_err(ProjectLoadError::from)
            .and_then(|content| parse_marker(&content.text).map_err(ProjectLoadError::from));
        match loaded {
            Ok(repo) => list.folders.push(FolderProject {
                folder: folder.to_owned(),
                path: path.to_owned(),
                title: folder_title(vault, folder),
                repo,
                notes: notes_under(paths, folder),
            }),
            Err(error) => list.errors.push(ProjectFileError {
                path: path.to_owned(),
                error,
            }),
        }
    }
    list.folders.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.folder.cmp(&b.folder))
    });

    for path in legacy {
        if marker_folder(path).is_some()
            || list
                .folders
                .iter()
                .any(|project| is_under(path, &project.folder))
        {
            continue;
        }
        let parsed = vault
            .read_note(path)
            .map_err(ProjectLoadError::from)
            .and_then(|content| parse(path, &content.text).map_err(ProjectLoadError::from));
        match parsed {
            Ok(Some(project)) => list.projects.push(ProjectRecord {
                path: path.clone(),
                project,
            }),
            Ok(None) => {}
            Err(error) => list.errors.push(ProjectFileError {
                path: path.clone(),
                error,
            }),
        }
    }
    list
}

/// The folder a marker path marks, or `None` for another note.
fn marker_folder(path: &str) -> Option<&str> {
    if path == MARKER {
        return Some("");
    }
    path.strip_suffix(MARKER)?.strip_suffix('/')
}

/// Read the marker's only reserved key; every other key is ignored.
fn parse_marker(text: &str) -> Result<Option<String>, ProjectError> {
    let parsed = note::parse(text)?;
    let Some(frontmatter) = &parsed.frontmatter else {
        return Ok(None);
    };
    match frontmatter.extra.get("repo") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(repo)) => {
            let repo = repo.trim();
            Ok((!repo.is_empty()).then(|| repo.to_owned()))
        }
        Some(_) => Err(ProjectError::FieldType { field: "repo" }),
    }
}

/// True when `path` is strictly below `folder`; the root folder holds every note.
fn is_under(path: &str, folder: &str) -> bool {
    if path == folder {
        return false;
    }
    if folder.is_empty() {
        return true;
    }
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn notes_under(paths: &[String], folder: &str) -> Vec<String> {
    paths
        .iter()
        .filter(|path| is_under(path, folder))
        .cloned()
        .collect()
}

fn folder_title(vault: &Vault, folder: &str) -> String {
    if let Some(name) = folder.rsplit('/').next().filter(|name| !name.is_empty()) {
        return name.to_owned();
    }
    vault
        .root()
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Vault")
        .to_owned()
}

/// Create `folder/_project.md`, and the folder chain when it is missing.
///
/// Existing notes are never moved. An existing marker, a folder below another project
/// and an invalid name are refused before any note is written.
pub fn create(vault: &Vault, folder: &str) -> Result<String, CreateError> {
    let folder = normalize_folder(folder)?;
    let ancestors = ancestor_folders(&folder);
    for ancestor in &ancestors {
        if vault.root().join(ancestor).join(MARKER).is_file() {
            return Err(CreateError::Nested {
                folder,
                ancestor: ancestor.clone(),
            });
        }
    }

    let mut prefix = String::new();
    for part in folder.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(part);
        match vault.create_folder(&prefix) {
            Ok(()) | Err(VaultError::AlreadyExists(_)) => {}
            Err(error) => return Err(error.into()),
        }
    }

    let marker = format!("{folder}/{MARKER}");
    let title = folder.rsplit('/').next().unwrap_or(&folder);
    let body = format!("# {title}\n");
    match vault.create_note(&marker, &body) {
        Ok(_) => Ok(marker),
        Err(VaultError::AlreadyExists(_)) => Err(CreateError::Exists),
        Err(error) => Err(error.into()),
    }
}

fn normalize_folder(folder: &str) -> Result<String, CreateError> {
    let folder = folder.trim().trim_matches('/');
    if folder.is_empty()
        || folder
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == ".." || part.starts_with('.'))
    {
        return Err(CreateError::InvalidName);
    }
    Ok(folder.to_owned())
}

fn ancestor_folders(folder: &str) -> Vec<String> {
    let parts: Vec<&str> = folder.split('/').collect();
    let mut ancestors = Vec::with_capacity(parts.len().saturating_sub(1));
    let mut prefix = String::new();
    for part in &parts[..parts.len().saturating_sub(1)] {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(part);
        ancestors.push(prefix.clone());
    }
    ancestors
}

/// The form a picked repository path is stored in.
///
/// A path inside the vault is relative to the vault root using `/` separators; any
/// other path stays absolute. The vault root itself is `.` so the empty value does
/// not read as "no repository".
pub fn repo_value(vault_root: &Path, path: &Path) -> String {
    let Ok(relative) = path.strip_prefix(vault_root) else {
        return path.to_string_lossy().into_owned();
    };
    let parts: Vec<String> = relative
        .components()
        .filter_map(|component| match component {
            std::path::Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// Resolve a project's `repos:` entry against the vault root.
///
/// Absolute entries are kept; relative entries are joined to the vault. An empty
/// entry returns `None`.
pub fn repo_path(vault_root: &Path, declared: &str) -> Option<PathBuf> {
    let declared = declared.trim();
    if declared.is_empty() {
        return None;
    }
    let path = Path::new(declared);
    Some(if path.is_absolute() {
        path.to_owned()
    } else {
        vault_root.join(path)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use app_core::vault::Vault;
    use proptest::prelude::*;
    use tempfile::tempdir;

    use super::*;

    /// Write the files, open the vault and build its in-memory index.
    fn indexed(files: &[(&str, &str)]) -> (tempfile::TempDir, Vault, Index) {
        let directory = tempdir().expect("temp dir");
        for (path, text) in files {
            let full = directory.path().join(path);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("parent");
            }
            fs::write(full, text).expect("write");
        }
        let vault = Vault::open(directory.path()).expect("vault");
        let mut index = Index::open_in_memory().expect("index");
        index.rebuild(&vault).expect("rebuild");
        (directory, vault, index)
    }

    #[test]
    fn folder_projects_list_their_notes_and_repo() {
        let (_directory, vault, index) = indexed(&[
            (
                "Projects/sic/_project.md",
                "---\nrepo: ../sic\n---\n# Sic\n",
            ),
            ("Projects/sic/Inbox.md", "- [ ] parser\n"),
            ("Projects/sic/parser.md", "# Parser\n"),
            ("Projects/sic/sub/_project.md", "# Nested\n"),
            ("Projects/alpha/_project.md", "# Alpha\n"),
        ]);
        let list = load(&vault, &index).expect("projects");

        assert_eq!(
            list.folders
                .iter()
                .map(|project| (project.folder.as_str(), project.title.as_str()))
                .collect::<Vec<_>>(),
            [("Projects/alpha", "alpha"), ("Projects/sic", "sic")]
        );
        let sic = &list.folders[1];
        assert_eq!(sic.path, "Projects/sic/_project.md");
        assert_eq!(sic.repo.as_deref(), Some("../sic"));
        assert_eq!(
            sic.notes,
            [
                "Projects/sic/Inbox.md",
                "Projects/sic/_project.md",
                "Projects/sic/parser.md",
                "Projects/sic/sub/_project.md",
            ],
            "the marker counts, and a nested marker stays with its ancestor"
        );
        assert!(list.projects.is_empty());
        assert_eq!(list.errors.len(), 1);
        assert_eq!(list.errors[0].path, "Projects/sic/sub/_project.md");
        assert!(
            list.errors[0].error.to_string().contains("nested"),
            "{}",
            list.errors[0].error
        );
    }

    #[test]
    fn a_root_marker_lists_every_note() {
        let (directory, vault, index) =
            indexed(&[("_project.md", "# Root\n"), ("note.md", "# Note\n")]);
        let list = load(&vault, &index).expect("projects");

        assert_eq!(list.folders.len(), 1);
        assert_eq!(list.folders[0].folder, "");
        let vault_name = directory
            .path()
            .file_name()
            .and_then(|name| name.to_str())
            .expect("vault folder name");
        assert_eq!(list.folders[0].title, vault_name);
        assert_eq!(list.folders[0].notes, ["_project.md", "note.md"]);
    }

    #[test]
    fn marker_reads_only_repo_and_reports_a_bad_value() {
        let (_directory, vault, index) = indexed(&[
            ("plain/_project.md", "# Plain\n"),
            ("empty/_project.md", "---\nrepo: \"  \"\n---\n"),
            ("bad/_project.md", "---\nrepo: [../sic]\n---\n"),
            ("broken/_project.md", "---\nrepo: [broken\n---\n"),
        ]);
        let list = load(&vault, &index).expect("projects");

        assert_eq!(list.folders.len(), 2);
        assert!(list.folders.iter().all(|project| project.repo.is_none()));
        assert_eq!(list.errors.len(), 2);
        assert!(list.errors.iter().any(
            |error| error.path == "bad/_project.md" && error.error.to_string().contains("repo")
        ));
        assert!(
            list.errors
                .iter()
                .any(|error| error.path == "broken/_project.md"
                    && error.error.to_string().contains("YAML"))
        );
    }

    #[test]
    fn legacy_notes_outside_projects_still_load() {
        let (_directory, vault, index) = indexed(&[
            ("Projects/sic/_project.md", "# Sic\n"),
            (
                "Projects/sic/old.md",
                "---\ntype: project\ntitle: Old\n---\n",
            ),
            (
                "Old/alpha.md",
                "---\ntype: project\ntitle: Alpha\nrepos: [../sic, /opt/sic]\n---\n",
            ),
        ]);
        let list = load(&vault, &index).expect("projects");

        assert_eq!(list.folders.len(), 1);
        assert_eq!(list.projects.len(), 1, "the folder wins inside its folder");
        assert_eq!(list.projects[0].path, "Old/alpha.md");
        assert_eq!(list.projects[0].project.title, "Alpha");
        assert_eq!(list.projects[0].project.repos[0], "../sic");
    }

    #[test]
    fn folder_projects_sort_by_title_then_path() {
        let (_directory, vault, index) =
            indexed(&[("z/_project.md", "# z\n"), ("A/_project.md", "# A\n")]);
        let list = load(&vault, &index).expect("projects");
        assert_eq!(
            list.folders
                .iter()
                .map(|project| project.folder.as_str())
                .collect::<Vec<_>>(),
            ["A", "z"]
        );
    }

    #[test]
    fn create_makes_the_folder_chain_and_keeps_existing_notes() {
        let (directory, vault, _index) = indexed(&[("notes/existing.md", "# Existing\n")]);

        let marker = create(&vault, "Projects/alpha").expect("create");
        assert_eq!(marker, "Projects/alpha/_project.md");
        assert_eq!(
            fs::read_to_string(directory.path().join(&marker)).expect("marker"),
            "# alpha\n"
        );

        create(&vault, "notes").expect("mark an existing folder");
        assert_eq!(
            fs::read_to_string(directory.path().join("notes/existing.md")).expect("note"),
            "# Existing\n",
            "marking a folder moves no notes"
        );
        assert!(matches!(
            create(&vault, "Projects/alpha"),
            Err(CreateError::Exists)
        ));
        assert!(matches!(
            create(&vault, "Projects/alpha/sub"),
            Err(CreateError::Nested { .. })
        ));
        for invalid in ["", "/", "a//b", ".hidden", "../escape"] {
            assert!(
                matches!(create(&vault, invalid), Err(CreateError::InvalidName)),
                "{invalid:?} should be refused"
            );
        }
    }

    const PROJECT: &str = "\
---
type: Project
title: Sic
status: Active
owners: [alice, \" bob \"]
repos:
  - ../sic
  - https://github.com/example/sic
milestones:
  - Ship the model
  - name: Parser
    due: 2026-12-01
    done: true
---
# Sic

Body text.
";

    #[test]
    fn parses_full_project_frontmatter() {
        let project = parse("projects/sic.md", PROJECT)
            .expect("project")
            .expect("some");
        assert_eq!(project.title, "Sic");
        assert_eq!(project.status, "active");
        assert_eq!(project.owners, ["alice", "bob"]);
        assert_eq!(project.repos, ["../sic", "https://github.com/example/sic"]);
        assert_eq!(
            project.milestones,
            [
                Milestone {
                    name: "Ship the model".to_owned(),
                    due: None,
                    done: false,
                },
                Milestone {
                    name: "Parser".to_owned(),
                    due: Some(Date::constant(2026, 12, 1)),
                    done: true,
                },
            ]
        );
    }

    #[test]
    fn non_projects_are_ignored() {
        assert_eq!(parse("plain.md", "# Plain\n").expect("note"), None);
        assert_eq!(
            parse("note.md", "---\ntype: note\n---\n# Note\n").expect("note"),
            None
        );
        assert_eq!(
            parse("projected.md", "---\ntype: projected\n---\n").expect("note"),
            None
        );
    }

    #[test]
    fn missing_fields_take_defaults_and_title_falls_back() {
        let project = parse("projects/alpha.md", "---\ntype: project\n---\n# Alpha\n")
            .expect("project")
            .expect("some");
        assert_eq!(project.title, "Alpha");
        assert_eq!(project.status, "active");
        assert!(project.owners.is_empty());
        assert!(project.repos.is_empty());
        assert!(project.milestones.is_empty());

        let project = parse("projects/beta.md", "---\ntype: project\n---\n")
            .expect("project")
            .expect("some");
        assert_eq!(project.title, "beta");

        let project = parse(
            "projects/gamma.md",
            "---\ntype: project\nstatus: \"  Paused \"\n---\n",
        )
        .expect("project")
        .expect("some");
        assert_eq!(project.status, "paused");
    }

    #[test]
    fn scalar_and_list_forms_agree() {
        let scalar = parse(
            "p.md",
            "---\ntype: project\nowners: alice\nrepos: ../sic\n---\n",
        )
        .expect("project")
        .expect("some");
        let listed = parse(
            "p.md",
            "---\ntype: project\nowners: [alice]\nrepos: [../sic]\n---\n",
        )
        .expect("project")
        .expect("some");
        assert_eq!(scalar, listed);
    }

    #[test]
    fn malformed_milestones_name_the_entry() {
        let error = parse(
            "p.md",
            "---\ntype: project\nmilestones:\n  - name: ok\n  - name: Bad\n    due: 2026-02-30\n---\n",
        )
        .expect_err("bad date");
        assert!(error.to_string().contains("milestone 2"), "{error}");

        let error = parse(
            "p.md",
            "---\ntype: project\nmilestones:\n  - name: ok\n  - due: 2026-12-01\n---\n",
        )
        .expect_err("missing name");
        assert!(error.to_string().contains("milestone 2"), "{error}");

        let error = parse(
            "p.md",
            "---\ntype: project\nmilestones:\n  - name: ok\n    done: soon\n---\n",
        )
        .expect_err("bad done");
        assert!(error.to_string().contains("milestone 1"), "{error}");

        let error =
            parse("p.md", "---\ntype: project\nmilestones: soon\n---\n").expect_err("not a list");
        assert!(error.to_string().contains("must be a list"), "{error}");
    }

    #[test]
    fn field_types_are_checked() {
        let error = parse("p.md", "---\ntype: project\nowners: 3\n---\n").expect_err("bad owners");
        assert!(error.to_string().contains("owners"), "{error}");
        let error =
            parse("p.md", "---\ntype: project\nrepos: [true]\n---\n").expect_err("bad repos");
        assert!(error.to_string().contains("repos"), "{error}");
    }

    #[test]
    fn load_reports_bad_files_without_hiding_projects() {
        let directory = tempdir().expect("temp dir");
        let root = directory.path().join("vault");
        fs::create_dir_all(&root).expect("vault dir");
        fs::write(root.join("alpha.md"), "---\ntype: project\n---\n# Alpha\n").expect("alpha");
        fs::write(
            root.join("broken.md"),
            "---\ntype: project\nmilestones:\n  - name: x\n    due: nope\n---\n",
        )
        .expect("broken");
        fs::write(root.join("note.md"), "---\ntype: note\n---\n# Note\n").expect("note");

        let vault = Vault::open(&root).expect("vault");
        let mut index = Index::open_in_memory().expect("index");
        index.rebuild(&vault).expect("rebuild");
        let list = load(&vault, &index).expect("projects");

        assert_eq!(list.projects.len(), 1);
        assert_eq!(list.projects[0].path, "alpha.md");
        assert_eq!(list.errors.len(), 1);
        assert_eq!(list.errors[0].path, "broken.md");
        assert!(list.errors[0].error.to_string().contains("milestone 1"));
    }

    #[test]
    fn load_finds_projects_whose_type_has_surrounding_whitespace() {
        let directory = tempdir().expect("temp dir");
        let root = directory.path().join("vault");
        fs::create_dir_all(&root).expect("vault dir");
        fs::write(
            root.join("spaced.md"),
            "---\ntype: \" Project \"\n---\n# Spaced\n",
        )
        .expect("spaced");

        let vault = Vault::open(&root).expect("vault");
        let mut index = Index::open_in_memory().expect("index");
        index.rebuild(&vault).expect("rebuild");
        let list = load(&vault, &index).expect("projects");

        assert_eq!(list.projects.len(), 1);
        assert_eq!(list.projects[0].path, "spaced.md");
    }

    #[test]
    fn repo_paths_resolve_against_the_vault_root() {
        let root = Path::new("/vault");
        assert_eq!(
            repo_path(root, "code/sic"),
            Some(PathBuf::from("/vault/code/sic"))
        );
        assert_eq!(repo_path(root, "/opt/sic"), Some(PathBuf::from("/opt/sic")));
        assert_eq!(repo_path(root, "  "), None);
    }

    #[test]
    fn picked_repo_paths_store_relative_inside_the_vault() {
        let root = Path::new("/vault");
        assert_eq!(repo_value(root, Path::new("/vault/code/sic")), "code/sic");
        assert_eq!(repo_value(root, Path::new("/vault")), ".");
        assert_eq!(repo_value(root, Path::new("/opt/sic")), "/opt/sic");
    }

    proptest! {
        #[test]
        fn arbitrary_text_never_panics(text in any::<String>()) {
            let _ = parse("p.md", &text);
        }

        #[test]
        fn arbitrary_marker_text_never_panics(text in any::<String>()) {
            let _ = parse_marker(&text);
        }

        #[test]
        fn only_type_project_is_a_project(kind in "[A-Za-z ]{0,12}") {
            let note = format!("---\ntype: \"{kind}\"\n---\n");
            let project = parse("p.md", &note).expect("parse");
            prop_assert_eq!(
                project.is_some(),
                kind.trim().eq_ignore_ascii_case("project")
            );
        }
    }
}
