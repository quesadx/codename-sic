//! Quick switcher, search and command palettes.

use super::motion::{SETTLE_REMS, overlay_enter};
use super::*;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::kbd::Kbd;

impl PaletteMode {
    /// Whether an empty value cannot be confirmed. Move allows empty for the vault root.
    fn needs_value(self) -> bool {
        matches!(
            self,
            Self::NewNote
                | Self::NewDrawing
                | Self::NewFolder
                | Self::RenameNote
                | Self::ImportIcs
                | Self::ExportIcs
        )
    }
}

impl Shell {
    /// Every command, plus the ones the note or drawing in front adds.
    pub(super) fn command_list(&self) -> Vec<(&'static str, CommandId)> {
        let mut commands = COMMANDS.to_vec();
        if self.active_tab().is_some() && !self.view_selected() {
            commands.extend(NOTE_COMMANDS);
            if self.active_tab().is_some_and(|tab| !tab.preview) {
                commands.push(("Insert math block", CommandId::InsertMath));
                commands.push(("Insert event reference", CommandId::InsertEvent));
            }
            // The "changed on disk" bar's two buttons, so a conflict needs no pointer.
            if self.active_tab().is_some_and(|tab| tab.conflict) {
                commands.push(("Reload note from disk", CommandId::ReloadFromDisk));
                commands.push(("Overwrite file on disk", CommandId::OverwriteDisk));
            }
        }
        if self.drawing_selected() {
            commands.push(("Toggle drawing properties", CommandId::ToggleDrawingProps));
            commands.push(("Export drawing as PNG", CommandId::ExportDrawingPng));
        }
        commands
    }

    pub(super) fn open_palette(
        &mut self,
        mode: PaletteMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The picker and the palette are never open together.
        self.date_picker = None;
        // A search still in flight for the palette this replaces must not land here.
        self.search_load_id = self.search_load_id.wrapping_add(1);
        match mode {
            PaletteMode::NewNote
            | PaletteMode::NewDrawing
            | PaletteMode::NewFolder
            | PaletteMode::MoveEntry
            | PaletteMode::RenameNote => self.entry_message = None,
            PaletteMode::ImportIcs | PaletteMode::ExportIcs => self.ics_message = None,
            _ => {}
        }
        let ranked = match (mode, &self.vault) {
            (PaletteMode::Notes, Some(vault)) => {
                vault.notes.iter().take(PALETTE_ROWS).cloned().collect()
            }
            (PaletteMode::Templates, _) => self.template_choices(),
            _ => Vec::new(),
        };
        // Opening another palette mode from a command in the palette keeps the
        // original focus target.
        let return_to_editor = self.palette.as_ref().map_or_else(
            || self.editor_focused(window, cx),
            |palette| palette.return_to_editor,
        );
        let state = cx.new(|cx| CommandState::new(window, cx));
        state.update(cx, |state, cx| state.focus(window, cx));
        self.palette = Some(Palette {
            state,
            mode,
            ranked,
            hits: Vec::new(),
            status: None,
            return_to_editor,
            target: None,
            template: None,
            themes: None,
        });
        cx.notify();
    }

    /// ctrl-shift-f and the palette command: search the persistent vault index.
    pub(super) fn open_search(
        &mut self,
        _: &OpenSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.palette.is_some() || self.vault.is_none() {
            return;
        }
        self.open_palette(PaletteMode::Search, window, cx);
        self.rescan_index(window, cx);
    }

    /// Open the search palette with `query` already typed, for a tag click.
    pub(super) fn open_search_for(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_search(&OpenSearch, window, cx);
        let Some(state) = self.palette.as_ref().map(|palette| palette.state.clone()) else {
            return;
        };
        let query = query.to_owned();
        state.update(cx, |state, cx| state.set_query(query, window, cx));
    }

