//! The vault tree: folder expansion, the folded-folder preference and the
//! create, rename, trash and reveal actions behind its menus.

use super::motion::{ENTER, row_enter};
use super::*;
use gpui_kit::{ClipboardItem, MouseButton, MouseDownEvent};

/// One visible row of the Notes tree.
///
/// `name` is the label the row shows, precomputed because the virtual list
/// rebuilds every visible row each frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TreeRow {
    Folder {
        path: SharedString,
        name: SharedString,
        depth: usize,
        expanded: bool,
    },
    Note {
        path: SharedString,
        name: SharedString,
        index: usize,
        depth: usize,
    },
    /// A drawing; it sits after the notes of its folder.
    Drawing {
        path: SharedString,
        name: SharedString,
        depth: usize,
    },
    /// Any other vault file; it sits after the drawings of its folder.
    File {
        path: SharedString,
        name: SharedString,
        icon: &'static str,
        depth: usize,
    },
}

#[derive(Default)]
struct Branch<'a> {
    folders: BTreeMap<&'a str, Branch<'a>>,
    /// Note path and vault index, in list order.
    notes: Vec<(&'a str, usize)>,
    drawings: Vec<&'a str>,
    files: Vec<&'a str>,
}

/// One note whose text must change after a rename or move.
struct LinkRewrite {
    /// New vault path the rewritten text is written to.
    path: String,
    text: String,
}

/// What the background half of a rename or move hands back to the UI thread.
struct RetargetOutcome {
    /// The rename's own result; nothing else ran if it failed or the pass refused.
    result: Result<(), String>,
    /// Registry, calendar and link-write failures, reported after the rename.
    failures: Vec<String>,
    /// Rewritten notes, at their new paths, for the open tabs to pick up.
    written: Vec<(String, NoteContent)>,
}

/// Old path to new path for every note under `from`, plus the resolvers before and
/// after; None when nothing under `from` is a note, so no link can change.
fn rename_plan(
    notes: &[String],
    from: &str,
    to: &str,
) -> Option<(BTreeMap<String, String>, Resolver, Resolver)> {
    let renamed: BTreeMap<String, String> = notes
        .iter()
        .filter_map(|path| {
            let rest = path.strip_prefix(from)?;
            (rest.is_empty() || rest.starts_with('/'))
                .then(|| (path.clone(), format!("{to}{rest}")))
        })
        .collect();
    if renamed.is_empty() {
        return None;
    }
    let old = Resolver::new(notes);
    let mut new_paths: Vec<String> = notes
        .iter()
        .map(|path| renamed.get(path).cloned().unwrap_or_else(|| path.clone()))
        .collect();
    new_paths.sort();
    Some((renamed, old, Resolver::new(&new_paths)))
}

/// The disk half of a rename or move: read and parse every note, then rename and write.
///
/// `dirty` is the open buffers with unsaved edits when the work started; a note that
/// would be rewritten while in it refuses the move before anything changes.
fn retarget_work(
    vault: &Vault,
    notes: &[String],
    from: &str,
    to: &str,
    action: &str,
    dirty: &BTreeSet<String>,
) -> RetargetOutcome {
    let mut outcome = RetargetOutcome {
        result: Ok(()),
        failures: Vec::new(),
        written: Vec::new(),
    };
    let mut rewrites = Vec::new();
    if let Some((renamed, old, new)) = rename_plan(notes, from, to) {
        for path in notes {
            let Ok(content) = vault.read_note(path) else {
                continue;
            };
            let Some(text) = old.rewrite_links(&new, path, &content.text, &renamed) else {
                continue;
            };
            if dirty.contains(path) {
                outcome.result = Err(format!(
                    "Unsaved changes: save {path} before {action} {from}."
                ));
                return outcome;
            }
            let new_path = renamed.get(path).cloned().unwrap_or_else(|| path.clone());
            rewrites.push(LinkRewrite {
                path: new_path,
                text,
            });
        }
    }
    if let Err(error) = vault.rename(from, to) {
        outcome.result = Err(match error {
            VaultError::AlreadyExists(path) => {
                format!("A file or folder named {path} already exists.")
            }
            other => other.to_string(),
        });
        return outcome;
    }
    // Event links follow the move too (D-0052); a vault without a calendar has none.
    match CalendarStore::open(vault.root().join(CALENDAR_DIR)) {
        Ok(store) => {
            if let Err(error) = store.retarget_links(from, to) {
                outcome.failures.push(format!("calendar: {error}"));
            }
        }
        Err(StoreError::FolderNotFound(_)) => {}
        Err(error) => outcome.failures.push(format!("calendar: {error}")),
    }
    for rewrite in rewrites {
        match vault.write_note(&rewrite.path, &rewrite.text) {
            Ok(hash) => outcome.written.push((
                rewrite.path,
                NoteContent {
                    text: rewrite.text,
                    hash,
                },
            )),
            Err(error) => outcome.failures.push(format!("{}: {error}", rewrite.path)),
        }
    }
    outcome
}

/// The flattened tree and the row sizes its virtual list renders.
///
/// `sizes` holds one entry per row, so the list and the rows cannot disagree.
#[derive(Default)]
pub(super) struct TreeRows {
    rows: Vec<TreeRow>,
    sizes: Rc<Vec<Size<Pixels>>>,
}

impl TreeRows {
    /// Flatten `view` into rows.
    pub(super) fn build(
        view: &VaultView,
        collapsed: &BTreeSet<String>,
        row_height: Pixels,
        show_extensions: bool,
    ) -> Self {
        let rows = tree_rows(
            &view.folders,
            &view.notes,
            &view.drawings,
            &view.files,
            collapsed,
            show_extensions,
        );
        let sizes = Rc::new(vec![size(px(0.), row_height); rows.len()]);
        Self { rows, sizes }
    }

    /// Note indexes in the order the tree shows them.
    pub(super) fn visible_notes(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().filter_map(|row| match row {
            TreeRow::Note { index, .. } => Some(*index),
            TreeRow::Folder { .. } | TreeRow::Drawing { .. } | TreeRow::File { .. } => None,
        })
    }
}

/// Height of one tree row in pixels, which the virtual list needs up front.
pub(super) fn tree_row_height(zoom: f32) -> Pixels {
    px(BASE_FONT_SIZE * zoom * scale::ROW)
}

