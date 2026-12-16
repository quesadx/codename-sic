// Desktop-only: D-0058 web limits do not apply.
#![allow(clippy::disallowed_methods)]
#![allow(clippy::unwrap_used)]

use app_core::fs;
use std::ffi::OsStr;
use std::path::Path;

use app_core::vault::{Vault, VaultError};
use tempfile::TempDir;

const EXPECTED: [&str; 2] = ["alpha.md", "folder/beta.md"];

fn write_file(path: &Path, contents: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn fixture() -> (TempDir, Vault) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("vault");
    write_file(&root.join("alpha.md"), "alpha");
    write_file(&root.join("folder/beta.md"), "beta");
    write_file(&root.join(".obsidian/workspace.md"), "config");
    write_file(&root.join(".git/hooks/note.md"), "git");
    write_file(&root.join("target/generated.md"), "build");
    write_file(&root.join("ignored.md"), "ignored");
    write_file(&root.join("scratch/nested.md"), "scratch");
    write_file(&root.join("image.png"), "not markdown");
    write_file(&root.join(".gitignore"), "ignored.md\nscratch/\n");
    let vault = Vault::open(&root).unwrap();
    (temp, vault)
}

#[test]
fn missing_vault_is_not_found() {
    let temp = tempfile::tempdir().unwrap();
    let result = Vault::open(temp.path().join("missing"));
    assert!(matches!(result, Err(VaultError::NotFound(_))));
}

#[test]
fn file_instead_of_directory_is_rejected() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("vault.md");
    fs::write(&path, "not a folder").unwrap();

    assert!(matches!(
        Vault::open(&path),
        Err(VaultError::NotADirectory(_))
    ));
    assert!(matches!(
        Vault::create(&path),
        Err(VaultError::NotADirectory(_))
    ));
}

#[test]
fn create_makes_and_reopens_the_folder() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("nested/vault");
    let vault = Vault::create(&root).unwrap();

    assert!(vault.root().is_dir());
    assert_eq!(vault.root(), fs::canonicalize(&root).unwrap());
    assert!(Vault::create(&root).is_ok());
}

#[test]
fn lists_markdown_notes_and_respects_ignore_rules() {
    let (_temp, vault) = fixture();
    assert_eq!(vault.list_notes().unwrap(), EXPECTED);

    // A simulated sync/git checkout changes the tree without changing the vault.
    write_file(&vault.root().join("folder/new.md"), "new");
    assert_eq!(
        vault.list_notes().unwrap(),
        ["alpha.md", "folder/beta.md", "folder/new.md"]
    );
}

