//! The top bar, its menus and the menu row helpers.

use super::*;

impl Shell {
    pub(super) fn top_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar = cx.theme().sidebar;
        let border = cx.theme().sidebar_border;
        let muted = cx.theme().muted_foreground;
        div()
            .id("top-bar")
            .test_support()
            .flex()
            .items_center()
            .gap_1()
            .h(rems(2.125))
            .px_3()
            .bg(sidebar)
            .border_b_1()
            .border_color(border)
            // Equal side regions keep the vault jump control at the window centre.
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_1()
                    .child(
                        Button::new("menu-file")
                            .label("File")
                            .ghost()
                            .small()
                            .compact()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::File, cx)),
                            ),
                    )
                    .child(
                        Button::new("menu-view")
                            .label("View")
                            .ghost()
                            .small()
                            .compact()
                            .on_click(
                                cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::View, cx)),
                            ),
                    )
                    .child(
                        Button::new("menu-settings")
                            .label("Settings")
                            .ghost()
                            .small()
                            .compact()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_menu(TopMenu::Settings, cx)
                            })),
                    ),
            )
            .when(self.vault.is_some(), |bar| {
                // A quiet field, not bare text: the bar's one navigation
                // control should read as a control before it is hovered.
                let jump = ButtonCustomVariant::new(cx)
                    .color(border)
                    .foreground(cx.theme().foreground)
                    .hover(cx.theme().list_hover)
                    .active(cx.theme().list_active);
                bar.child(
                    Button::new("top-bar-jump")
                        .label("Go to note")
                        .icon(Icon::new(IconName::Search))
                        .custom(jump)
                        .small()
                        .gap_2()
                        .px_3()
                        .tooltip("Jump to a note in this vault")
                        .accessibility_label("Go to note")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_palette(PaletteMode::Notes, window, cx);
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_end()
                    .when_some(self.vault.as_ref(), |right, vault| {
                        right.child(
                            div()
                                .id("vault-name")
                                .test_support()
                                .aria_label(vault.name.clone())
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(muted)
                                .child(vault.name.clone()),
                        )
                    }),
            )
    }

    pub(super) fn toggle_menu(&mut self, menu: TopMenu, cx: &mut Context<Self>) {
        self.open_menu = (self.open_menu != Some(menu)).then_some(menu);
        cx.notify();
    }

    /// The open menu's panel, painted after the content so it stays on top.
    // shortcut: pointer-first menus with no arrow traversal, upgrade when the
    // menus grow submenus or a keyboard-only menu path is needed.
    pub(super) fn top_menu_panel(&self, menu: TopMenu, cx: &mut Context<Self>) -> AnyElement {
        let popover = cx.theme().popover;
        let foreground = cx.theme().popover_foreground;
        let border = cx.theme().border;
        let rows = match menu {
            TopMenu::File => self.file_menu(cx),
            TopMenu::View => self.view_menu(cx),
            TopMenu::Settings => self.settings_menu(cx),
        };

        // shortcut: fixed offsets under the current labels, upgrade to
        // measured trigger bounds when labels or locale make them drift.
        let left = match menu {
            TopMenu::File => 12.,
            TopMenu::View => 62.,
            TopMenu::Settings => 112.,
        };
        div()
            .id("top-menu")
            .test_support()
            .occlude()
            .absolute()
            .top(rems(2.125))
            .left(rems(left / 16.))
            .w(rems(15.))
            .py_1()
            .bg(popover)
            .text_color(foreground)
            // The top bar's hairline is this panel's top edge; a second border
            // here would draw it twice.
            .border_l_1()
            .border_r_1()
            .border_b_1()
            .border_color(border)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.open_menu = None;
                cx.notify();
            }))
            .children(rows)
            .into_any_element()
    }

    fn file_menu(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let has_vault = self.vault.is_some();
        let note = self.active_tab().map(|tab| tab.path.clone());
        let has_note = note.is_some();
        let mut rows: Vec<AnyElement> = vec![top_menu_item(
            "menu-file-new-note",
            "New note",
            has_vault,
            false,
            cx,
            |this, window, cx| this.new_note_prompt(&NewNote, window, cx),
        )];
        rows.push(top_menu_item(
            "menu-file-new-folder",
            "New folder",
            has_vault,
            false,
            cx,
            |this, window, cx| {
                this.open_entry_prompt(PaletteMode::NewFolder, None, None, window, cx);
            },
        ));
        rows.push(top_menu_item(
            "menu-file-new-project",
            "New project",
            has_vault,
            false,
            cx,
            |this, window, cx| {
                this.open_entry_prompt(PaletteMode::NewProject, None, None, window, cx);
            },
        ));
        rows.push(top_menu_item(
            "menu-file-save",
            "Save",
            has_note,
            false,
            cx,
            |this, window, cx| this.save_note(&SaveNote, window, cx),
        ));
        let rename_target = note.clone();
        rows.push(top_menu_item(
            "menu-file-rename",
            "Rename note",
            has_note,
            false,
            cx,
            move |this, window, cx| {
                if let Some(path) = &rename_target {
                    this.rename_prompt(path, window, cx);
                }
            },
        ));
        rows.push(top_menu_item(
            "menu-file-trash",
            "Move note to trash",
            has_note,
            false,
            cx,
            move |this, window, cx| {
                if let Some(path) = &note {
                    this.trash_entry(path, window, cx);
                }
            },
        ));
        rows.push(top_menu_separator(cx));
        rows.push(top_menu_item(
            "menu-file-open",
            "Go to note",
            has_vault,
            false,
            cx,
            |this, window, cx| this.open_palette(PaletteMode::Notes, window, cx),
        ));
        rows.push(top_menu_item(
            "menu-file-search",
            "Search notes",
            has_vault,
            false,
            cx,
            |this, window, cx| this.open_search(&OpenSearch, window, cx),
        ));
        rows.push(top_menu_item(
            "menu-file-reload",
            "Reload notes",
            has_vault,
            false,
            cx,
            |this, window, cx| this.reload(window, cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(top_menu_item(
            "menu-file-quit",
            "Quit",
            true,
            false,
            cx,
            |this, window, cx| this.quit(window, cx),
        ));
        rows
    }

    fn view_menu(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        // A calendar tab can stay open while another pane shows; only the pane
        // decides which of these destination items is checked.
        let has_note = self.active_tab().is_some() && !self.is_dashboard_open();
        let notes = self.pane == SidebarPane::Notes;
        let tasks = self.pane == SidebarPane::Tasks;
        let calendar = self.pane == SidebarPane::Calendar;
        let projects = self.pane == SidebarPane::Projects;
        let preview = self.active_tab().is_some_and(|tab| tab.preview);
        let can_zoom_in = self.zoom < 2.0;
        let can_zoom_out = self.zoom > 0.5;
        let can_reset_zoom = self.zoom != 1.0;
        let mut rows: Vec<AnyElement> = vec![top_menu_item(
            "menu-view-notes",
            "Notes",
            true,
            notes,
            cx,
            |this, window, cx| this.show_notes(window, cx),
        )];
        rows.push(top_menu_item(
            "menu-view-tasks",
            "Tasks",
            true,
            tasks,
            cx,
            |this, window, cx| this.show_tasks(window, cx),
        ));
        rows.push(top_menu_item(
            "menu-view-calendar",
            "Calendar",
            self.vault.is_some(),
            calendar,
            cx,
            |this, window, cx| this.show_calendar(window, cx),
        ));
        rows.push(top_menu_item(
            "menu-view-projects",
            "Projects",
            true,
            projects,
            cx,
            |this, window, cx| this.show_projects(window, cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(top_menu_item(
            "menu-view-preview",
            "Toggle preview",
            has_note,
            preview,
            cx,
            |this, window, cx| this.toggle_preview(&TogglePreview, window, cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(top_menu_item(
            "menu-view-sidebar",
            "Sidebar",
            true,
            self.layout.sidebar,
            cx,
            |this, _, cx| this.toggle_sidebar(cx),
        ));
        rows.push(top_menu_item(
            "menu-view-status",
            "Status bar",
            true,
            self.layout.status_bar,
            cx,
            |this, _, cx| this.toggle_status_bar(cx),
        ));
        rows.push(top_menu_item(
            "menu-view-sidebar-right",
            "Sidebar on the right",
            self.layout.sidebar,
            self.layout.sidebar_side == SidebarSide::Right,
            cx,
            |this, _, cx| this.toggle_sidebar_side(cx),
        ));
        rows.push(top_menu_item(
            "menu-view-theme",
            "Dark theme",
            true,
            cx.theme().is_dark(),
            cx,
            |this, _, cx| this.toggle_theme(cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(top_menu_item(
            "menu-view-zoom-in",
            "Zoom in",
            can_zoom_in,
            false,
            cx,
            |this, window, cx| this.zoom_in(&ZoomIn, window, cx),
        ));
        rows.push(top_menu_item(
            "menu-view-zoom-out",
            "Zoom out",
            can_zoom_out,
            false,
            cx,
            |this, window, cx| this.zoom_out(&ZoomOut, window, cx),
        ));
        rows.push(top_menu_item(
            "menu-view-zoom-reset",
            "Reset zoom",
            can_reset_zoom,
            self.zoom == 1.0,
            cx,
            |this, window, cx| this.zoom_reset(&ZoomReset, window, cx),
        ));
        rows
    }

    /// Switch light/dark from the View menu and remember it in settings.json.
    pub(super) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = if cx.theme().is_dark() {
            app_runtime::Theme::Light
        } else {
            app_runtime::Theme::Dark
        };
        crate::theme::apply(cx, next);
        // A mode change reloads the registered theme, so restore the zoomed sizes.
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * self.zoom);
            theme.mono_font_size = px(BASE_MONO_SIZE * self.zoom);
        });
        // Zorite keeps its palette per editor, so every Live tab takes the new one.
        let style = crate::theme::syntax_style(cx);
        for tab in &self.tabs {
            if tab.preview || !tab.live {
                continue;
            }
            if let NoteBody::Loaded { editor, .. } = &tab.body {
                editor.update(cx, |editor, cx| {
                    editor.set_markdown_style(style.clone(), cx)
                });
            }
        }
        if let Some(Err(error)) = self.app_paths.as_ref().map(|paths| paths.save_theme(next)) {
            tracing::warn!(%error, "theme changed, but settings.json was not updated");
        }
        cx.notify();
    }

    fn settings_menu(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let folder = self.config_dir.as_deref().map(file_url);
        let settings = self
            .config_dir
            .as_ref()
            .filter(|dir| dir.join("settings.json").is_file())
            .map(|dir| file_url(&dir.join("settings.json")));
        let keymap = self
            .config_dir
            .as_ref()
            .filter(|dir| dir.join("keymap.json").is_file())
            .map(|dir| file_url(&dir.join("keymap.json")));

        let mut rows: Vec<AnyElement> = vec![top_menu_item(
            "menu-settings-vault",
            if self.vault.is_some() {
                "Change vault folder…"
            } else {
                "Choose vault folder…"
            },
            true,
            false,
            cx,
            |this, window, cx| this.choose_vault(window, cx),
        )];
        rows.push(top_menu_item(
            "menu-settings-folder",
            "Open config folder",
            folder.is_some(),
            false,
            cx,
            move |_, _, cx| {
                if let Some(url) = &folder {
                    cx.open_url(url);
                }
            },
        ));
        let enabled = settings.is_some();
        rows.push(top_menu_item(
            "menu-settings-settings",
            "Open settings.json",
            enabled,
            false,
            cx,
            move |_, _, cx| {
                if let Some(url) = &settings {
                    cx.open_url(url);
                }
            },
        ));
        let enabled = keymap.is_some();
        rows.push(top_menu_item(
            "menu-settings-keymap",
            "Open keymap.json",
            enabled,
            false,
            cx,
            move |_, _, cx| {
                if let Some(url) = &keymap {
                    cx.open_url(url);
                }
            },
        ));
        rows
    }
}

pub(super) fn top_menu_item(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    checked: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let foreground = cx.theme().popover_foreground;
    let muted = cx.theme().muted_foreground;
    let hover = cx.theme().list_hover;
    div()
        .id(id)
        .role(Role::MenuItem)
        .test_support()
        .aria_label(label)
        // The check mark is visual only otherwise; expose it as the item state.
        .aria_selected(checked)
        .flex()
        .items_center()
        .gap_4()
        .h(rems(1.75))
        .px_3()
        .when(enabled, |row| {
            row.cursor_pointer()
                .hover(move |row| row.bg(hover))
                .on_click(cx.listener(move |this, _, window, cx| {
                    on_click(this, window, cx);
                    this.open_menu = None;
                    cx.notify();
                }))
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .w(rems(0.75))
                        .flex()
                        .justify_center()
                        .text_color(foreground)
                        .when(checked, |slot| {
                            slot.child(Icon::new(IconName::Check).size(rems(0.75)))
                        }),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(if enabled { foreground } else { muted })
                        .child(label),
                ),
        )
        .into_any_element()
}

pub(super) fn top_menu_separator(cx: &mut Context<Shell>) -> AnyElement {
    div()
        .h(rems(0.0625))
        .mx_2()
        .my_1()
        .bg(cx.theme().border)
        .into_any_element()
}