/// Flatten the vault into the rows the sidebar shows.
///
/// Folders come before notes at every level, so a folder's notes follow it.
// Folder order is the point of the tree, so it is built from the vault lists
// once per change, not once per frame.
// shortcut: the whole tree is rebuilt on a tree change, upgrade when a vault
// changes faster than a person folds it.
pub(super) fn tree_rows(
    folders: &[String],
    notes: &[String],
    drawings: &[String],
    files: &[String],
    collapsed: &BTreeSet<String>,
    show_extensions: bool,
) -> Vec<TreeRow> {
    let mut root = Branch::default();
    for folder in folders {
        let mut branch = &mut root;
        for (end, _) in folder.match_indices('/') {
            branch = branch.folders.entry(&folder[..end]).or_default();
        }
        branch.folders.entry(folder.as_str()).or_default();
    }
    for (index, path) in notes.iter().enumerate() {
        let parent = match path.rsplit_once('/') {
            Some((parent, _)) => parent,
            None => "",
        };
        let mut branch = &mut root;
        for (end, _) in parent.match_indices('/') {
            branch = branch.folders.entry(&parent[..end]).or_default();
        }
        if !parent.is_empty() {
            branch = branch.folders.entry(parent).or_default();
        }
        branch.notes.push((path, index));
    }
    for path in drawings {
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let mut branch = &mut root;
        for (end, _) in parent.match_indices('/') {
            branch = branch.folders.entry(&parent[..end]).or_default();
        }
        if !parent.is_empty() {
            branch = branch.folders.entry(parent).or_default();
        }
        branch.drawings.push(path);
    }
    for path in files {
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let mut branch = &mut root;
        for (end, _) in parent.match_indices('/') {
            branch = branch.folders.entry(&parent[..end]).or_default();
        }
        if !parent.is_empty() {
            branch = branch.folders.entry(parent).or_default();
        }
        branch.files.push(path);
    }
    let mut rows = Vec::with_capacity(folders.len() + notes.len() + drawings.len() + files.len());
    push_rows(&root, 0, collapsed, show_extensions, &mut rows);
    rows
}

fn push_rows(
    branch: &Branch<'_>,
    depth: usize,
    collapsed: &BTreeSet<String>,
    show_extensions: bool,
    rows: &mut Vec<TreeRow>,
) {
    for (path, child) in &branch.folders {
        let path = SharedString::from(*path);
        let expanded = !collapsed.contains(path.as_str());
        rows.push(TreeRow::Folder {
            name: row_name(&path, show_extensions),
            path,
            depth,
            expanded,
        });
        if expanded {
            push_rows(child, depth + 1, collapsed, show_extensions, rows);
        }
    }
    for (path, index) in &branch.notes {
        let path = SharedString::from(*path);
        rows.push(TreeRow::Note {
            name: row_name(&path, show_extensions),
            path,
            index: *index,
            depth,
        });
    }
    for path in &branch.drawings {
        let path = SharedString::from(*path);
        rows.push(TreeRow::Drawing {
            name: row_name(&path, show_extensions),
            path,
            depth,
        });
    }
    for path in &branch.files {
        let path = SharedString::from(*path);
        let leaf = path.rsplit('/').next().unwrap_or(path.as_ref());
        rows.push(TreeRow::File {
            name: SharedString::from(leaf),
            icon: file_icon(leaf),
            path,
            depth,
        });
    }
}

/// The label a row shows: the path's last segment, with its suffix only when
/// file extensions are shown.
fn row_name(path: &str, show_extensions: bool) -> SharedString {
    let name = path.rsplit('/').next().unwrap_or(path);
    SharedString::from(display_name(name, show_extensions))
}

/// The muted Lucide icon for a file the engine cannot open, by extension.
pub(super) fn file_icon(name: &str) -> &'static str {
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some(
            "txt" | "md" | "markdown" | "mdx" | "pdf" | "doc" | "docx" | "odt" | "rtf" | "pages"
            | "tex" | "epub",
        ) => "icons/file-text.svg",
        Some(
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "ico" | "avif"
            | "heic" | "heif" | "psd" | "ai" | "svg",
        ) => "icons/file-image.svg",
        Some(
            "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py" | "go" | "c" | "h" | "cc"
            | "cpp" | "hpp" | "cs" | "java" | "kt" | "kts" | "swift" | "rb" | "php" | "lua" | "r"
            | "scala" | "dart" | "ex" | "exs" | "erl" | "hs" | "ml" | "clj" | "zig" | "nim" | "sh"
            | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" | "html" | "htm" | "css" | "scss"
            | "sass" | "less" | "vue" | "svelte" | "astro" | "sql" | "graphql" | "gql" | "proto"
            | "nix",
        ) => "icons/file-code.svg",
        Some(
            "json" | "jsonc" | "json5" | "toml" | "yaml" | "yml" | "xml" | "ini" | "cfg" | "conf"
            | "env" | "properties" | "plist",
        ) => "icons/file-braces.svg",
        Some(
            "mp3" | "wav" | "flac" | "ogg" | "oga" | "m4a" | "aac" | "opus" | "mid" | "midi"
            | "aiff",
        ) => "icons/file-music.svg",
        Some(
            "mp4" | "m4v" | "mov" | "mkv" | "avi" | "webm" | "wmv" | "flv" | "mpg" | "mpeg" | "ogv"
            | "3gp",
        ) => "icons/file-video-camera.svg",
        Some(
            "zip" | "tar" | "gz" | "tgz" | "bz2" | "tbz2" | "xz" | "txz" | "zst" | "7z" | "rar"
            | "lz4" | "lzma" | "iso" | "dmg",
        ) => "icons/file-archive.svg",
        Some("csv" | "tsv" | "xls" | "xlsx" | "ods" | "numbers") => "icons/file-spreadsheet.svg",
        Some("pem" | "crt" | "cer" | "key" | "pub" | "asc" | "gpg" | "p12" | "pfx" | "jks") => {
            "icons/file-key.svg"
        }
        Some("ttf" | "otf" | "woff" | "woff2" | "eot") => "icons/file-type.svg",
        Some("ics") => "icons/calendar.svg",
        _ => "icons/file.svg",
    }
}

/// A filename as the UI shows it: with its suffix only when extensions are shown,
/// otherwise without the Markdown or SVG suffix.
pub(super) fn display_name(name: &str, show_extensions: bool) -> &str {
    if show_extensions {
        return name;
    }
    name.strip_suffix(".md")
        .or_else(|| name.strip_suffix(".svg"))
        .unwrap_or(name)
}

impl Shell {
    /// The Notes pane: its create controls, then every visible row.
    pub(super) fn notes_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let Some(vault) = &self.vault else {
            return empty_state("sidebar-empty", "No vault open", theme.foreground)
                .into_any_element();
        };

        let body = div().id("notes-body").flex_1().min_h_0().flex().flex_col();

        if vault.notes.is_empty()
            && vault.drawings.is_empty()
            && vault.files.is_empty()
            && vault.folders.is_empty()
        {
            return body.child(Self::notes_empty_state(cx)).into_any_element();
        }