#[test]
fn lists_other_files_apart_from_notes_and_drawings() {
    let (_temp, vault) = fixture();
    let root = vault.root().to_path_buf();
    write_file(&root.join("folder/data.json"), "{}");
    write_file(&root.join("notes.pdf"), "pdf");
    write_file(
        &root.join("logo.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"4\"/></svg>",
    );

    let entries = vault.list_entries().unwrap();
    assert_eq!(
        entries.files,
        ["folder/data.json", "image.png", "logo.svg", "notes.pdf"]
    );
    assert_eq!(entries.notes, EXPECTED);
    assert!(entries.drawings.is_empty());
    assert_eq!(vault.list_notes().unwrap(), EXPECTED);
}

#[test]
fn ksic_plumbing_is_never_listed() {
    let (_temp, vault) = fixture();
    let root = vault.root().to_path_buf();
    write_file(&root.join("calendar/event.ics"), "BEGIN:VCALENDAR");
    write_file(&root.join("calendar/stray.md"), "a stray note");
    write_file(&root.join(".ksic/workspace.json"), "{}");
    write_file(&root.join(".ksic/notes.md"), "state");

    let entries = vault.list_entries().unwrap();
    assert_eq!(entries.notes, EXPECTED);
    assert_eq!(entries.folders, ["folder"]);
    for hidden in ["calendar", ".ksic"] {
        assert!(
            !entries.folders.iter().any(|path| path == hidden),
            "{hidden} listed as a folder"
        );
    }
}

#[test]
fn only_the_root_calendar_folder_is_plumbing() {
    let (_temp, vault) = fixture();
    let root = vault.root().to_path_buf();
    write_file(&root.join("calendar/stray.md"), "plumbing");
    write_file(&root.join("Uni/calendar/plan.md"), "the user's own folder");

    let entries = vault.list_entries().unwrap();
    assert!(entries.notes.contains(&"Uni/calendar/plan.md".to_owned()));
    assert!(entries.folders.contains(&"Uni/calendar".to_owned()));
    assert!(!entries.notes.contains(&"calendar/stray.md".to_owned()));
}

#[test]
fn the_walk_descends_into_repositories() {
    let (_temp, vault) = fixture();
    let root = vault.root().to_path_buf();
    // A `.git` file (worktree or submodule) counts like a directory; the root never does.
    write_file(&root.join(".git/HEAD"), "ref: refs/heads/main");
    write_file(&root.join("code/app/.git/HEAD"), "ref: refs/heads/main");
    write_file(&root.join("code/app/docs/design.md"), "# Design");
    write_file(&root.join("wt/.git"), "gitdir: ../elsewhere");

    let entries = vault.list_entries().unwrap();
    assert!(
        entries
            .notes
            .contains(&"code/app/docs/design.md".to_owned())
    );
    assert!(!entries.folders.iter().any(|path| path.contains(".git")));
}

#[test]
fn a_parent_ignore_file_does_not_hide_vault_notes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("notes");
    write_file(&root.join("kept.md"), "kept");
    fs::write(temp.path().join(".gitignore"), "*.md\n").unwrap();

    let vault = Vault::open(&root).unwrap();

    assert_eq!(vault.list_notes().unwrap(), ["kept.md"]);
}

#[test]
fn ignore_files_apply_per_folder_and_dot_ignore_outranks_gitignore() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("notes");
    write_file(&root.join("a.md"), "a");
    write_file(&root.join("drafts/b.md"), "b");
    write_file(&root.join("drafts/keep.md"), "keep");
    write_file(&root.join("drafts/sub/c.md"), "c");
    write_file(&root.join("other/b.md"), "b");
    // The root hides every `b.md` and the drafts folder's own file hides `sub/`.
    write_file(&root.join(".gitignore"), "b.md\n");
    write_file(&root.join("drafts/.gitignore"), "sub/\nkeep.md\n");
    // `.ignore` is closer than `.gitignore`, so it brings `keep.md` back.
    write_file(&root.join("drafts/.ignore"), "!keep.md\n");

    let vault = Vault::open(&root).unwrap();

    assert_eq!(
        vault.list_notes().unwrap(),
        ["a.md", "drafts/keep.md"],
        "nested rules apply below their folder only"
    );
    assert_eq!(vault.list_folders().unwrap(), ["drafts", "other"]);
}

#[test]
fn one_walk_lists_the_same_notes_and_folders_as_the_two_lists() {
    let (_temp, vault) = fixture();
    vault.create_folder("empty").unwrap();
    vault.create_folder("empty/nested").unwrap();

    let entries = vault.list_entries().unwrap();
    assert_eq!(entries.notes, vault.list_notes().unwrap());
    assert_eq!(entries.folders, vault.list_folders().unwrap());
    assert_eq!(entries.folders, ["empty", "empty/nested", "folder"]);
}

#[test]
fn read_note_returns_the_metadata_of_the_same_file() {
    let (_temp, vault) = fixture();
    let (content, metadata) = vault.read_note_with_metadata("alpha.md").unwrap();

    assert_eq!(content.text, "alpha");
    assert_eq!(metadata.len() as usize, content.text.len());
    assert_eq!(&content.hash, &blake3::hash(content.text.as_bytes()));
}

#[test]
fn lists_folders_including_empty_ones() {
    let (_temp, vault) = fixture();
    assert_eq!(vault.list_folders().unwrap(), ["folder"]);

    vault.create_folder("empty").unwrap();
    vault.create_folder("empty/nested").unwrap();
    assert_eq!(
        vault.list_folders().unwrap(),
        ["empty", "empty/nested", "folder"]
    );

    // `.gitignore`, hidden and generated folders stay out of the tree.
    for hidden in [".obsidian", ".git", "target", "scratch"] {
        assert!(
            !vault
                .list_folders()
                .unwrap()
                .iter()
                .any(|path| path == hidden)
        );
    }
}

