//! The vault tree: folder expansion, the folded-folder preference and the
//! create, rename, trash and reveal actions behind its menus.

use super::*;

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
        /// The folder holds a `_project.md` marker.
        project: bool,
    },
    Note {
        path: SharedString,
        name: SharedString,
        index: usize,
        depth: usize,
    },
}

#[derive(Default)]
struct Branch<'a> {
    folders: BTreeMap<&'a str, Branch<'a>>,
    /// Note path and vault index, in list order.
    notes: Vec<(&'a str, usize)>,
}

/// One note whose text must change after a rename or move.
struct LinkRewrite {
    /// New vault path the rewritten text is written to.
    path: String,
    text: String,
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
    pub(super) fn build(
        folders: &[String],
        notes: &[String],
        collapsed: &BTreeSet<String>,
        row_height: Pixels,
    ) -> Self {
        let rows = tree_rows(folders, notes, collapsed);
        let sizes = Rc::new(vec![size(px(0.), row_height); rows.len()]);
        Self { rows, sizes }
    }

    /// Note indexes in the order the tree shows them.
    pub(super) fn visible_notes(&self) -> impl Iterator<Item = usize> + '_ {
        self.rows.iter().filter_map(|row| match row {
            TreeRow::Note { index, .. } => Some(*index),
            TreeRow::Folder { .. } => None,
        })
    }
}

/// Height of one tree row in pixels, which the virtual list needs up front.
pub(super) fn tree_row_height(zoom: f32) -> Pixels {
    px(BASE_FONT_SIZE * zoom * TREE_ROW_REMS)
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
    collapsed: &BTreeSet<String>,
) -> Vec<TreeRow> {
    // Every marker note is in the same list, so membership costs no extra I/O.
    let projects: BTreeSet<&str> = notes
        .iter()
        .filter_map(|path| app_projects::marker_folder(path))
        .collect();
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
    let mut rows = Vec::with_capacity(folders.len() + notes.len());
    push_rows(&root, 0, collapsed, &projects, &mut rows);
    rows
}

fn push_rows(
    branch: &Branch<'_>,
    depth: usize,
    collapsed: &BTreeSet<String>,
    projects: &BTreeSet<&str>,
    rows: &mut Vec<TreeRow>,
) {
    for (path, child) in &branch.folders {
        let path = SharedString::from(*path);
        let expanded = !collapsed.contains(path.as_str());
        rows.push(TreeRow::Folder {
            name: row_name(&path),
            project: projects.contains(path.as_str()),
            path,
            depth,
            expanded,
        });
        if expanded {
            push_rows(child, depth + 1, collapsed, projects, rows);
        }
    }
    for (path, index) in &branch.notes {
        let path = SharedString::from(*path);
        rows.push(TreeRow::Note {
            name: row_name(&path),
            path,
            index: *index,
            depth,
        });
    }
}

/// The label a row shows: the path's last segment without its Markdown suffix.
fn row_name(path: &str) -> SharedString {
    let name = path.rsplit('/').next().unwrap_or(path);
    SharedString::from(display_name(name))
}

/// The note name as the tree shows it: without the Markdown suffix.
pub(super) fn display_name(name: &str) -> &str {
    name.strip_suffix(".md").unwrap_or(name)
}

impl Shell {
    /// The Notes pane: its create controls, then every visible row.
    pub(super) fn notes_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let Some(vault) = &self.vault else {
            return empty_state("No vault open", muted).into_any_element();
        };

        let body = div().id("notes-body").flex_1().min_h_0().flex().flex_col();

        if vault.notes.is_empty() && vault.folders.is_empty() {
            return body.child(Self::notes_empty_state(cx)).into_any_element();
        }

        let sizes = self.tree.sizes.clone();