        let sizes = self.tree.sizes.clone();

        body.child(
            div()
                .id("note-list")
                .test_support()
                .map(|list| {
                    motion::smooth_wheel(list, &self.tree_scroll, self.layout.smooth_scroll)
                })
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .context_menu({
                    let shell = cx.entity().downgrade();
                    move |menu, _, _| new_entry_menu(menu, shell.clone(), None)
                })
                // Only the rows in view are built, so a 5,000-note vault costs
                // the same per frame as a 50-note one.
                .child(
                    v_virtual_list(
                        cx.entity(),
                        "note-tree",
                        sizes,
                        move |shell, range, _, cx| {
                            let selected = shell.vault.as_ref().and_then(|vault| vault.selected);
                            let reveal = shell.tree_reveal.as_ref();
                            shell.tree.rows[range]
                                .iter()
                                .map(|row| {
                                    let settling = reveal.and_then(|(folder, seq)| {
                                        let path = match row {
                                            TreeRow::Folder { path, .. }
                                            | TreeRow::Note { path, .. }
                                            | TreeRow::Drawing { path, .. }
                                            | TreeRow::File { path, .. } => path,
                                        };
                                        (path.as_ref() != folder && in_entry(path, folder))
                                            .then_some(*seq)
                                    });
                                    Self::tree_row(row, selected, settling, cx)
                                })
                                .collect()
                        },
                    )
                    .track_scroll(&self.tree_scroll)
                    .flex_1()
                    .min_h_0(),
                ),
        )
        .into_any_element()
    }

    fn notes_empty_state(cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .child(empty_state_hint(
                "sidebar-empty",
                "No notes yet",
                "Create one to start writing.",
                cx,
            ))
            .child(
                // The same inline ghost actions as the other empty panes; the
                // rail repeats them but the empty pane should carry its next step.
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .child(
                        Button::new("empty-new-note")
                            .label("New note")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_entry_prompt(
                                    PaletteMode::NewNote,
                                    None,
                                    None,
                                    window,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        Button::new("empty-new-folder")
                            .label("New folder")
                            .small()
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.open_entry_prompt(
                                    PaletteMode::NewFolder,
                                    None,
                                    None,
                                    window,
                                    cx,
                                );
                            })),
                    ),
            )
            .into_any_element()
    }

    fn tree_row(
        row: &TreeRow,
        selected: Option<usize>,
        settling: Option<u64>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let foreground = theme.sidebar_foreground;
        let muted = theme.muted_foreground;
        let active_background = theme.list_active;
        let hover_background = theme.list_hover;
        let row_path = match row {
            TreeRow::Folder { path, .. }
            | TreeRow::Note { path, .. }
            | TreeRow::Drawing { path, .. }
            | TreeRow::File { path, .. } => path.clone(),
        };

        let row = match row {
            TreeRow::Folder {
                path,
                name,
                depth,
                expanded,
            } => {
                let depth = *depth;
                let expanded = *expanded;
                let target = path.clone();
                let menu_target = path.clone();
                let label = format!("{name}, folder");
                let content = div()
                    .id(format!("folder-body-{path}"))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap_1()
                    .size_full()
                    .child(
                        Icon::new(if expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .size(rems(scale::ICON_SM))
                        .text_color(muted),
                    )
                    .child(
                        Icon::default()
                            .path(if expanded {
                                "icons/folder-open.svg"
                            } else {
                                "icons/folder.svg"
                            })
                            .size(rems(scale::ICON_SM))
                            .text_color(muted),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()));
                let content = match settling {
                    Some(seq) => row_enter(content, format!("tree-reveal-{seq}-{row_path}"))
                        .into_any_element(),
                    None => content.into_any_element(),
                };
                div()
                    .id(format!("folder-{path}"))
                    .role(Role::Button)
                    .aria_expanded(expanded)
                    .aria_label(label)
                    .test_support()
                    .flex_shrink_0()
                    // The list sizes rows to their content; a full row is what
                    // lets a long name ellipsize instead of widening the list.
                    .w_full()
                    .flex()
                    .h(rems(scale::ROW))
                    .pl(rems(scale::X2 + depth as f32 * scale::TREE_INDENT))
                    .pr_3()
                    .cursor_pointer()
                    .overflow_hidden()
                    .text_sm()
                    .text_color(foreground)
                    .hover(move |row| row.bg(hover_background))
                    // The menu acts on the folder; a note highlight would name
                    // a different row.
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _: &MouseDownEvent, _, cx| {
                            if let Some(vault) = &mut this.vault {
                                vault.selected = None;
                            }
                            cx.notify();
                        }),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_folder(&target, cx);
                    }))
                    .context_menu({
                        let shell = cx.entity().downgrade();
                        move |menu, _, _| folder_menu(menu, shell.clone(), menu_target.clone())
                    })
                    .child(content)
                    .into_any_element()
            }
            TreeRow::Note {
                path,
                name,
                index,
                depth,
            } => {
                let index = *index;
                let depth = *depth;
                let target = path.clone();
                let menu_target = path.clone();
                let content = div()
                    .id(format!("note-body-{index}"))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap_1()
                    .size_full()
                    .child(
                        Icon::default()
                            .path("icons/file-text.svg")
                            .size(rems(scale::ICON_SM))
                            .text_color(muted),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()));
                let content = match settling {
                    Some(seq) => row_enter(content, format!("tree-reveal-{seq}-{row_path}"))
                        .into_any_element(),
                    None => content.into_any_element(),
                };
                div()
                    .id(format!("note-{index}"))
                    .role(Role::ListItem)
                    .aria_selected(selected == Some(index))
                    .aria_label(path.clone())
                    .test_support()
                    .flex_shrink_0()
                    // The list sizes rows to their content; a full row is what
                    // lets a long name ellipsize instead of widening the list.
                    .w_full()
                    .flex()
                    .h(rems(scale::ROW))
                    .pl(rems(scale::X6 + depth as f32 * scale::TREE_INDENT))
                    .pr_3()
                    .cursor_pointer()
                    .overflow_hidden()
                    .text_sm()
                    .text_color(foreground)
                    .when(selected == Some(index), |row| row.bg(active_background))
                    .when(selected != Some(index), |row| {
                        row.hover(move |row| row.bg(hover_background))
                    })
                    // Right-click moves the tree cursor first, so the highlight
                    // names the row the menu acts on.
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            if let Some(vault) = &mut this.vault {
                                vault.selected = Some(index);
                            }
                            cx.notify();
                        }),
                    )
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        // A refresh can renumber the vault under the frame the
                        // pointer sees, so a row acts on its own path, never its
                        // old index.
                        if event.modifiers().secondary(cx) {
                            if note_listed(this, &target) {
                                this.open_note(target.to_string(), OpenMode::NewTab, window, cx);
                            }
                        } else {
                            this.open_vault_note(&target, window, cx);
                        }
                    }))
                    .context_menu({
                        let shell = cx.entity().downgrade();
                        move |menu, _, _| note_menu(menu, shell.clone(), menu_target.clone())
                    })
                    .child(content)
                    .into_any_element()
            }
            TreeRow::Drawing { path, name, depth } => {
                let depth = *depth;
                let target = path.clone();
                let menu_target = path.clone();
                div()
                    .id(format!("drawing-{path}"))
                    .role(Role::ListItem)
                    .aria_label(format!("{name}, drawing"))
                    .test_support()
                    .flex_shrink_0()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(rems(scale::ROW))
                    .pl(rems(scale::X6 + depth as f32 * scale::TREE_INDENT))
                    .pr_3()
                    .cursor_pointer()
                    .overflow_hidden()
                    .text_sm()
                    .text_color(foreground)
                    .hover(move |row| row.bg(hover_background))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_drawing(&target, window, cx);
                    }))
                    .context_menu({
                        let shell = cx.entity().downgrade();
                        move |menu, _, _| drawing_menu(menu, shell.clone(), menu_target.clone())
                    })
                    .child(
                        Icon::default()
                            .path("icons/pen-line.svg")
                            .size(rems(scale::ICON_SM))
                            .text_color(muted),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                    .into_any_element()
            }
            TreeRow::File {
                path,
                name,
                icon,
                depth,
            } => {
                let depth = *depth;
                let icon = *icon;
                let target = path.clone();
                let menu_target = path.clone();
                div()
                    .id(format!("file-{path}"))
                    .role(Role::ListItem)
                    .aria_label(format!("{name}, file"))
                    .test_support()
                    .flex_shrink_0()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(rems(scale::ROW))
                    .pl(rems(scale::X6 + depth as f32 * scale::TREE_INDENT))
                    .pr_3()
                    .cursor_pointer()
                    .overflow_hidden()
                    .text_sm()
                    .text_color(foreground)
                    .hover(move |row| row.bg(hover_background))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.open_file(&target, window, cx);
                    }))
                    .context_menu({
                        let shell = cx.entity().downgrade();
                        move |menu, _, _| file_menu(menu, shell.clone(), menu_target.clone())
                    })
                    .child(
                        Icon::default()
                            .path(icon)
                            .size(rems(scale::ICON_SM))
                            .text_color(muted),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                    .into_any_element()
            }
        };

        // A folder's rows drop in together over the one entrance figure; the
        // folder row itself was already on screen, and each row clips its own
        // body so a settling row never paints over the row above it. Like every
        // other dismissal, folding removes rows at once.
        row
    }
}