#[test]
fn create_folder_refuses_existing_and_outside_paths() {
    let (_temp, vault) = fixture();
    vault.create_folder("folder").unwrap_err();
    assert!(matches!(
        vault.create_folder("folder"),
        Err(VaultError::AlreadyExists(path)) if path == "folder"
    ));
    assert!(matches!(
        vault.create_folder("../outside"),
        Err(VaultError::InvalidPath(_))
    ));
    assert!(matches!(
        vault.create_folder("missing/child"),
        Err(VaultError::Io { .. })
    ));
}

#[test]
fn rename_moves_notes_and_folders() {
    let (_temp, vault) = fixture();

    vault.rename("folder/beta.md", "folder/gamma.md").unwrap();
    assert_eq!(vault.read_note("folder/gamma.md").unwrap().text, "beta");
    assert!(matches!(
        vault.rename("alpha.md", "folder/gamma.md"),
        Err(VaultError::AlreadyExists(path)) if path == "folder/gamma.md"
    ));
    assert!(matches!(
        vault.rename("alpha.md", "../escape.md"),
        Err(VaultError::InvalidPath(_))
    ));

    vault.rename("folder", "renamed").unwrap();
    assert_eq!(
        vault.list_notes().unwrap(),
        ["alpha.md", "renamed/gamma.md"]
    );
    assert_eq!(vault.list_folders().unwrap(), ["renamed"]);
}

#[test]
fn a_case_only_rename_keeps_the_note() {
    let (_temp, vault) = fixture();
    vault.rename("alpha.md", "Alpha.md").unwrap();
    assert_eq!(vault.read_note("Alpha.md").unwrap().text, "alpha");
    // A different note with that name is still refused.
    assert!(matches!(
        vault.rename("folder/beta.md", "Alpha.md"),
        Err(VaultError::AlreadyExists(_))
    ));
}

#[test]
fn trash_moves_an_entry_into_a_vault_local_bin() {
    let (_temp, vault) = fixture();
    assert_eq!(vault.trash("alpha.md").unwrap(), ".trash/alpha.md");
    assert!(!vault.root().join("alpha.md").exists());
    assert_eq!(
        fs::read_to_string(vault.root().join(".trash/alpha.md")).unwrap(),
        "alpha"
    );

    // A second entry with the same name keeps both.
    vault.create_note("alpha.md", "again").unwrap();
    assert_eq!(vault.trash("alpha.md").unwrap(), ".trash/alpha 2.md");

    // Folders move whole, and the bin stays out of the note list.
    assert_eq!(vault.trash("folder").unwrap(), ".trash/folder");
    assert!(vault.list_notes().unwrap().is_empty());
    assert!(vault.root().join(".trash/folder/beta.md").is_file());
}

#[test]
fn round_trip_is_byte_exact() {
    let (_temp, vault) = fixture();
    let text = "first\r\nsecond\nno trailing newline 🦀";

    let hash = vault.write_note("folder/round.md", text).unwrap();
    assert_eq!(hash, blake3::hash(text.as_bytes()));

    let note = vault.read_note("folder/round.md").unwrap();
    assert_eq!(note.text, text);
    assert_eq!(note.hash, hash);
    assert_eq!(
        fs::read(vault.root().join("folder/round.md")).unwrap(),
        text.as_bytes()
    );
}

#[test]
fn read_preserves_existing_bytes() {
    let (_temp, vault) = fixture();
    let bytes = b"crlf\r\nline\nno newline at end";
    write_file(&vault.root().join("folder/preset.md"), bytes);

    let note = vault.read_note("folder/preset.md").unwrap();
    assert_eq!(note.text.as_bytes(), bytes);
    assert_eq!(note.hash, blake3::hash(bytes));
}