    /// Rebuild or refresh the persistent index without blocking the UI thread.
    pub(super) fn rescan_index(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.index_rescanning {
            return;
        }
        let Some((vault, index_path)) = self
            .vault
            .as_ref()
            .and_then(|view| Some((view.vault.clone(), self.index_path.clone()?)))
        else {
            if let Some(palette) = &mut self.palette {
                palette.status = Some(Notice::danger("Search is unavailable: no index path."));
            }
            cx.notify();
            return;
        };

        self.index_rescanning = true;
        self.index_ready = false;
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    app_runtime::rescan(&vault, &index_path).map_err(|error| error.to_string())
                })
                .await;
            let _ = this.update_in(cx, |shell, window, cx| {
                shell.index_rescanning = false;
                // Keep whatever index exists usable even if the refresh failed.
                shell.index_ready = true;
                // The rescan may have changed what the index holds.
                Self::garden_changed(cx);
                if let Err(error) = result {
                    tracing::warn!(%error, "search index rescan failed");
                }
                if shell.panel_visible() && shell.panel == PanelTab::Backlinks {
                    shell.load_backlinks(window, cx);
                }
                // A query typed while the index was building runs now.
                let query = shell
                    .palette
                    .as_ref()
                    .filter(|palette| palette.mode == PaletteMode::Search)
                    .map(|palette| palette.state.read(cx).query(cx).to_string());
                if let Some(query) = query.filter(|query| !query.trim().is_empty()) {
                    shell.run_search(&query, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Search the index in the background; the newest query wins.
    pub(super) fn run_search(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search_load_id = self.search_load_id.wrapping_add(1);
        let load_id = self.search_load_id;
        let query = query.trim().to_owned();
        let Some(palette) = &mut self.palette else {
            return;
        };
        if palette.mode != PaletteMode::Search {
            return;
        }
        if query.is_empty() {
            palette.hits.clear();
            palette.status = None;
            cx.notify();
            return;
        }
        // Rows from the previous query must not be confirmable under this one.
        palette.hits.clear();
        palette.status = Some(Notice::info("Searching…"));
        let Some(index_path) = self.index_path.clone() else {
            palette.status = Some(Notice::danger("Search is unavailable: no index path."));
            cx.notify();
            return;
        };
        if !self.index_ready {
            palette.status = Some(Notice::info("Indexing…"));
            cx.notify();
            return;
        }

        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(SEARCH_DEBOUNCE).await;
            // A newer query or a closed palette makes this search pointless work.
            let current = this
                .update(cx, |shell, _| {
                    shell.search_load_id == load_id
                        && shell
                            .palette
                            .as_ref()
                            .is_some_and(|palette| palette.mode == PaletteMode::Search)
                })
                .unwrap_or(false);
            if !current {
                return;
            }
            let result = cx
                .background_spawn(async move {
                    Index::open(&index_path)
                        .and_then(|index| index.search(&query, 50))
                        .map_err(|error| error.user_message())
                })
                .await;
            let _ = this.update_in(cx, |shell, _, cx| shell.apply_search(load_id, result, cx));
        })
        .detach();
        cx.notify();
    }

    /// Apply one background search result, unless a newer query superseded it.
    pub(super) fn apply_search(
        &mut self,
        load_id: u64,
        result: Result<Vec<SearchHit>, String>,
        cx: &mut Context<Self>,
    ) {
        if self.search_load_id != load_id {
            return;
        }
        let Some(palette) = &mut self.palette else {
            return;
        };
        if palette.mode != PaletteMode::Search {
            return;
        }
        match result {
            Ok(mut hits) => {
                // FTS snippets keep source newlines; join once here, not every frame.
                for hit in &mut hits {
                    hit.snippet = hit.snippet.split_whitespace().collect::<Vec<_>>().join(" ");
                }
                // The empty state already says "No results found."; the count is
                // only worth a line when there are rows to count.
                palette.status =
                    (!hits.is_empty()).then(|| Notice::info(count_label(hits.len(), "match")));
                palette.hits = hits;
            }
            Err(error) => {
                palette.hits.clear();
                palette.status = Some(Notice::danger(error));
            }
        }
        cx.notify();
    }

    pub(super) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let palette = self.palette.take();
        let return_to_editor = palette
            .as_ref()
            .is_some_and(|palette| palette.return_to_editor);
        // A theme previewed and not chosen goes back to the saved one.
        if let Some(palette) = palette {
            self.restore_theme_after_preview(palette.themes, cx);
        }
        if return_to_editor {
            self.focus_active_note(window, cx);
        } else {
            window.focus(&self.focus, cx);
        }
        cx.notify();
    }

    /// Keep focus on the shell while a just-opened note loads, so keys cannot edit
    /// the hidden buffer it replaced; a successful load focuses the editor itself.
    fn focus_shell_while_note_loads(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(
            self.active_tab().map(|tab| &tab.body),
            Some(NoteBody::Loaded { .. })
        ) {
            window.focus(&self.focus, cx);
        }
    }

    pub(super) fn dismiss_palette(
        &mut self,
        _: &DismissPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_palette(window, cx);
    }

    pub(super) fn rank_notes(&mut self, query: &str, cx: &mut Context<Self>) {
        let Some(vault) = &self.vault else {
            return;
        };
        let mut ranked = rank_paths(&vault.notes, query);
        ranked.truncate(PALETTE_ROWS);
        if let Some(palette) = &mut self.palette {
            palette.ranked = ranked;
        }
        cx.notify();
    }

    pub(super) fn confirm_palette(
        &mut self,
        index: IndexPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(palette) = &self.palette else {
            return;
        };
        let mode = palette.mode;
        let state = palette.state.clone();
        if mode.needs_value() && state.read(cx).query(cx).trim().is_empty() {
            return;
        }
        let target = palette.target.clone();
        let template = palette.template.clone();
        let path = palette.ranked.get(index.row).cloned();
        let hit = palette.hits.get(index.row).cloned();
        match mode {
            PaletteMode::Notes => {
                // A row that shrank away or was never resolved must not close the palette.
                let Some(path) = path else {
                    return;
                };
                self.close_palette(window, cx);
                self.open_note(path, OpenMode::Replace, window, cx);
                self.focus_shell_while_note_loads(window, cx);
            }
            PaletteMode::Commands => {
                let commands = self.command_list();
                let Some((_, command)) = commands.get(index.row).copied() else {
                    return;
                };
                match command {
                    CommandId::Notes => self.open_palette(PaletteMode::Notes, window, cx),
                    CommandId::Home => {
                        self.close_palette(window, cx);
                        self.show_home(window, cx);
                    }
                    CommandId::ToggleRightPanel => {
                        self.close_palette(window, cx);
                        self.toggle_right_panel(window, cx);
                    }
                    CommandId::ToggleDrawingProps => {
                        self.close_palette(window, cx);
                        self.toggle_drawing_props(cx);
                    }
                    CommandId::Calendar => {
                        self.close_palette(window, cx);
                        self.show_calendar(window, cx);
                    }
                    CommandId::Garden => {
                        self.close_palette(window, cx);
                        self.show_garden(window, cx);
                    }
                    CommandId::SearchNotes => {
                        self.close_palette(window, cx);
                        self.open_search(&OpenSearch, window, cx);
                    }
                    CommandId::NewNote => self.open_palette(PaletteMode::NewNote, window, cx),
                    CommandId::NewDrawing => self.open_palette(PaletteMode::NewDrawing, window, cx),
                    CommandId::ExportDrawingPng => {
                        self.close_palette(window, cx);
                        self.export_drawing_png(cx);
                    }
                    CommandId::NewFolder => self.open_palette(PaletteMode::NewFolder, window, cx),
                    CommandId::OpenDailyNote => self.open_daily_note(window, cx),
                    CommandId::NewFromTemplate => self.new_from_template(window, cx),
                    CommandId::NewEvent => {
                        self.close_palette(window, cx);
                        self.show_calendar(window, cx);
                        self.new_calendar_event(window, cx);
                    }
                    CommandId::OpenInNewTab => {
                        self.close_palette(window, cx);
                        self.open_context_in_new_tab(window, cx);
                    }
                    CommandId::ToggleSource => {
                        self.close_palette(window, cx);
                        self.toggle_source(&ToggleSource, window, cx);
                    }
                    CommandId::ReloadNotes => {
                        self.close_palette(window, cx);
                        self.reload(window, cx);
                    }
                    CommandId::ImportIcs => {
                        self.open_ics_prompt(PaletteMode::ImportIcs, window, cx);
                    }
                    CommandId::ExportIcs => {
                        self.open_ics_prompt(PaletteMode::ExportIcs, window, cx);
                    }
                    CommandId::FindInNote => {
                        self.close_palette(window, cx);
                        self.open_find(&FindInNote, window, cx);
                    }
                    CommandId::InsertMath => {
                        self.close_palette(window, cx);
                        self.insert_math_command(window, cx);
                    }
                    CommandId::InsertEvent => {
                        self.close_palette(window, cx);
                        self.open_event_picker(window, cx);
                    }
                    CommandId::TogglePreview => {
                        self.close_palette(window, cx);
                        self.toggle_preview(&TogglePreview, window, cx);
                    }
                    CommandId::MoveNote => {
                        self.close_palette(window, cx);
                        if let Some(path) = self.active_tab().map(|tab| tab.path.clone()) {
                            self.open_entry_prompt(
                                PaletteMode::MoveEntry,
                                Some(path),
                                None,
                                window,
                                cx,
                            );
                        }
                    }
                    CommandId::ReloadFromDisk => {
                        self.close_palette(window, cx);
                        self.reload_note(window, cx);
                    }
                    CommandId::OverwriteDisk => {
                        self.close_palette(window, cx);
                        self.overwrite_note(window, cx);
                    }
                    CommandId::RenameNote => {
                        self.close_palette(window, cx);
                        if let Some(path) = self.active_tab().map(|tab| tab.path.clone()) {
                            self.rename_prompt(&path, window, cx);
                        }
                    }
                    CommandId::TrashNote => {
                        self.close_palette(window, cx);
                        if let Some(path) = self.active_tab().map(|tab| tab.path.clone()) {
                            self.trash_entry(&path, window, cx);
                        }
                    }
                    CommandId::CloseTab => {
                        self.close_palette(window, cx);
                        self.close_active_tab(&CloseTab, window, cx);
                    }
                    CommandId::ToggleSidebar => {
                        self.close_palette(window, cx);
                        self.toggle_sidebar(cx);
                    }
                    CommandId::ToggleStatusBar => {
                        self.close_palette(window, cx);
                        self.toggle_status_bar(cx);
                    }
                    CommandId::ToggleReadableWidth => {
                        self.close_palette(window, cx);
                        self.toggle_readable_width(cx);
                    }
                    CommandId::ToggleSmoothScroll => {
                        self.close_palette(window, cx);
                        self.toggle_smooth_scroll(cx);
                    }
                    CommandId::ToggleGardenWind => {
                        self.close_palette(window, cx);
                        self.toggle_garden_wind(cx);
                    }
                    CommandId::ToggleShowExtensions => {
                        self.close_palette(window, cx);
                        self.toggle_show_extensions(cx);
                    }
                    CommandId::ChooseTheme => self.open_theme_picker(window, cx),
                    CommandId::CreateTheme => {
                        self.close_palette(window, cx);
                        self.open_theme_guide(window, cx);
                    }
                    CommandId::ToggleTheme => {
                        self.close_palette(window, cx);
                        self.toggle_theme(cx);
                    }
                    CommandId::CycleGardenTime => {
                        self.close_palette(window, cx);
                        self.cycle_garden_time(cx);
                    }
                    CommandId::ToggleFullScreen => {
                        self.close_palette(window, cx);
                        window.toggle_fullscreen();
                    }
                    CommandId::ChangeVault => {
                        self.close_palette(window, cx);
                        self.choose_vault(window, cx);
                    }
                    CommandId::Quit => {
                        self.close_palette(window, cx);
                        self.quit(window, cx);
                    }
                }
            }
            PaletteMode::Templates => {
                let Some(path) = path else {
                    return;
                };
                self.close_palette(window, cx);
                self.open_entry_prompt(PaletteMode::NewNote, None, None, window, cx);
                if let Some(palette) = &mut self.palette {
                    palette.template = Some(path);
                }
            }
            PaletteMode::InsertEvent => self.insert_event_reference(index.row, window, cx),
            PaletteMode::Themes => self.confirm_theme(index, window, cx),
            PaletteMode::Search => {
                // Enter while the new query has no rows yet must not close the palette.
                let Some(hit) = hit else {
                    return;
                };
                let query = state.read(cx).query(cx).to_string();
                self.close_palette(window, cx);
                self.pending_caret = Some((hit.path.clone(), query));
                if self.open_note(hit.path, OpenMode::Replace, window, cx) {
                    self.apply_pending_caret(window, cx);
                } else if self.pending_replace.is_none() {
                    // A dirty replace keeps the caret for when Save or Discard opens it.
                    self.pending_caret = None;
                }
                self.focus_shell_while_note_loads(window, cx);
            }
            PaletteMode::NewNote => {
                let title = state.read(cx).query(cx).to_string();
                self.create_note(&title, target.as_deref(), template.as_deref(), window, cx);
            }
            PaletteMode::NewDrawing => {
                let title = state.read(cx).query(cx).to_string();
                self.create_drawing(&title, target.as_deref(), window, cx);
            }
            PaletteMode::NewFolder => {
                let name = state.read(cx).query(cx).to_string();
                self.create_folder(&name, target.as_deref(), window, cx);
            }
            PaletteMode::MoveEntry => {
                let dest = state.read(cx).query(cx).to_string();
                let Some(from) = target else {
                    self.close_palette(window, cx);
                    return;
                };
                self.move_entry(&from, &dest, window, cx);
            }
            PaletteMode::RenameNote => {
                let name = state.read(cx).query(cx).to_string();
                let Some(from) = target else {
                    self.close_palette(window, cx);
                    return;
                };
                self.rename_entry(&from, &name, window, cx);
            }
            PaletteMode::ImportIcs => {
                let path = state.read(cx).query(cx).to_string();
                self.import_ics(&path, window, cx);
            }
            PaletteMode::ExportIcs => {
                let path = state.read(cx).query(cx).to_string();
                self.export_ics(&path, window, cx);
            }
        }
    }

    pub(super) fn palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(palette) = &self.palette else {
            return div().into_any_element();
        };
        let overlay = cx.theme().overlay;
        let confirm = cx.entity().downgrade();
        let on_query = confirm.clone();
        let cancel = confirm.clone();
        let prompt_shell = confirm.clone();
        let prompt_disabled =
            palette.mode.needs_value() && palette.state.read(cx).query(cx).trim().is_empty();
        let empty_status = palette.status.clone();
        let show_extensions = self.layout.show_extensions;

        let command = match palette.mode {
            PaletteMode::Notes => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Go to note")
                .items(palette.ranked.iter().map(|path| {
                    let path = path.clone();
                    let leaf = path.rsplit('/').next().unwrap_or(&path);
                    let dir = path
                        .strip_suffix(leaf)
                        .filter(|dir| !dir.is_empty())
                        .map(str::to_owned);
                    // The tree, tabs and Home hide the Markdown suffix unless asked;
                    // so does this list.
                    let name = super::tree::display_name(leaf, show_extensions).to_owned();
                    CommandItem::new().label(path).child(move |_, cx| {
                        let mut row = div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .overflow_hidden()
                            .whitespace_nowrap();
                        if let Some(dir) = &dir {
                            row = row.child(
                                div()
                                    .flex_none()
                                    .max_w(relative(0.6))
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(dir.clone()),
                            );
                        }
                        row.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_color(cx.theme().foreground)
                                .child(name.clone()),
                        )
                        .into_any_element()
                    })
                }))
                .on_query(move |query, _, cx| {
                    let query = query.to_owned();
                    let _ = on_query.update(cx, |shell, cx| shell.rank_notes(&query, cx));
                }),
            PaletteMode::Search => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Search notes")
                .items(palette.hits.iter().enumerate().map(|(row, hit)| {
                    let title = hit.title.clone();
                    let path = hit.path.clone();
                    let shown_path = if show_extensions {
                        path.clone()
                    } else {
                        path.strip_suffix(".md").unwrap_or(&path).to_owned()
                    };
                    let snippet = hit.snippet.clone();
                    let id = format!("search-hit-{row}");
                    CommandItem::new().label(title.clone()).child(move |_, cx| {
                        div()
                            .id(id.clone())
                            .test_support()
                            .aria_label(format!("{title} - {path} - {snippet}"))
                            .flex()
                            .flex_col()
                            .w_full()
                            .min_w_0()
                            // Each line stays on the palette's measure; a long
                            // title or snippet ends with the same ellipsis as
                            // every other row instead of clipping at the edge.
                            .child(div().min_w_0().truncate().text_sm().child(title.clone()))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(shown_path.clone()),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(snippet.clone()),
                            )
                            .into_any_element()
                    })
                }))
                .on_query(move |query, window, cx| {
                    let query = query.to_owned();
                    let _ = on_query.update(cx, |shell, cx| shell.run_search(&query, window, cx));
                })
                .empty(move |state, _, cx| {
                    let (message, color, role) = if let Some(status) = &empty_status {
                        let (color, role) = match status.tone {
                            NoticeTone::Info => (cx.theme().muted_foreground, Role::Status),
                            NoticeTone::Danger => (cx.theme().danger_foreground, Role::Alert),
                        };
                        (status.message.clone(), color, role)
                    } else if state.query(cx).is_empty() {
                        (
                            "Type to search notes".to_owned(),
                            cx.theme().muted_foreground,
                            Role::Status,
                        )
                    } else {
                        (
                            "No results found.".to_owned(),
                            cx.theme().muted_foreground,
                            Role::Status,
                        )
                    };
                    div()
                        .id("search-empty")
                        .role(role)
                        .test_support()
                        .aria_label(message.clone())
                        .py_6()
                        .w_full()
                        .text_center()
                        .text_sm()
                        .text_color(color)
                        .child(message)
                }),
            PaletteMode::Commands => Command::new(&palette.state)
                .placeholder("Run a command")
                .items(
                    self.command_list()
                        .into_iter()
                        .map(|(label, id)| command_item(label, id)),
                ),
            PaletteMode::Templates => Command::new(&palette.state)
                .placeholder("Choose a template")
                .items(palette.ranked.iter().map(|path| {
                    CommandItem::new().label(super::tree::display_name(
                        path.rsplit('/').next().unwrap_or(path),
                        show_extensions,
                    ))
                })),
            PaletteMode::InsertEvent => Command::new(&palette.state)
                .placeholder("Reference an event")
                .items(
                    self.event_choices()
                        .into_iter()
                        .map(|(_, label)| CommandItem::new().label(label)),
                ),
            PaletteMode::Themes => self.theme_command(&palette.state, cx),
            PaletteMode::NewNote => {
                let placeholder = match &palette.target {
                    Some(folder) => format!("Note name - in {folder}"),
                    None => "Note name - at the vault root".to_owned(),
                };
                prompt_command(
                    &palette.state,
                    placeholder,
                    "Create note",
                    prompt_disabled,
                    prompt_shell.clone(),
                )
            }
            PaletteMode::NewDrawing => {
                let placeholder = match &palette.target {
                    Some(folder) => format!("Drawing name - in {folder}"),
                    None => "Drawing name - at the vault root".to_owned(),
                };
                prompt_command(
                    &palette.state,
                    placeholder,
                    "Create drawing",
                    prompt_disabled,
                    prompt_shell.clone(),
                )
            }
            PaletteMode::NewFolder => {
                let placeholder = match &palette.target {
                    Some(folder) => format!("Folder name - in {folder}"),
                    None => "Folder name - at the vault root".to_owned(),
                };
                prompt_command(
                    &palette.state,
                    placeholder,
                    "Create folder",
                    prompt_disabled,
                    prompt_shell.clone(),
                )
            }
            PaletteMode::MoveEntry => {
                let placeholder = match &palette.target {
                    Some(path) => format!("Folder path - empty moves {path} to the vault root"),
                    None => "Folder path - empty moves to the vault root".to_owned(),
                };
                prompt_command(
                    &palette.state,
                    placeholder,
                    "Move",
                    prompt_disabled,
                    prompt_shell.clone(),
                )
            }
            PaletteMode::RenameNote => {
                let placeholder = match &palette.target {
                    Some(path) => format!("New name - for {path}"),
                    None => "New name - for this item".to_owned(),
                };
                prompt_command(
                    &palette.state,
                    placeholder,
                    "Rename",
                    prompt_disabled,
                    prompt_shell.clone(),
                )
            }
            PaletteMode::ImportIcs => prompt_command(
                &palette.state,
                "ICS file path - to import",
                "Import file",
                prompt_disabled,
                prompt_shell.clone(),
            ),
            PaletteMode::ExportIcs => prompt_command(
                &palette.state,
                "ICS file path - where to save",
                "Export calendar",
                prompt_disabled,
                prompt_shell.clone(),
            ),
        };
        let command = command
            .max_h(rems(scale::PALETTE_MAX_H))
            .on_confirm(move |index, window, cx| {
                let _ = confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
            })
            .on_cancel(move |window, cx| {
                let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
            });
        let footer = match palette.mode {
            PaletteMode::NewNote
            | PaletteMode::NewDrawing
            | PaletteMode::NewFolder
            | PaletteMode::MoveEntry
            | PaletteMode::RenameNote => self
                .entry_message
                .clone()
                .map(|message| ("new-note-message", Notice::danger(message))),
            PaletteMode::ImportIcs | PaletteMode::ExportIcs => self
                .ics_message
                .clone()
                .map(|message| ("ics-message", Notice::danger(message))),
            PaletteMode::Search if !palette.hits.is_empty() => palette
                .status
                .clone()
                .map(|status| ("search-status", status)),
            PaletteMode::Themes => self
                .theme_problems()
                .map(|notice| ("theme-problems", notice)),
            _ => None,
        };
        let command = if let Some((id, notice)) = footer {
            command.footer(move |_, _, cx| {
                div()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .px_3()
                    .py_2()
                    .child(inline_notice(id, &notice, cx))
            })
        } else {
            command
        };

        let panel = overlay_enter(
            div()
                .relative()
                .w(rems(scale::PALETTE))
                .max_w_full()
                .flex()
                .flex_col()
                .child(command),
            "palette-panel",
            rems(0.),
            rems(SETTLE_REMS),
            false,
        );
        overlay_enter(
            div()
                .id("palette")
                .test_support()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .justify_center()
                .items_start()
                .pt(rems(scale::PANEL_TOP))
                .bg(overlay)
                .on_action(cx.listener(Self::dismiss_palette))
                .child(panel),
            "palette-backdrop",
            rems(0.),
            rems(0.),
            false,
        )
        .into_any_element()
    }
}