/// Whether the vault still lists `path`; a stale row must not open a tab for a
/// note that has left the listing.
pub(super) fn note_listed(shell: &Shell, path: &str) -> bool {
    shell.vault.as_ref().is_some_and(|vault| {
        vault
            .notes
            .binary_search_by(|note| note.as_str().cmp(path))
            .is_ok()
    })
}

/// Commands on a note row: open, rename, remove and reveal in place.
///
/// The actions follow the row's captured path: a refresh can renumber the
/// vault while the menu is open, so an index would name a different note.
fn note_menu(menu: PopupMenu, shell: WeakEntity<Shell>, path: SharedString) -> PopupMenu {
    let open = shell.clone();
    let new_tab = shell.clone();
    let rename = shell.clone();
    let move_to = shell.clone();
    let trash = shell.clone();
    let reveal = shell.clone();
    let open_path = path.clone();
    let new_tab_path = path.clone();
    let rename_path = path.clone();
    let move_path = path.clone();
    let trash_path = path.clone();
    let reveal_path = path.clone();
    menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
        let _ = open.update(cx, |this, cx| {
            this.open_vault_note(&open_path, window, cx);
        });
    }))
    .item(
        PopupMenuItem::new("Open in new tab").on_click(move |_, window, cx| {
            let _ = new_tab.update(cx, |this, cx| {
                if note_listed(this, &new_tab_path) {
                    this.open_note(new_tab_path.to_string(), OpenMode::NewTab, window, cx);
                }
            });
        }),
    )
    .separator()
    .item(
        PopupMenuItem::new("Rename…").on_click(move |_, window, cx| {
            let _ = rename.update(cx, |this, cx| this.rename_prompt(&rename_path, window, cx));
        }),
    )
    .item(
        PopupMenuItem::new("Move to folder…").on_click(move |_, window, cx| {
            let path = move_path.clone();
            let _ = move_to.update(cx, |this, cx| {
                this.open_entry_prompt(
                    PaletteMode::MoveEntry,
                    Some(path.to_string()),
                    None,
                    window,
                    cx,
                );
            });
        }),
    )
    .item(
        PopupMenuItem::new("Reveal in file manager").on_click(move |_, _, cx| {
            let _ = reveal.update(cx, |this, cx| this.reveal_entry(&reveal_path, cx));
        }),
    )
    .separator()
    .item(
        PopupMenuItem::new("Move to trash").on_click(move |_, window, cx| {
            let _ = trash.update(cx, |this, cx| this.trash_entry(&trash_path, window, cx));
        }),
    )
}

/// Commands on a drawing row.
fn drawing_menu(menu: PopupMenu, shell: WeakEntity<Shell>, path: SharedString) -> PopupMenu {
    let open = shell.clone();
    let rename = shell.clone();
    let move_to = shell.clone();
    let reveal = shell.clone();
    let trash = shell.clone();
    let open_path = path.clone();
    let rename_path = path.clone();
    let move_path = path.clone();
    let reveal_path = path.clone();
    let trash_path = path.clone();
    let embed_path = path.clone();
    menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
        let _ = open.update(cx, |this, cx| this.open_drawing(&open_path, window, cx));
    }))
    .item(
        PopupMenuItem::new("Copy Markdown embed").on_click(move |_, _, cx| {
            // `![](path)` shows the drawing inside a note.
            cx.write_to_clipboard(ClipboardItem::new_string(format!("![]({embed_path})")));
        }),
    )
    .separator()
    .item(
        PopupMenuItem::new("Rename…").on_click(move |_, window, cx| {
            let _ = rename.update(cx, |this, cx| this.rename_prompt(&rename_path, window, cx));
        }),
    )
    .item(
        PopupMenuItem::new("Move to folder…").on_click(move |_, window, cx| {
            let path = move_path.clone();
            let _ = move_to.update(cx, |this, cx| {
                this.open_entry_prompt(
                    PaletteMode::MoveEntry,
                    Some(path.to_string()),
                    None,
                    window,
                    cx,
                );
            });
        }),
    )
    .item(
        PopupMenuItem::new("Reveal in file manager").on_click(move |_, _, cx| {
            let _ = reveal.update(cx, |this, cx| this.reveal_entry(&reveal_path, cx));
        }),
    )
    .separator()
    .item(
        PopupMenuItem::new("Move to trash").on_click(move |_, window, cx| {
            let _ = trash.update(cx, |this, cx| this.trash_entry(&trash_path, window, cx));
        }),
    )
}