#[test]
fn write_leaves_no_temp_file() {
    let (_temp, vault) = fixture();
    vault.write_note("folder/beta.md", "updated").unwrap();

    let names: Vec<_> = fs::read_dir(vault.root().join("folder"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, [OsStr::new("beta.md")]);
}

#[test]
fn create_note_refuses_to_replace_an_existing_file() {
    let (_temp, vault) = fixture();
    let hash = vault.create_note("folder/new.md", "new").unwrap();
    assert_eq!(hash, blake3::hash(b"new"));
    assert_eq!(vault.read_note("folder/new.md").unwrap().text, "new");

    assert!(matches!(
        vault.create_note("folder/new.md", "other"),
        Err(VaultError::AlreadyExists(path)) if path == "folder/new.md"
    ));
    assert_eq!(vault.read_note("folder/new.md").unwrap().text, "new");

    vault
        .create_note_bytes("folder/raw.md", &[0xff, 0xfe])
        .unwrap();
    assert_eq!(
        fs::read(vault.root().join("folder/raw.md")).unwrap(),
        [0xff, 0xfe]
    );
}

#[cfg(unix)]
#[test]
fn write_preserves_existing_mode() {
    use std::os::unix::fs::PermissionsExt;

    let (_temp, vault) = fixture();
    let path = vault.root().join("alpha.md");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

    vault.write_note("alpha.md", "mode").unwrap();

    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o640);
}

#[test]
fn traversal_is_rejected() {
    let (temp, vault) = fixture();
    let outside = temp.path().join("outside.md");

    for bad in [
        "../outside.md",
        "folder/../../outside.md",
        "/etc/passwd",
        "",
    ] {
        assert!(
            matches!(vault.read_note(bad), Err(VaultError::InvalidPath(_))),
            "read accepted {bad:?}"
        );
        assert!(
            matches!(vault.write_note(bad, "x"), Err(VaultError::InvalidPath(_))),
            "write accepted {bad:?}"
        );
    }
    assert!(!outside.exists());
}

#[cfg(unix)]
#[test]
fn symlink_escape_is_rejected() {
    use std::os::unix::fs::symlink;

    let (temp, vault) = fixture();
    let outside = temp.path().join("outside");
    write_file(&outside.join("secret.md"), "secret");
    symlink(outside.join("secret.md"), vault.root().join("link.md")).unwrap();
    symlink(&outside, vault.root().join("linkdir")).unwrap();

    assert!(matches!(
        vault.read_note("link.md"),
        Err(VaultError::OutsideVault(_))
    ));
    assert!(matches!(
        vault.read_note("linkdir/secret.md"),
        Err(VaultError::OutsideVault(_))
    ));
    assert!(matches!(
        vault.write_note("link.md", "overwritten"),
        Err(VaultError::OutsideVault(_))
    ));
    assert_eq!(
        fs::read_to_string(outside.join("secret.md")).unwrap(),
        "secret"
    );
    assert_eq!(vault.list_notes().unwrap(), EXPECTED);
}

