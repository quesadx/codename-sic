//! Project notes: a Markdown note with `type: project` frontmatter.
//!
//! The note stays the source of truth. This crate only reads and validates the
//! frontmatter into the shape the views need; it never writes the note.

use std::path::{Path, PathBuf};

use app_core::frontmatter::{Frontmatter, FrontmatterError};
use app_core::index::{Index, IndexError};
use app_core::note;
use app_core::vault::{Vault, VaultError};
use jiff::civil::Date;
use serde_json::Value;

/// A project note's typed frontmatter.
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

/// Projects found in a vault plus the files that failed to parse.
#[derive(Debug, Default)]
pub struct ProjectList {
    pub projects: Vec<ProjectRecord>,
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
}

/// Load every indexed `type: project` note.
pub fn load(vault: &Vault, index: &Index) -> Result<ProjectList, IndexError> {
    let paths = index.notes_with_frontmatter("type", "project")?;
    Ok(load_paths(vault, &paths))
}

/// Load the given paths, skipping notes that are not projects.
///
/// One unreadable or malformed file becomes an entry in `errors`; the other
/// projects still load.
pub fn load_paths(vault: &Vault, paths: &[String]) -> ProjectList {
    let mut sorted = paths.to_vec();
    sorted.sort();
    sorted.dedup();

    let mut list = ProjectList::default();
    for path in sorted {
        let parsed = vault
            .read_note(&path)
            .map_err(ProjectLoadError::from)
            .and_then(|content| parse(&path, &content.text).map_err(ProjectLoadError::from));
        match parsed {
            Ok(Some(project)) => list.projects.push(ProjectRecord { path, project }),
            Ok(None) => {}
            Err(error) => list.errors.push(ProjectFileError { path, error }),
        }
    }
    list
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

    proptest! {
        #[test]
        fn arbitrary_text_never_panics(text in any::<String>()) {
            let _ = parse("p.md", &text);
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