/// Commands on an unsupported file row: open it, reveal it or remove it.
fn file_menu(menu: PopupMenu, shell: WeakEntity<Shell>, path: SharedString) -> PopupMenu {
    let open = shell.clone();
    let reveal = shell.clone();
    let trash = shell.clone();
    let open_path = path.clone();
    let reveal_path = path.clone();
    let trash_path = path.clone();
    menu.item(PopupMenuItem::new("Open").on_click(move |_, window, cx| {
        let _ = open.update(cx, |this, cx| {
            this.open_file(&open_path, window, cx);
        });
    }))
    .separator()
    .item(
        PopupMenuItem::new("Reveal in file manager").on_click(move |_, _, cx| {
            let _ = reveal.update(cx, |this, cx| this.reveal_entry(&reveal_path, cx));
        }),
    )
    .separator()
    .item(
        PopupMenuItem::new("Move to trash").on_click(move |_, window, cx| {
            let _ = trash.update(cx, |this, cx| this.trash_entry(&trash_path, window, cx));
        }),
    )
}

/// Commands on a folder row: create inside it, rename, move, remove or reveal it.
fn folder_menu(menu: PopupMenu, shell: WeakEntity<Shell>, path: SharedString) -> PopupMenu {
    let new_note = shell.clone();
    let new_drawing = shell.clone();
    let new_folder = shell.clone();
    let rename = shell.clone();
    let move_to = shell.clone();
    let trash = shell.clone();
    let reveal = shell.clone();
    let rename_path = path.clone();
    let move_path = path.clone();
    let trash_path = path.clone();
    let reveal_path = path.clone();
    let note_folder = path.clone();
    let drawing_folder = path.clone();
    let folder_parent = path.clone();
    let menu = menu
        .item(
            PopupMenuItem::new("New note…").on_click(move |_, window, cx| {
                let folder = note_folder.clone();
                let _ = new_note.update(cx, |this, cx| {
                    this.open_entry_prompt(
                        PaletteMode::NewNote,
                        Some(folder.to_string()),
                        None,
                        window,
                        cx,
                    );
                });
            }),
        )
        .item(
            PopupMenuItem::new("New drawing…").on_click(move |_, window, cx| {
                let folder = drawing_folder.clone();
                let _ = new_drawing.update(cx, |this, cx| {
                    this.open_entry_prompt(
                        PaletteMode::NewDrawing,
                        Some(folder.to_string()),
                        None,
                        window,
                        cx,
                    );
                });
            }),
        )
        .item(
            PopupMenuItem::new("New folder…").on_click(move |_, window, cx| {
                let folder = folder_parent.clone();
                let _ = new_folder.update(cx, |this, cx| {
                    this.open_entry_prompt(
                        PaletteMode::NewFolder,
                        Some(folder.to_string()),
                        None,
                        window,
                        cx,
                    );
                });
            }),
        )
        .separator();
    menu.item(
        PopupMenuItem::new("Rename…").on_click(move |_, window, cx| {
            let _ = rename.update(cx, |this, cx| this.rename_prompt(&rename_path, window, cx));
        }),
    )
    .item(
        PopupMenuItem::new("Move to folder…").on_click(move |_, window, cx| {
            let path = move_path.clone();
            let _ = move_to.update(cx, |this, cx| {
                this.open_entry_prompt(
                    PaletteMode::MoveEntry,
                    Some(path.to_string()),
                    None,
                    window,
                    cx,
                );
            });
        }),
    )
    .item(
        PopupMenuItem::new("Reveal in file manager").on_click(move |_, _, cx| {
            let _ = reveal.update(cx, |this, cx| this.reveal_entry(&reveal_path, cx));
        }),
    )
    .separator()
    .item(
        PopupMenuItem::new("Move to trash").on_click(move |_, window, cx| {
            let _ = trash.update(cx, |this, cx| this.trash_entry(&trash_path, window, cx));
        }),
    )
}

/// The empty area of the tree: create at the vault root.
fn new_entry_menu(menu: PopupMenu, shell: WeakEntity<Shell>, folder: Option<String>) -> PopupMenu {
    let note = shell.clone();
    let new_drawing = shell.clone();
    let new_folder = shell.clone();
    let note_folder = folder.clone();
    let drawing_folder = folder.clone();
    menu.item(
        PopupMenuItem::new("New note…").on_click(move |_, window, cx| {
            let folder = note_folder.clone();
            let _ = note.update(cx, |this, cx| {
                this.open_entry_prompt(PaletteMode::NewNote, folder, None, window, cx);
            });
        }),
    )
    .item(
        PopupMenuItem::new("New drawing…").on_click(move |_, window, cx| {
            let folder = drawing_folder.clone();
            let _ = new_drawing.update(cx, |this, cx| {
                this.open_entry_prompt(PaletteMode::NewDrawing, folder, None, window, cx);
            });
        }),
    )
    .item(
        PopupMenuItem::new("New folder…").on_click(move |_, window, cx| {
            let folder = folder.clone();
            let _ = new_folder.update(cx, |this, cx| {
                this.open_entry_prompt(PaletteMode::NewFolder, folder, None, window, cx);
            });
        }),
    )
}

impl Shell {
    /// Open a prompt with the folder it creates in, or the note it renames.
    pub(super) fn open_entry_prompt(
        &mut self,
        mode: PaletteMode,
        target: Option<String>,
        prefill: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.vault.is_none() || self.calendar_editor.is_some() {
            if self.calendar_editor.is_some() {
                self.show_notice(
                    Notice::danger("Save or cancel the event first.".to_owned()),
                    cx,
                );
                cx.notify();
            }
            return;
        }
        self.entry_message = None;
        self.notes_notice = None;
        self.open_palette(mode, window, cx);
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        palette.target = target;
        if let Some(prefill) = prefill {
            palette
                .state
                .update(cx, |state, cx| state.set_query(prefill, window, cx));
        }
    }