#[test]
fn invalid_utf8_is_a_typed_error() {
    let (_temp, vault) = fixture();
    write_file(&vault.root().join("bad.md"), [0x66, 0x6f, 0x80]);

    match vault.read_note("bad.md") {
        Err(VaultError::InvalidUtf8(path)) => {
            assert_eq!(path, vault.root().join("bad.md"));
        }
        other => panic!("unexpected result: {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn permission_denied_write_is_an_io_error() {
    use std::os::unix::fs::PermissionsExt;

    let (_temp, vault) = fixture();
    let dir = vault.root().join("folder");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();

    if fs::write(dir.join("probe"), b"x").is_ok() {
        // Running as root: the OS permits the write, so the scenario cannot be set up.
        fs::remove_file(dir.join("probe")).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }

    let result = vault.write_note("folder/beta.md", "denied");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();

    match result {
        Err(VaultError::Io { source, .. }) => {
            assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
        }
        other => panic!("unexpected result: {other:?}"),
    }
    assert_eq!(vault.read_note("folder/beta.md").unwrap().text, "beta");
}

#[test]
fn trash_errors_when_every_name_is_taken_and_keeps_earlier_files() {
    let temp = tempfile::tempdir().unwrap();
    let vault = Vault::create(temp.path().join("vault")).unwrap();
    for round in 0..999 {
        vault
            .create_note("a.md", &format!("round {round}"))
            .unwrap();
        vault.trash("a.md").unwrap();
    }
    vault.create_note("a.md", "last").unwrap();

    assert!(matches!(vault.trash("a.md"), Err(VaultError::TrashFull(_))));

    assert_eq!(vault.read_note("a.md").unwrap().text, "last");
    assert_eq!(vault.read_note(".trash/a.md").unwrap().text, "round 0");
    assert_eq!(
        vault.read_note(".trash/a 999.md").unwrap().text,
        "round 998"
    );
}

#[test]
fn rename_moves_a_file_without_leaving_a_link_behind() {
    let (_temp, vault) = fixture();
    vault.rename("alpha.md", "omega.md").unwrap();

    assert!(matches!(
        vault.read_note("alpha.md"),
        Err(VaultError::Io { .. })
    ));
    assert_eq!(vault.read_note("omega.md").unwrap().text, "alpha");
    assert!(matches!(
        vault.rename("omega.md", "folder/beta.md"),
        Err(VaultError::AlreadyExists(_))
    ));
    assert_eq!(vault.read_note("folder/beta.md").unwrap().text, "beta");
    assert_eq!(vault.read_note("omega.md").unwrap().text, "alpha");
}

#[cfg(unix)]
#[test]
fn list_entries_skips_an_unreadable_folder_instead_of_failing() {
    use std::os::unix::fs::PermissionsExt;

    let (temp, vault) = fixture();
    let locked = temp.path().join("vault/locked");
    write_file(&locked.join("hidden.md"), "hidden");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let restricted = fs::read_dir(&locked).is_err();

    let result = vault.list_entries();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    if restricted {
        let entries = result.unwrap();
        assert!(entries.notes.contains(&"alpha.md".to_owned()));
        assert!(entries.folders.contains(&"locked".to_owned()));
    }
}

#[test]
fn oversized_notes_are_rejected_with_a_typed_error() {
    let (temp, vault) = fixture();
    let big = temp.path().join("vault/big.md");
    let file = fs::File::create(&big).unwrap();
    file.set_len(app_core::vault::MAX_NOTE_BYTES + 1).unwrap();
    drop(file);

    assert!(matches!(
        vault.read_note("big.md"),
        Err(VaultError::TooLarge { .. })
    ));
}

#[test]
fn a_read_only_note_is_never_replaced() {
    let (_dir, vault) = fixture();
    let path = vault.root().join("alpha.md");
    let before = fs::read(&path).unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();

    let error = vault.write_note("alpha.md", "overwrite").unwrap_err();
    assert!(error.to_string().contains("read-only"), "{error}");
    assert_eq!(fs::read(&path).unwrap(), before);
    // No temp file is left behind.
    let leftovers: Vec<_> = fs::read_dir(vault.root())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
}

#[test]
fn lists_only_the_svg_files_ksic_wrote_as_drawings() {
    let (_temp, vault) = fixture();
    let root = vault.root().to_path_buf();
    let ours = app_draw::to_svg(&app_draw::Scene::new());
    write_file(&root.join("sketch.svg"), &ours);
    write_file(&root.join("folder/flow.svg"), &ours);
    write_file(
        &root.join("logo.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"4\"/></svg>",
    );
    write_file(&root.join(".hidden/secret.svg"), &ours);

    let entries = vault.list_entries().unwrap();
    assert_eq!(entries.drawings, ["folder/flow.svg", "sketch.svg"]);
    assert_eq!(entries.notes, EXPECTED, "drawings are not notes");
}

#[test]
fn a_drawing_is_created_renamed_and_trashed_like_a_note() {
    let (_temp, vault) = fixture();
    let svg = app_draw::to_svg(&app_draw::Scene::new());
    vault.create_note("a.svg", &svg).unwrap();
    assert_eq!(vault.list_entries().unwrap().drawings, ["a.svg"]);
    vault.rename("a.svg", "folder/b.svg").unwrap();
    assert_eq!(vault.list_entries().unwrap().drawings, ["folder/b.svg"]);
    let read = vault.read_note("folder/b.svg").unwrap();
    assert!(app_draw::from_svg(&read.text).is_ok());
    vault.trash("folder/b.svg").unwrap();
    assert!(vault.list_entries().unwrap().drawings.is_empty());
}