        body.child(
            div()
                .id("note-list")
                .test_support()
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
                            shell.tree.rows[range]
                                .iter()
                                .map(|row| Self::tree_row(row, selected, cx))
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
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        div()
            .id("sidebar-empty")
            .test_support()
            .aria_label("No notes yet")
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .p_3()
            .child(div().text_sm().text_color(muted).child("No notes yet"))
            .child(
                Button::new("empty-new-note")
                    .label("New note")
                    .small()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_entry_prompt(PaletteMode::NewNote, None, None, window, cx);
                    })),
            )
            .child(
                Button::new("empty-new-folder")
                    .label("New folder")
                    .small()
                    .ghost()
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_entry_prompt(PaletteMode::NewFolder, None, None, window, cx);
                    })),
            )
            .into_any_element()
    }

    fn tree_row(row: &TreeRow, selected: Option<usize>, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let foreground = theme.sidebar_foreground;
        let muted = theme.muted_foreground;
        let active_background = theme.list_active;
        let hover_background = theme.list_hover;

        match row {
            TreeRow::Folder {
                path,
                name,
                depth,
                expanded,
                project,
            } => {
                let depth = *depth;
                let expanded = *expanded;
                let project = *project;
                let target = path.clone();
                let menu_target = path.clone();
                let label = if project {
                    format!("{name}, project folder")
                } else {
                    format!("{name}, folder")
                };
                div()
                    .id(format!("folder-{path}"))
                    .role(Role::Button)
                    .aria_expanded(expanded)
                    .aria_label(label)
                    .test_support()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(rems(TREE_ROW_REMS))
                    .pl(rems(0.5 + depth as f32 * 0.75))
                    .pr_3()
                    .cursor_pointer()
                    .overflow_hidden()
                    .text_sm()
                    .text_color(foreground)
                    .hover(move |row| row.bg(hover_background))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.toggle_folder(&target, cx);
                    }))
                    .context_menu({
                        let shell = cx.entity().downgrade();
                        move |menu, _, cx| {
                            let can_mark = shell
                                .update(cx, |this, _| this.can_use_as_project(&menu_target))
                                .unwrap_or(false);
                            let is_project = shell
                                .update(cx, |this, _| this.folder_is_project(&menu_target))
                                .unwrap_or(false);
                            folder_menu(
                                menu,
                                shell.clone(),
                                menu_target.clone(),
                                can_mark,
                                is_project,
                            )
                        }
                    })
                    .child(
                        Icon::new(if expanded {
                            IconName::ChevronDown
                        } else {
                            IconName::ChevronRight
                        })
                        .size(rems(0.75))
                        .text_color(muted),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                    .when(project, |row| {
                        row.child(div().flex_none().w(px(4.)).h(px(4.)).bg(muted))
                    })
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
                div()
                    .id(format!("note-{index}"))
                    .role(Role::ListItem)
                    .aria_selected(selected == Some(index))
                    .aria_label(path.clone())
                    .test_support()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .h(rems(TREE_ROW_REMS))
                    .pl(rems(1.5 + depth as f32 * 0.75))
                    .pr_3()
                    .cursor_pointer()
                    .overflow_hidden()
                    .text_sm()
                    .text_color(foreground)
                    .when(selected == Some(index), |row| row.bg(active_background))
                    .when(selected != Some(index), |row| {
                        row.hover(move |row| row.bg(hover_background))
                    })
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
                    .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                    .into_any_element()
            }
        }
    }
}