    pub(super) fn toggle_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.collapsed.remove(path) {
            // The rows drop in over the one entrance figure. The timer clears
            // the arm after it settles so rows scrolled back into view do not
            // replay it; a newer reveal bumps the arm and wins.
            let seq = self
                .tree_reveal
                .as_ref()
                .map_or(0, |(_, seq)| seq.wrapping_add(1));
            self.tree_reveal = Some((path.to_owned(), seq));
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(ENTER).await;
                this.update(cx, |this, cx| {
                    if this
                        .tree_reveal
                        .as_ref()
                        .is_some_and(|(_, current)| *current == seq)
                    {
                        this.tree_reveal = None;
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        } else {
            self.collapsed.insert(path.to_owned());
        }
        self.save_workspace();
        self.rebuild_tree();
        cx.notify();
    }

    /// Unfold every folder above `path`, so a keyboard move always lands on a row.
    pub(super) fn expand_to(&mut self, path: &str) {
        let Some((parent, _)) = path.rsplit_once('/') else {
            return;
        };
        let mut prefix = String::new();
        let mut changed = false;
        for part in parent.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(part);
            changed |= self.collapsed.remove(&prefix);
        }
        if changed {
            self.save_workspace();
            self.rebuild_tree();
        }
    }

    /// Re-list notes and folders after a change on disk.
    pub(super) fn reload_tree(&mut self) {
        let Some(view) = self.vault.as_mut() else {
            return;
        };
        let Ok(entries) = view.vault.list_entries() else {
            return;
        };
        // The selected row is a note, not a position: keep it on the same note
        // when a removal or rename shifts the indexes under it.
        let selected = view
            .selected
            .and_then(|index| view.notes.get(index).cloned());
        view.notes = entries.notes;
        view.drawings = entries.drawings;
        view.files = entries.files;
        view.folders = entries.folders;
        view.selected = selected.and_then(|path| {
            view.notes
                .binary_search_by(|note| note.as_str().cmp(&path))
                .ok()
        });
        // Fold state for a folder that no longer exists would silently apply to
        // a later folder with the same path; drop it with the folder.
        let before = self.collapsed.len();
        self.collapsed
            .retain(|folder| view.folders.binary_search(folder).is_ok());
        if self.collapsed.len() != before {
            self.save_workspace();
        }
        self.rebuild_tree();
        self.sync_selection();
    }

    /// Rebuild the cached tree after the note list, folding or zoom changed.
    pub(super) fn rebuild_tree(&mut self) {
        let height = tree_row_height(self.zoom);
        self.tree = match &self.vault {
            Some(view) => {
                TreeRows::build(view, &self.collapsed, height, self.layout.show_extensions)
            }
            None => TreeRows::default(),
        };
    }

    /// Move folding state from an old path prefix to its new one.
    fn remap_collapsed(&mut self, from: &str, to: &str) {
        let remapped: BTreeSet<String> = self
            .collapsed
            .iter()
            .map(|folder| match folder.strip_prefix(from) {
                Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("{to}{rest}"),
                _ => folder.clone(),
            })
            .collect();
        if remapped != self.collapsed {
            self.collapsed = remapped;
            self.save_workspace();
            self.rebuild_tree();
        }
    }

    /// Whether any open tab holds unsaved text for `path` or inside it.
    fn dirty_tree_entry(&self, path: &str, cx: &App) -> bool {
        self.notes()
            .any(|tab| in_entry(&tab.path, path) && tab.is_dirty(cx))
    }

    /// Create a note at the prompt's folder and open it in a new tab.
    pub(super) fn create_note(
        &mut self,
        title: &str,
        folder: Option<&str>,
        template: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = title.trim();
        if !valid_entry_name(title) {
            self.entry_message = Some(INVALID_NAME.to_owned());
            cx.notify();
            return;
        }
        let relative = join_path(folder, &markdown_file_name(title));
        if let Some(issue) = self.prompt_guard() {
            self.entry_message = Some(issue);
            cx.notify();
            return;
        }
        let result = {
            let Some(view) = self.vault.as_mut() else {
                self.close_palette(window, cx);
                return;
            };
            let text = template
                .and_then(|path| view.vault.read_note(path).ok())
                .map_or_else(String::new, |note| {
                    fill_template(&note.text, title, jiff::ZonedDateTime::now().date())
                });
            match view.vault.create_note(&relative, &text) {
                Ok(_) => Ok(false),
                // Existing notes are opened, never overwritten.
                Err(VaultError::AlreadyExists(_)) => Ok(true),
                Err(error) => Err(error.to_string()),
            }
        };
        match result {
            Ok(existed) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                if existed {
                    self.show_notice(
                        Notice::info(format!("{relative} already exists, so it was opened.")),
                        cx,
                    );
                }
                self.reload_tree();
                // A note created inside a folded folder would open in a tab the
                // tree does not show; unfold its ancestors first.
                self.expand_to(&relative);
                self.open_note(relative, OpenMode::NewTab, window, cx);
                cx.notify();
            }
            Err(message) => {
                self.entry_message = Some(sentence(&message));
                cx.notify();
            }
        }
    }