/// A palette that confirms one typed value: new note or an ICS path.
fn prompt_command(
    state: &Entity<CommandState>,
    placeholder: impl Into<SharedString>,
    label: impl Into<SharedString>,
    disabled: bool,
    shell: WeakEntity<Shell>,
) -> Command {
    Command::new(state)
        .filterable(false)
        .placeholder(placeholder)
        .items([CommandItem::new().label(label).disabled(disabled)])
        .on_query(move |_, _, cx| {
            let _ = shell.update(cx, |_, cx| cx.notify());
        })
}

/// The bound action behind a palette command, for its key hint.
fn command_action(id: CommandId) -> Option<Box<dyn Action>> {
    Some(match id {
        CommandId::Notes => Box::new(OpenNotes),
        CommandId::SearchNotes => Box::new(OpenSearch),
        CommandId::NewNote => Box::new(NewNote),
        CommandId::Calendar => Box::new(ToggleCalendar),
        CommandId::OpenInNewTab => Box::new(OpenInNewTab),
        CommandId::ToggleSource => Box::new(ToggleSource),
        CommandId::OpenDailyNote => Box::new(OpenDailyNote),
        CommandId::FindInNote => Box::new(FindInNote),
        CommandId::TogglePreview => Box::new(TogglePreview),
        CommandId::CloseTab => Box::new(CloseTab),
        CommandId::ToggleFullScreen => Box::new(ToggleFullScreen),
        CommandId::Quit => Box::new(Quit),
        _ => return None,
    })
}