/// Whether the vault still lists `path`; a stale row must not open a tab for a
/// note that has left the listing.
fn note_listed(shell: &Shell, path: &str) -> bool {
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

/// Commands on a folder row: create inside it, use it as a project, rename, move,
/// remove or reveal it.
fn folder_menu(
    menu: PopupMenu,
    shell: WeakEntity<Shell>,
    path: SharedString,
    can_mark: bool,
    is_project: bool,
) -> PopupMenu {
    let new_note = shell.clone();
    let new_folder = shell.clone();
    let open_project = shell.clone();
    let mark = shell.clone();
    let rename = shell.clone();
    let move_to = shell.clone();
    let trash = shell.clone();
    let reveal = shell.clone();
    let open_project_path = path.clone();
    let mark_path = path.clone();
    let rename_path = path.clone();
    let move_path = path.clone();
    let trash_path = path.clone();
    let reveal_path = path.clone();
    let note_folder = path.clone();
    let folder_parent = path.clone();
    let mut menu = menu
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
    if is_project {
        menu = menu.item(
            PopupMenuItem::new("Open project").on_click(move |_, window, cx| {
                let folder = open_project_path.to_string();
                let _ = open_project
                    .update(cx, |this, cx| this.open_project_folder(&folder, window, cx));
            }),
        );
    }
    if can_mark {
        menu = menu.item(
            PopupMenuItem::new("Use as project").on_click(move |_, window, cx| {
                let folder = mark_path.to_string();
                let _ = mark.update(cx, |this, cx| {
                    this.use_folder_as_project(&folder, window, cx)
                });
            }),
        );
    }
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
    let new_folder = shell.clone();
    let note_folder = folder.clone();
    menu.item(
        PopupMenuItem::new("New note…").on_click(move |_, window, cx| {
            let folder = note_folder.clone();
            let _ = note.update(cx, |this, cx| {
                this.open_entry_prompt(PaletteMode::NewNote, folder, None, window, cx);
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
        if !self.collapsed.remove(path) {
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
            Some(view) => TreeRows::build(&view.folders, &view.notes, &self.collapsed, height),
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
        self.tabs
            .iter()
            .any(|tab| in_entry(&tab.path, path) && tab.is_dirty(cx))
    }

    /// Create a note at the prompt's folder and open it in a new tab.
    pub(super) fn create_note(
        &mut self,
        title: &str,
        folder: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = title.trim();
        if !valid_entry_name(title) {
            self.entry_message =
                Some("Use a name without empty or dot-prefixed path segments.".to_owned());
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
            match view.vault.create_note(&relative, "") {
                Ok(_) => Ok(()),
                // Existing notes are opened, never overwritten.
                Err(VaultError::AlreadyExists(_)) => Ok(()),
                Err(error) => Err(error.to_string()),
            }
        };
        match result {
            Ok(()) => {
                self.entry_message = None;
                self.close_palette(window, cx);
                self.reload_tree();
                // A note created inside a folded folder would open in a tab the
                // tree does not show; unfold its ancestors first.
                self.expand_to(&relative);
                self.open_note(relative, OpenMode::NewTab, window, cx);
                cx.notify();
            }
            Err(message) => {
                self.entry_message = Some(message);
                cx.notify();
            }
        }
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
            self.entry_message =
                Some("Use a name without empty or dot-prefixed path segments.".to_owned());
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
                Err(VaultError::AlreadyExists(_)) => Err(format!("{relative} already exists.")),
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
                self.entry_message = Some(message);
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
            display_name(name).to_owned()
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
            self.entry_message =
                Some("Use a name without empty or dot-prefixed path segments.".to_owned());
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
        } else {
            markdown_file_name(title)
        };
        let to = join_path(parent, &name);
        if to == from {
            self.close_palette(window, cx);
            return;
        }
        match self.retarget_entry(from, &to, "Renamed", "renaming", window, cx) {
            Ok(()) => self.close_palette(window, cx),
            Err(message) => {
                self.entry_message = Some(message);
                cx.notify();
            }
        }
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
            self.entry_message =
                Some("Use an existing vault folder path without dot segments.".to_owned());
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
            && !view.vault.root().join(destination).is_dir()
        {
            self.entry_message = Some(format!("Folder {destination} was not found in the vault."));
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
        match self.retarget_entry(from, &to, "Moved", "moving", window, cx) {
            Ok(()) => self.close_palette(window, cx),
            Err(message) => {
                self.entry_message = Some(message);
                cx.notify();
            }
        }
    }

    /// Rename or move `from` to `to`, then rewrite the links that pointed at it.
    ///
    /// The rewrite pass runs before the filesystem change and refuses when an affected
    /// note has unsaved edits, so a buffer can never save a stale link over it. Link
    /// write failures are reported after the rename, whose own write already succeeded.
    fn retarget_entry(
        &mut self,
        from: &str,
        to: &str,
        verb: &str,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let rewrites = self.link_rewrites(from, to, action, cx)?;
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return Err("No vault is open.".to_owned());
        };
        vault.rename(from, to).map_err(|error| error.to_string())?;
        self.remap_entry_paths(from, to);

        let mut failures = Vec::new();
        for rewrite in rewrites {
            match vault.write_note(&rewrite.path, &rewrite.text) {
                Ok(hash) => self.apply_tab_text(
                    &rewrite.path,
                    NoteContent {
                        text: rewrite.text,
                        hash,
                    },
                    window,
                    cx,
                ),
                Err(error) => failures.push(format!("{}: {error}", rewrite.path)),
            }
        }
        self.entry_message = None;
        self.reload_tree();
        if self.project_open.is_some() || self.pane == SidebarPane::Tasks {
            self.load_projects(window, cx);
        }
        self.reindex_links_if_visible(window, cx);
        let notice = if failures.is_empty() {
            Notice::info(format!("{verb} {from} to {to}."))
        } else {
            Notice::danger(format!(
                "{verb} {from} to {to}, but link updates failed for {}.",
                failures.join(", ")
            ))
        };
        self.show_notice(notice, cx);
        cx.notify();
        Ok(())
    }

    /// Text changes for every note whose links resolve into the `from` -> `to` move.
    // shortcut: the read, parse and rewrite run on the UI thread, upgrade when a
    // vault's note count makes rename or move visibly stutter.
    fn link_rewrites(
        &self,
        from: &str,
        to: &str,
        action: &str,
        cx: &App,
    ) -> Result<Vec<LinkRewrite>, String> {
        let Some(view) = &self.vault else {
            return Ok(Vec::new());
        };
        let renamed: BTreeMap<String, String> = view
            .notes
            .iter()
            .filter_map(|path| {
                let rest = path.strip_prefix(from)?;
                (rest.is_empty() || rest.starts_with('/'))
                    .then(|| (path.clone(), format!("{to}{rest}")))
            })
            .collect();
        if renamed.is_empty() {
            return Ok(Vec::new());
        }
        let old = Resolver::new(&view.notes);
        let mut new_paths: Vec<String> = view
            .notes
            .iter()
            .map(|path| renamed.get(path).cloned().unwrap_or_else(|| path.clone()))
            .collect();
        new_paths.sort();
        let new = Resolver::new(&new_paths);

        // A dirty buffer with an affected link cannot be written and must not be left
        // holding the old target until its next save.
        for tab in self.tabs.iter().filter(|tab| tab.is_dirty(cx)) {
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

        let mut rewrites = Vec::new();
        for path in &view.notes {
            let Ok(content) = view.vault.read_note(path) else {
                continue;
            };
            let Some(text) = old.rewrite_links(&new, path, &content.text, &renamed) else {
                continue;
            };
            if self
                .tabs
                .iter()
                .any(|tab| &tab.path == path && tab.is_dirty(cx))
            {
                return Err(format!(
                    "Unsaved changes: save {path} before {action} {from}."
                ));
            }
            let new_path = renamed.get(path).cloned().unwrap_or_else(|| path.clone());
            rewrites.push(LinkRewrite {
                path: new_path,
                text,
            });
        }
        Ok(rewrites)
    }

    /// Point tabs, folds and the open project at a renamed or moved path prefix.
    fn remap_entry_paths(&mut self, from: &str, to: &str) {
        for tab in &mut self.tabs {
            if let Some(rest) = tab.path.strip_prefix(from)
                && (rest.is_empty() || rest.starts_with('/'))
            {
                tab.path = format!("{to}{rest}");
            }
        }
        self.remap_collapsed(from, to);
        if let Some(open) = self.project_open.as_deref()
            && let Some(rest) = open.strip_prefix(from)
            && (rest.is_empty() || rest.starts_with('/'))
        {
            self.project_open = Some(format!("{to}{rest}"));
        }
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
                    .tabs
                    .iter()
                    .enumerate()
                    .filter(|(_, tab)| in_entry(&tab.path, path))
                    .map(|(index, _)| index)
                    .rev()
                    .collect();
                for index in victims {
                    self.close_tab(index, window, cx);
                }
                // Capture this before clearing the page: the project list still needs
                // the reload when the trashed entry was the open project.
                let refresh_projects = self.project_open.is_some()
                    || matches!(self.pane, SidebarPane::Projects | SidebarPane::Tasks);
                if self
                    .project_open
                    .as_deref()
                    .is_some_and(|open| in_entry(open, path))
                {
                    self.project_open = None;
                    self.showing_view = false;
                    self.repo_message = None;
                    self.project_message = Some("Project not found".to_owned());
                }
                self.reload_tree();
                if refresh_projects {
                    self.load_projects(window, cx);
                }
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
        let target = if full.is_dir() {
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

/// A name the vault accepts: no separators other than `/`, no empty segments and no
/// dot-prefixed ones.
pub(super) fn valid_entry_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('\\')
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