    /// Create an empty drawing at the prompt's folder and open it in a new tab.
    pub(super) fn create_drawing(
        &mut self,
        title: &str,
        folder: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = title.trim();
        if !valid_entry_name(title) {
            self.entry_message = Some(INVALID_NAME.to_owned());
            cx.notify();
            return;
        }
        if let Some(issue) = self.prompt_guard() {
            self.entry_message = Some(issue);
            cx.notify();
            return;
        }
        let relative = join_path(folder, &svg_file_name(title));
        let Some(view) = self.vault.as_mut() else {
            self.close_palette(window, cx);
            return;
        };
        let result = match view
            .vault
            .create_note(&relative, &app_draw::to_svg(&app_draw::Scene::new()))
        {
            Ok(_) => Ok(false),
            // An existing drawing is opened, never overwritten; any other file is not ours.
            Err(VaultError::AlreadyExists(_)) if view.drawings.contains(&relative) => Ok(true),
            Err(VaultError::AlreadyExists(_)) => {
                Err(format!("A file named {relative} already exists."))
            }
            Err(error) => Err(error.to_string()),
        };
        match result {
            Ok(existed) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                if existed {
                    self.show_notice(
                        Notice::info(format!("{relative} already exists, so it was opened.")),
                        cx,
                    );
                }
                self.reload_tree();
                self.expand_to(&relative);
                self.open_drawing(&relative, window, cx);
                cx.notify();
            }
            Err(message) => {
                self.entry_message = Some(sentence(&message));
                cx.notify();
            }
        }
    }

    /// `New note from template`: pick a note from `Templates/`, then name the new one.
    pub(super) fn new_from_template(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.template_choices().is_empty() {
            self.close_palette(window, cx);
            self.show_notice(
                Notice::danger("No templates: add notes to a Templates folder.".to_owned()),
                cx,
            );
            return;
        }
        self.open_palette(PaletteMode::Templates, window, cx);
    }

    /// The notes in the vault's top-level `Templates` folder.
    pub(super) fn template_choices(&self) -> Vec<String> {
        self.vault.as_ref().map_or_else(Vec::new, |view| {
            view.notes
                .iter()
                .filter(|path| {
                    path.strip_prefix("Templates/")
                        .is_some_and(|rest| !rest.contains('/'))
                })
                .cloned()
                .collect()
        })
    }

    /// Create a folder at the prompt's parent; it opens folded.
    pub(super) fn create_folder(
        &mut self,
        name: &str,
        parent: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = name.trim().trim_end_matches('/');
        if !valid_entry_name(name) {
            self.entry_message = Some(INVALID_NAME.to_owned());
            cx.notify();
            return;
        }
        if let Some(issue) = self.prompt_guard() {
            self.entry_message = Some(issue);
            cx.notify();
            return;
        }
        let relative = join_path(parent, name);
        let result = {
            let Some(view) = self.vault.as_mut() else {
                self.close_palette(window, cx);
                return;
            };
            match view.vault.create_folder(&relative) {
                Ok(()) => Ok(()),
                Err(VaultError::AlreadyExists(_)) => {
                    Err(format!("A folder named {relative} already exists."))
                }
                Err(error) => Err(error.to_string()),
            }
        };
        match result {
            Ok(()) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                self.reload_tree();
                self.notes_notice = None;
                cx.notify();
            }
            Err(message) => {
                self.entry_message = Some(sentence(&message));
                cx.notify();
            }
        }
    }

    /// Prompt for a new name for a note or folder, prefilled with the old one.
    pub(super) fn rename_prompt(
        &mut self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = &self.vault else {
            return;
        };
        let is_folder = view.folders.iter().any(|folder| folder == path);
        let name = path.rsplit('/').next().unwrap_or(path);
        let prefill = if is_folder {
            name.to_owned()
        } else {
            display_name(name, self.layout.show_extensions).to_owned()
        };
        self.open_entry_prompt(
            PaletteMode::RenameNote,
            Some(path.to_owned()),
            Some(prefill),
            window,
            cx,
        );
    }

    /// Rename the prompt's target within its own folder and re-point open tabs.
    pub(super) fn rename_entry(
        &mut self,
        from: &str,
        title: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = title.trim();
        if !valid_entry_name(title) {
            self.entry_message = Some(INVALID_NAME.to_owned());
            cx.notify();
            return;
        }
        if let Some(issue) = self.prompt_guard() {
            self.entry_message = Some(issue);
            cx.notify();
            return;
        }
        let Some(view) = &self.vault else {
            return;
        };
        let parent = from.rsplit_once('/').map(|(parent, _)| parent);
        let is_folder = view.folders.iter().any(|folder| folder == from);
        let name = if is_folder {
            title.to_owned()
        } else if view
            .drawings
            .binary_search_by(|d| d.as_str().cmp(from))
            .is_ok()
        {
            svg_file_name(title)
        } else {
            markdown_file_name(title)
        };
        let to = join_path(parent, &name);
        if to == from {
            self.close_palette(window, cx);
            return;
        }
        self.retarget_entry(from, &to, "Renamed", "renaming", window, cx);
    }

    /// Move a note or folder to another vault folder, keeping its name.
    ///
    /// The destination must already exist and cannot sit inside a moved folder.
    pub(super) fn move_entry(
        &mut self,
        from: &str,
        destination: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let destination = destination.trim().replace('\\', "/");
        let destination = destination.trim_matches('/');
        if !destination.is_empty() && !valid_entry_name(destination) {
            self.entry_message = Some(INVALID_FOLDER_PATH.to_owned());
            cx.notify();
            return;
        }
        if let Some(issue) = self.prompt_guard() {
            self.entry_message = Some(issue);
            cx.notify();
            return;
        }
        let Some(view) = &self.vault else {
            self.close_palette(window, cx);
            return;
        };
        if !destination.is_empty()
            && view
                .folders
                .binary_search_by(|folder| folder.as_str().cmp(destination))
                .is_err()
            && !app_core::fs::is_dir(view.vault.root().join(destination))
        {
            self.entry_message = Some(format!("No folder at {destination} in the vault."));
            cx.notify();
            return;
        }
        let is_folder = view
            .folders
            .binary_search_by(|folder| folder.as_str().cmp(from))
            .is_ok();
        if is_folder && in_entry(destination, from) {
            self.entry_message = Some("A folder cannot move into itself.".to_owned());
            cx.notify();
            return;
        }
        let name = from.rsplit('/').next().unwrap_or(from);
        let to = join_path(Some(destination), name);
        if to == from {
            self.close_palette(window, cx);
            return;
        }
        self.retarget_entry(from, &to, "Moved", "moving", window, cx);
    }

    /// Rename or move `from` to `to`, then rewrite the links that pointed at it.
    ///
    /// The unsaved-buffer check runs here, before anything is touched, and refuses when
    /// a buffer holds an affected link, so a buffer can never save a stale link over it.
    /// The whole-vault link pass and every write then run in the background; the
    /// palette stays open and shows the work until it lands. Link write failures are
    /// reported after the rename, whose own write already succeeded.
    fn retarget_entry(
        &mut self,
        from: &str,
        to: &str,
        verb: &str,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.retarget_busy {
            self.entry_message = Some("Another rename or move is still running.".to_owned());
            cx.notify();
            return;
        }
        if let Err(message) = self.dirty_buffer_guard(from, to, action, cx) {
            self.entry_message = Some(message);
            cx.notify();
            return;
        }
        let Some(view) = &self.vault else {
            self.entry_message = Some("No vault is open.".to_owned());
            cx.notify();
            return;
        };
        let vault = view.vault.clone();
        let notes = view.notes.clone();
        let dirty: BTreeSet<String> = self
            .notes()
            .filter(|tab| tab.is_dirty(cx))
            .map(|tab| tab.path.clone())
            .collect();
        let root = vault.root().to_path_buf();
        let (from, to) = (from.to_owned(), to.to_owned());
        let (verb, action) = (verb.to_owned(), action.to_owned());
        self.retarget_busy = true;
        self.entry_message = Some("Working…".to_owned());
        cx.notify();
        let (work_from, work_to, work_action) = (from.clone(), to.clone(), action);
        self.spawn_guarded(
            window,
            cx,
            move || retarget_work(&vault, &notes, &work_from, &work_to, &work_action, &dirty),
            |_| true,
            move |shell, outcome, window, cx| {
                shell.retarget_busy = false;
                shell.entry_message = None;
                // The vault was switched while this ran; its state is not ours to touch.
                if shell.vault.as_ref().map(|view| view.vault.root()) != Some(root.as_path()) {
                    return;
                }
                shell.finish_retarget(&from, &to, &verb, outcome, window, cx);
            },
        );
    }

    /// The UI half of a rename or move once the background work has landed.
    fn finish_retarget(
        &mut self,
        from: &str,
        to: &str,
        verb: &str,
        outcome: RetargetOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let RetargetOutcome {
            result,
            mut failures,
            written,
        } = outcome;
        if let Err(message) = result {
            self.entry_message = Some(sentence(&message));
            cx.notify();
            return;
        }
        self.remap_entry_paths(from, to);
        for (path, content) in written {
            // A buffer typed into while the work ran keeps its text; its next save
            // refuses the changed bytes and offers overwrite or reload, so nothing is
            // lost silently.
            if self.dirty_tab(&path, cx).is_none() {
                self.apply_tab_text(&path, content, window, cx);
            }
        }
        self.entry_message = None;
        self.reload_tree();
        if self.calendar_selected() {
            self.load_calendar(window, cx);
        }
        self.reindex_links_if_visible(window, cx);
        let notice = if failures.is_empty() {
            Notice::info(format!("{verb} {from} to {to}."))
        } else {
            failures.sort();
            Notice::danger(format!(
                "{verb} {from} to {to}, but updates failed for {}.",
                failures.join(", ")
            ))
        };
        if self.palette.is_some() {
            self.close_palette(window, cx);
        }
        self.show_notice(notice, cx);
        cx.notify();
    }

    /// Refuse the move while an open buffer with unsaved edits holds an affected link.
    fn dirty_buffer_guard(
        &self,
        from: &str,
        to: &str,
        action: &str,
        cx: &App,
    ) -> Result<(), String> {
        let Some(view) = &self.vault else {
            return Ok(());
        };
        let Some((renamed, old, new)) = rename_plan(&view.notes, from, to) else {
            return Ok(());
        };
        for tab in self.notes().filter(|tab| tab.is_dirty(cx)) {
            let NoteBody::Loaded { editor, .. } = &tab.body else {
                continue;
            };
            if old
                .rewrite_links(&new, &tab.path, editor.read(cx).text(), &renamed)
                .is_some()
            {
                return Err(format!(
                    "Unsaved changes: save {} before {action} {from}.",
                    tab.path
                ));
            }
        }
        Ok(())
    }

    /// Point tabs and folds at a renamed or moved path prefix.
    pub(super) fn remap_entry_paths(&mut self, from: &str, to: &str) {
        for tab in &mut self.tabs {
            let path = match tab {
                Tab::Note(note) => &mut note.path,
                Tab::Drawing(drawing) => &mut drawing.path,
                Tab::File(path) => path,
                _ => continue,
            };
            if let Some(rest) = path.strip_prefix(from)
                && (rest.is_empty() || rest.starts_with('/'))
            {
                *path = format!("{to}{rest}");
            }
        }
        self.remap_collapsed(from, to);
        self.save_workspace();
    }

    /// Move an entry to `.trash/`; unsaved buffers block it, open tabs close.
    pub(super) fn trash_entry(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.calendar_editor.is_some() {
            self.show_notice(
                Notice::danger("Save or cancel the event first.".to_owned()),
                cx,
            );
            cx.notify();
            return;
        }
        if self.dirty_tree_entry(path, cx) {
            self.show_notice(
                Notice::danger(format!("Unsaved changes: save before removing {path}.")),
                cx,
            );
            cx.notify();
            return;
        }
        let Some(view) = &self.vault else {
            return;
        };
        let result = view.vault.trash(path);
        match result {
            Ok(_) => {
                let victims: Vec<usize> = self
                    .note_entries()
                    .filter(|(_, tab)| in_entry(&tab.path, path))
                    .map(|(index, _)| index)
                    .rev()
                    .collect();
                for index in victims {
                    self.close_tab(index, window, cx);
                }
                // The file is gone: its drawing and unsupported-file tabs close without
                // saving anything back.
                let views: Vec<usize> = self
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(_, tab)| match tab {
                        Tab::Drawing(drawing) => in_entry(&drawing.path, path),
                        Tab::File(file) => in_entry(file, path),
                        _ => false,
                    })
                    .map(|(index, _)| index)
                    .rev()
                    .collect();
                for index in views {
                    self.close_view_tab(index, window, cx);
                }
                self.reload_tree();
                self.show_notice(Notice::info(format!("Moved {path} to trash.")), cx);
            }
            Err(error) => self.show_notice(Notice::danger(error.to_string()), cx),
        }
        self.reindex_links_if_visible(window, cx);
        cx.notify();
    }

    pub(super) fn reveal_entry(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(view) = &self.vault else {
            return;
        };
        let full = view.vault.root().join(path);
        let target = if app_core::fs::is_dir(&full) {
            full
        } else {
            full.parent().map(Path::to_path_buf).unwrap_or(full)
        };
        cx.open_url(&file_url(&target));
    }

    /// Why a write action must wait, if it must.
    pub(super) fn prompt_guard(&self) -> Option<String> {
        if self.calendar_editor.is_some() {
            return Some("Save or cancel the event first.".to_owned());
        }
        None
    }
}