/// A command row; one whose action has a key shows it at the trailing edge, read
/// from the live keymap. `CommandItem::action` would draw the hint too, but confirm
/// would then dispatch the action as well as running the command.
// shortcut: a row with a hint loses the kit's query highlight (not public in
// gpui-kit 0.13), upgrade when the kit exposes it or a hint-only item option.
fn command_item(label: &'static str, id: CommandId) -> CommandItem {
    let mut item = CommandItem::new().label(label);
    // Labels name the result ("Move note to trash"); "delete" is what people type.
    if label.contains("trash") || label.starts_with("Remove") {
        item = item.keywords(["delete"]);
    }
    if id == CommandId::InsertMath {
        item = item.keywords(["latex", "equation", "formula"]);
    }
    if id == CommandId::InsertEvent {
        item = item.keywords(["calendar", "link"]);
    }
    let Some(action) = command_action(id) else {
        return item;
    };
    item.child(move |window, cx| {
        let stroke = window
            .highest_precedence_binding_for_action(action.as_ref())
            .and_then(|binding| {
                binding.keystrokes().first().map(|key| Keystroke {
                    modifiers: *key.modifiers(),
                    key: key.key().into(),
                    key_char: None,
                })
            });
        let mut row = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().foreground)
                    .child(label),
            );
        if let Some(stroke) = stroke {
            row = row.child(
                div()
                    .id(SharedString::from(format!("command-key-{label}")))
                    .test_support()
                    .aria_label(Kbd::format(&stroke))
                    .flex_none()
                    .child(Kbd::new(stroke)),
            );
        }
        row.into_any_element()
    })
}