/// Whether `path` is `entry` or inside it.
pub(super) fn in_entry(path: &str, entry: &str) -> bool {
    path == entry
        || path
            .strip_prefix(entry)
            .is_some_and(|rest| rest.starts_with('/'))
}

const INVALID_NAME: &str =
    "A name cannot contain # | ^ [ ] or have empty or dot-prefixed path segments.";
const INVALID_FOLDER_PATH: &str =
    "A folder path cannot contain # | ^ [ ] or have empty or dot-prefixed path segments.";

/// A name the vault accepts: no separators other than `/`, no empty segments, no
/// dot-prefixed ones and none of the characters that break a `[[wikilink]]`.
pub(super) fn valid_entry_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', '#', '|', '^', '[', ']'])
        && !name
            .split('/')
            .any(|part| part.is_empty() || part.starts_with('.'))
}

/// Join a vault-relative parent and a child name.
pub(super) fn join_path(parent: Option<&str>, name: &str) -> String {
    match parent.filter(|parent| !parent.is_empty()) {
        Some(parent) => format!("{parent}/{name}"),
        None => name.to_owned(),
    }
}

/// Fill a template: `{{title}}` is the new note's name, `{{date}}` today.
// shortcut: two fixed variables and no escaping, upgrade when templates need more.
fn fill_template(text: &str, title: &str, today: jiff::civil::Date) -> String {
    let name = title.rsplit('/').next().unwrap_or(title);
    text.replace("{{title}}", name)
        .replace("{{date}}", &today.to_string())
}
