//! The top bar, its menus and the menu row helpers.

use super::motion::{SETTLE_REMS, enter, overlay_enter};
use super::*;
use crate::window_chrome;
use gpui_kit::{MouseButton, MouseDownEvent, MouseMoveEvent};

/// The top bar is one chrome bar high.
const TOP_BAR_REMS: f32 = scale::BAR;
/// The trigger's square cell; the menu strip slides out from behind it.
const MENU_TRIGGER_REMS: f32 = scale::BAR;
/// Sizes are label width plus the 12px leading and trailing inset, so the strip
/// reads as one row with even gaps and every panel stays pinned under its cell.
const MENU_FILE_REMS: f32 = scale::MENU_FILE;
const MENU_VIEW_REMS: f32 = scale::MENU_VIEW;
const MENU_SETTINGS_REMS: f32 = scale::MENU_SETTINGS;
const MENU_HELP_REMS: f32 = scale::MENU_HELP;
pub(super) const MENU_STRIP_REMS: f32 = scale::MENU_STRIP;

impl Shell {
    pub(super) fn top_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar = cx.theme().sidebar;
        let border = cx.theme().sidebar_border;
        let muted = cx.theme().muted_foreground;
        let close = cx.listener(|this, _: &ClickEvent, window, cx| this.quit(window, cx));
        div()
            .id("top-bar")
            .test_support()
            .flex()
            .items_center()
            .gap_1()
            .h(rems(TOP_BAR_REMS))
            .bg(sidebar)
            .border_b_1()
            .border_color(border)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window_chrome::drag_mouse_down(&mut this.window_drag, event, window, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.window_drag = false),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                window_chrome::drag_mouse_move(&mut this.window_drag, event, window, cx);
            }))
            .on_mouse_down_out(cx.listener(|this, _, _, _| this.window_drag = false))
            // Equal side regions keep the vault jump control at the window centre.
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .h_full()
                    .gap_1()
                    .child(top_menu_trigger(self.menu_bar_open, cx))
                    // The strip is a transient menu bar: a click anywhere else folds it.
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        if this.menu_bar_open && this.open_menu.is_none() {
                            this.menu_bar_open = false;
                            cx.notify();
                        }
                    }))
                    .when(self.menu_bar_open, |left| {
                        // The strip is an overlay: sliding it out must not move the
                        // jump control off the window's midline.
                        left.child(
                            div()
                                .absolute()
                                .left(rems(MENU_TRIGGER_REMS))
                                .top_0()
                                .h_full()
                                .w(rems(MENU_STRIP_REMS))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .id("menu-bar-cells")
                                        .test_support()
                                        .relative()
                                        .flex()
                                        .h_full()
                                        .w(rems(MENU_STRIP_REMS))
                                        .child(top_menu_button(
                                            "menu-file",
                                            "File",
                                            MENU_FILE_REMS,
                                            self.open_menu == Some(TopMenu::File),
                                            cx,
                                            |this, _, cx| this.toggle_menu(TopMenu::File, cx),
                                        ))
                                        .child(top_menu_button(
                                            "menu-view",
                                            "View",
                                            MENU_VIEW_REMS,
                                            self.open_menu == Some(TopMenu::View),
                                            cx,
                                            |this, _, cx| this.toggle_menu(TopMenu::View, cx),
                                        ))
                                        .child(top_menu_button(
                                            "menu-settings",
                                            "Settings",
                                            MENU_SETTINGS_REMS,
                                            self.open_menu == Some(TopMenu::Settings),
                                            cx,
                                            |this, _, cx| this.toggle_menu(TopMenu::Settings, cx),
                                        ))
                                        .child(top_menu_button(
                                            "menu-help",
                                            "Help",
                                            MENU_HELP_REMS,
                                            self.open_menu == Some(TopMenu::Help),
                                            cx,
                                            |this, _, cx| this.toggle_menu(TopMenu::Help, cx),
                                        ))
                                        .with_animation(
                                            "menu-bar-enter",
                                            enter(),
                                            |cells, delta| {
                                                cells.left(rems(-MENU_STRIP_REMS * (1.0 - delta)))
                                            },
                                        ),
                                ),
                        )
                    }),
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
                    .h_full()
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
                                .pr_3()
                                .text_sm()
                                .text_color(muted)
                                .child(vault.name.clone()),
                        )
                    })
                    .when_some(
                        window_chrome::window_controls(window, cx, close),
                        |right, controls| right.child(controls),
                    ),
            )
    }

    pub(super) fn toggle_menu(&mut self, menu: TopMenu, cx: &mut Context<Self>) {
        self.open_menu = (self.open_menu != Some(menu)).then_some(menu);
        self.menu_cursor = None;
        cx.notify();
    }

    /// Reveal or hide the File / View / Settings / Help strip. Collapsing it also
    /// dismisses any menu it held open.
    pub(super) fn toggle_menu_bar(&mut self, cx: &mut Context<Self>) {
        self.menu_bar_open = !self.menu_bar_open;
        if !self.menu_bar_open {
            self.open_menu = None;
        }
        cx.notify();
    }

    /// The open menu's panel, painted after the content so it stays on top.
    // shortcut: no submenus or type-ahead, upgrade when a menu needs either.
    pub(super) fn top_menu_panel(&self, menu: TopMenu, cx: &mut Context<Self>) -> AnyElement {
        let popover = cx.theme().popover;
        let foreground = cx.theme().popover_foreground;
        let border = cx.theme().border;
        self.menu_actions.borrow_mut().clear();
        let rows = match menu {
            TopMenu::File => self.file_menu(cx),
            TopMenu::View => self.view_menu(cx),
            TopMenu::Settings => self.settings_menu(cx),
            TopMenu::Help => self.help_menu(cx),
        };

        let left = MENU_TRIGGER_REMS
            + match menu {
                TopMenu::File => 0.,
                TopMenu::View => MENU_FILE_REMS,
                TopMenu::Settings => MENU_FILE_REMS + MENU_VIEW_REMS,
                TopMenu::Help => MENU_FILE_REMS + MENU_VIEW_REMS + MENU_SETTINGS_REMS,
            };
        overlay_enter(
            div()
                .id("top-menu")
                .test_support()
                .occlude()
                .absolute()
                .left(rems(left))
                .w(rems(scale::MENU))
                .py_1()
                .bg(popover)
                .text_color(foreground)
                // The top bar's hairline is this panel's top edge; a second border
                // here would draw it twice.
                .border_l_1()
                .border_r_1()
                .border_b_1()
                .border_color(border)
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.open_menu = None;
                    if event.position.y > window.rem_size() * TOP_BAR_REMS {
                        this.menu_bar_open = false;
                    }
                    cx.notify();
                }))
                .children(rows),
            "top-menu-enter",
            // The panel hangs from the top bar's bottom edge.
            rems(TOP_BAR_REMS),
            rems(SETTLE_REMS),
            false,
        )
        .into_any_element()
    }

    fn file_menu(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let has_vault = self.vault.is_some();
        // A view tab in front hides the last note, so note rows must not act on it.
        let note = self
            .active_tab()
            .filter(|_| !self.view_selected())
            .map(|tab| tab.path.clone());
        let has_note = note.is_some();
        let mut rows: Vec<AnyElement> = vec![self.menu_item(
            "menu-file-new-note",
            "New note…",
            has_vault,
            false,
            cx,
            |this, window, cx| this.new_note_prompt(&NewNote, window, cx),
        )];
        rows.push(self.menu_item(
            "menu-file-new-drawing",
            "New drawing…",
            has_vault,
            false,
            cx,
            |this, window, cx| {
                this.open_entry_prompt(PaletteMode::NewDrawing, None, None, window, cx);
            },
        ));
        rows.push(self.menu_item(
            "menu-file-new-folder",
            "New folder…",
            has_vault,
            false,
            cx,
            |this, window, cx| {
                this.open_entry_prompt(PaletteMode::NewFolder, None, None, window, cx);
            },
        ));
        rows.push(self.menu_item(
            "menu-file-new-project",
            "New project…",
            has_vault,
            false,
            cx,
            |this, window, cx| {
                this.open_entry_prompt(PaletteMode::NewProject, None, None, window, cx);
            },
        ));
        rows.push(self.menu_item(
            "menu-file-template",
            "New note from template…",
            has_vault,
            false,
            cx,
            |this, window, cx| this.new_from_template(window, cx),
        ));
        rows.push(self.menu_item(
            "menu-file-daily",
            "Open daily note",
            has_vault,
            false,
            cx,
            |this, window, cx| this.open_daily_note(window, cx),
        ));
        rows.push(self.menu_item(
            "menu-file-capture",
            "Capture task or event…",
            has_vault,
            false,
            cx,
            |this, window, cx| this.open_capture_prompt(window, cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(self.menu_item(
            "menu-file-save",
            "Save",
            has_note,
            false,
            cx,
            |this, window, cx| this.save_note(&SaveNote, window, cx),
        ));
        let rename_target = note.clone();
        rows.push(self.menu_item(
            "menu-file-rename",
            "Rename note…",
            has_note,
            false,
            cx,
            move |this, window, cx| {
                if let Some(path) = &rename_target {
                    this.rename_prompt(path, window, cx);
                }
            },
        ));
        rows.push(self.menu_item(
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
        rows.push(self.menu_item(
            "menu-file-open",
            "Go to note",
            has_vault,
            false,
            cx,
            |this, window, cx| this.open_palette(PaletteMode::Notes, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-file-search",
            "Search notes",
            has_vault,
            false,
            cx,
            |this, window, cx| this.open_search(&OpenSearch, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-file-find",
            "Find in note",
            has_note,
            false,
            cx,
            |this, window, cx| this.open_find(&FindInNote, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-file-commands",
            "Command palette",
            true,
            false,
            cx,
            |this, window, cx| this.open_palette(PaletteMode::Commands, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-file-reload",
            "Reload notes",
            has_vault,
            false,
            cx,
            |this, window, cx| this.reload(window, cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(self.menu_item(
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
        // Views are tabs; the selected tab alone decides which item is checked.
        let has_note = self.active_tab().is_some() && !self.view_selected();
        let tasks = self.tasks_surface();
        let calendar = self.calendar_surface();
        let projects = self.projects_surface();
        let notes = !self.view_selected();
        let preview = self.active_tab().is_some_and(|tab| tab.preview);
        let can_zoom_in = self.zoom < 2.0;
        let can_zoom_out = self.zoom > 0.5;
        let can_reset_zoom = self.zoom != 1.0;
        let can_increase_editor_font =
            self.editor_font_size < app_runtime::Settings::EDITOR_FONT_SIZE_MAX;
        let can_decrease_editor_font =
            self.editor_font_size > app_runtime::Settings::EDITOR_FONT_SIZE_MIN;
        let can_reset_editor_font =
            self.editor_font_size != app_runtime::Settings::EDITOR_FONT_SIZE_DEFAULT;
        let mut rows: Vec<AnyElement> = vec![self.menu_item(
            "menu-view-notes",
            "Notes",
            true,
            notes,
            cx,
            |this, window, cx| this.show_notes(window, cx),
        )];
        rows.push(self.menu_item(
            "menu-view-home",
            "Home",
            self.vault.is_some(),
            self.home_selected(),
            cx,
            |this, window, cx| this.show_home(window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-tasks",
            "Tasks",
            self.vault.is_some(),
            tasks,
            cx,
            |this, window, cx| this.show_tasks(window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-calendar",
            "Calendar",
            self.vault.is_some(),
            calendar,
            cx,
            |this, window, cx| this.show_calendar(window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-projects",
            "Projects",
            self.vault.is_some(),
            projects,
            cx,
            |this, window, cx| this.show_projects(window, cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(self.menu_item(
            "menu-view-preview",
            "Reading view",
            has_note,
            preview,
            cx,
            |this, window, cx| this.toggle_preview(&TogglePreview, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-readable-width",
            "Readable line width",
            true,
            self.layout.readable_width,
            cx,
            |this, _, cx| this.toggle_readable_width(cx),
        ));
        rows.push(self.menu_item(
            "menu-view-smooth-scroll",
            "Smooth scrolling",
            true,
            self.layout.smooth_scroll,
            cx,
            |this, _, cx| this.toggle_smooth_scroll(cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(self.menu_item(
            "menu-view-right-panel",
            "Backlinks, outline and events",
            self.vault.is_some(),
            self.layout.right_panel,
            cx,
            |this, window, cx| this.toggle_right_panel(window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-sidebar",
            "Sidebar",
            true,
            self.layout.sidebar,
            cx,
            |this, _, cx| this.toggle_sidebar(cx),
        ));
        rows.push(self.menu_item(
            "menu-view-status",
            "Status bar",
            true,
            self.layout.status_bar,
            cx,
            |this, _, cx| this.toggle_status_bar(cx),
        ));
        rows.push(self.menu_item(
            "menu-view-sidebar-right",
            "Sidebar on the right",
            self.layout.sidebar,
            self.layout.sidebar_side == SidebarSide::Right,
            cx,
            |this, _, cx| this.toggle_sidebar_side(cx),
        ));
        rows.push(self.menu_item(
            "menu-view-theme",
            "Dark theme",
            true,
            cx.theme().is_dark(),
            cx,
            |this, _, cx| this.toggle_theme(cx),
        ));
        rows.push(self.menu_item(
            "menu-view-full-screen",
            "Full screen",
            true,
            false,
            cx,
            |_, window, _| window.toggle_fullscreen(),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(self.menu_item(
            "menu-view-zoom-in",
            "Zoom in",
            can_zoom_in,
            false,
            cx,
            |this, window, cx| this.zoom_in(&ZoomIn, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-zoom-out",
            "Zoom out",
            can_zoom_out,
            false,
            cx,
            |this, window, cx| this.zoom_out(&ZoomOut, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-zoom-reset",
            "Reset zoom",
            can_reset_zoom,
            // An action, not a toggle: at 100% it is disabled, not checked.
            false,
            cx,
            |this, window, cx| this.zoom_reset(&ZoomReset, window, cx),
        ));
        rows.push(top_menu_separator(cx));
        rows.push(self.menu_item(
            "menu-view-editor-font-in",
            "Increase editor font size",
            can_increase_editor_font,
            false,
            cx,
            |this, window, cx| this.editor_font_in(&EditorFontIn, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-editor-font-out",
            "Decrease editor font size",
            can_decrease_editor_font,
            false,
            cx,
            |this, window, cx| this.editor_font_out(&EditorFontOut, window, cx),
        ));
        rows.push(self.menu_item(
            "menu-view-editor-font-reset",
            "Reset editor font size",
            can_reset_editor_font,
            false,
            cx,
            |this, window, cx| this.editor_font_reset(&EditorFontReset, window, cx),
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
        let zoom = self.zoom;
        let editor_font = self.editor_font_size;
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = px(editor_font as f32 * zoom);
        });
        self.refresh_math_look(cx);
        // Zorite keeps its palette per editor, so every Live tab takes the new one.
        let style = crate::theme::syntax_style(cx);
        for tab in self.notes() {
            if tab.preview || !tab.live {
                continue;
            }
            if let NoteBody::Loaded { editor, .. } = &tab.body {
                editor.update(cx, |editor, cx| {
                    editor.set_markdown_style(style.clone(), cx)
                });
            }
        }
        if let Some(Err(error)) = self
            .app_paths
            .as_ref()
            .map(|paths| paths.save_theme(self.vault_root(), next))
        {
            tracing::warn!(%error, "theme changed, but settings.json was not updated");
            self.show_notice(
                Notice::danger(format!(
                    "Theme changed for now, but settings.json was not updated: {error}"
                )),
                cx,
            );
        }
        cx.notify();
    }

    fn settings_menu(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let folder = self.config_dir.as_deref().map(file_url);
        let has_paths = self.app_paths.is_some();

        let mut rows: Vec<AnyElement> = vec![self.menu_item(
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
        rows.push(self.menu_item(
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
        rows.push(self.menu_item(
            "menu-settings-settings",
            "Open settings.json",
            has_paths,
            false,
            cx,
            |this, _, cx| this.open_config_file("settings.json", SETTINGS_STARTER, cx),
        ));
        rows.push(self.menu_item(
            "menu-settings-keymap",
            "Open keymap.json",
            has_paths,
            false,
            cx,
            |this, _, cx| this.open_config_file("keymap.json", &keymap_starter(), cx),
        ));
        rows.push(self.menu_item(
            "menu-settings-about",
            "About ksic",
            true,
            false,
            cx,
            |this, _, cx| this.show_about(cx),
        ));
        rows
    }

    fn help_menu(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![self.menu_item(
            "menu-help-welcome",
            "Show welcome guide",
            true,
            false,
            cx,
            |this, window, cx| this.open_welcome(window, cx),
        )]
    }

    /// Open a settings file in the user's editor, writing a commented starter first when
    /// the file does not exist yet.
    pub(super) fn open_config_file(&mut self, name: &str, starter: &str, cx: &mut Context<Self>) {
        let Some(paths) = self.app_paths.as_ref() else {
            return;
        };
        match paths.ensure_vault_file(self.vault_root(), name, starter) {
            Ok(path) => cx.open_url(&file_url(&path)),
            Err(error) => {
                tracing::warn!(%error, name, "could not create a settings file");
                self.show_notice(Notice::danger(format!("Could not create {name}.")), cx);
            }
        }
        cx.notify();
    }

    /// The version, as a notice.
    pub(super) fn show_about(&mut self, cx: &mut Context<Self>) {
        self.show_notice(
            Notice::info(format!(
                "ksic {} - local-first notes, tasks and calendar.",
                app_core::VERSION
            )),
            cx,
        );
        cx.notify();
    }
}

/// A new `settings.json`: every setting commented out, so opening it never changes behaviour.
pub(super) const SETTINGS_STARTER: &str = "{\n  // \"theme\": \"dark\",            // or \"light\"\n  // \"inbox\": \"Inbox.md\",         // where Capture puts tasks\n  // \"daily_folder\": \"Daily\",    // daily notes\n  // \"repos_root\": \"~/code\",      // repositories offered when linking a project\n  // \"editor_font_size\": 14,      // editor text size in px (8-32)\n}\n";

/// A new `keymap.json`: the rebindable actions with their built-in keys left to the app.
pub(super) fn keymap_starter() -> String {
    let mut text = String::from(
        "{\n  // Rebind an action by uncommenting its line and choosing a key,\n  // for example \"palette::OpenNotes\": \"ctrl-k\".\n  // Rebindable actions:\n",
    );
    for action in CONFIGURABLE_ACTIONS {
        text.push_str(&format!("  //   {action}\n"));
    }
    text.push_str("}\n");
    text
}

/// The one control that reveals the menu strip: a bar-high cell flush with
/// the rail's icon column, carrying the three-line icon and closing into an X.
fn top_menu_trigger(open: bool, cx: &mut Context<Shell>) -> AnyElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let hover = theme.list_hover;
    let active = theme.list_active;
    div()
        .id("menu-bar-toggle")
        .role(Role::Button)
        .test_support()
        .aria_label(if open { "Close menu" } else { "Main menu" })
        .aria_expanded(open)
        .flex()
        .items_center()
        .justify_center()
        .h_full()
        .w(rems(MENU_TRIGGER_REMS))
        .cursor_pointer()
        .text_color(foreground)
        .when(open, move |cell| cell.bg(active))
        .when(!open, move |cell| cell.hover(move |cell| cell.bg(hover)))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(cx.listener(|this, _, _, cx| this.toggle_menu_bar(cx)))
        .child(if open {
            Icon::new(IconName::Close)
                .size(rems(scale::ICON))
                .with_animation("menu-bar-close", enter(), |icon, delta| icon.opacity(delta))
                .into_any_element()
        } else {
            Icon::new(IconName::Menu)
                .size(rems(scale::ICON))
                .into_any_element()
        })
        .into_any_element()
}

/// One label of the top bar's menu strip: full bar height, the same leading
/// inset as every neighbour and no divider between them.
fn top_menu_button(
    id: &'static str,
    label: &'static str,
    width: f32,
    open: bool,
    cx: &mut Context<Shell>,
    on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let hover = theme.list_hover;
    let active = theme.list_active;
    div()
        .id(id)
        .role(Role::Button)
        .test_support()
        .aria_label(label)
        .aria_expanded(open)
        .flex()
        .items_center()
        .h_full()
        .w(rems(width))
        .px_3()
        .cursor_pointer()
        .text_sm()
        .text_color(foreground)
        .when(open, move |cell| cell.bg(active))
        .when(!open, move |cell| cell.hover(move |cell| cell.bg(hover)))
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(cx.listener(move |this, _, window, cx| {
            on_click(this, window, cx);
        }))
        .child(label)
        .into_any_element()
}

impl Shell {
    /// One menu row. Enabled rows also register their action under the next
    /// keyboard index, so Enter runs the highlighted row like a click.
    fn menu_item(
        &self,
        id: &'static str,
        label: &'static str,
        enabled: bool,
        checked: bool,
        cx: &mut Context<Shell>,
        on_click: impl Fn(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
    ) -> AnyElement {
        let foreground = cx.theme().popover_foreground;
        let muted = cx.theme().muted_foreground;
        // The panel sits on `popover`, one step above `list_hover` on the gray ramp;
        // a row highlight takes the active fill, like the kit's own menus.
        let hover = cx.theme().list_active;
        let action: MenuAction = Rc::new(on_click);
        let highlighted = enabled && {
            let mut actions = self.menu_actions.borrow_mut();
            actions.push(action.clone());
            self.menu_cursor == Some(actions.len() - 1)
        };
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
            // The same 24px row as the kit's popup menus and the pane lists.
            .h(rems(scale::ROW))
            .px_3()
            .when(highlighted, move |row| row.bg(hover))
            .when(enabled, |row| {
                row.cursor_pointer()
                    .hover(move |row| row.bg(hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        action(this, window, cx);
                        this.open_menu = None;
                        this.menu_bar_open = false;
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
                            .w(rems(scale::ICON_SM))
                            .flex()
                            .justify_center()
                            .text_color(foreground)
                            .when(checked, |slot| {
                                slot.child(Icon::new(IconName::Check).size(rems(scale::ICON_SM)))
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

    /// Keys while a menu is open: up/down move the row highlight (wrapping),
    /// left/right switch menu, Enter runs the row, Escape or F10 closes.
    pub(super) fn menu_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.open_menu else { return };
        let rows = self.menu_actions.borrow().len();
        let cursor = self.menu_cursor;
        match key {
            "escape" | "f10" => self.open_menu = None,
            "down" if rows > 0 => self.menu_cursor = Some(cursor.map_or(0, |c| (c + 1) % rows)),
            "up" if rows > 0 => {
                self.menu_cursor = Some(cursor.map_or(rows - 1, |c| (c + rows - 1) % rows));
            }
            "left" | "right" => {
                let order = [
                    TopMenu::File,
                    TopMenu::View,
                    TopMenu::Settings,
                    TopMenu::Help,
                ];
                let at = order.iter().position(|m| *m == menu).unwrap_or(0);
                let next = if key == "right" {
                    at + 1
                } else {
                    at + order.len() - 1
                };
                self.open_menu = Some(order[next % order.len()]);
                self.menu_cursor = Some(0);
            }
            "enter" => {
                let action = cursor.and_then(|c| self.menu_actions.borrow().get(c).cloned());
                let Some(action) = action else { return };
                action(self, window, cx);
                self.open_menu = None;
                self.menu_bar_open = false;
            }
            _ => return,
        }
        cx.notify();
    }

    /// F10 from anywhere: reveal the strip and open File with the first row lit.
    pub(super) fn open_menu_by_key(&mut self, cx: &mut Context<Self>) {
        self.menu_bar_open = true;
        self.open_menu = Some(TopMenu::File);
        self.menu_cursor = Some(0);
        cx.notify();
    }
}

pub(super) fn top_menu_separator(cx: &mut Context<Shell>) -> AnyElement {
    // Full bleed like every other seam; a 1px device line, not a rem that
    // thickens with zoom.
    div()
        .h(px(scale::HAIRLINE_PX))
        .my_1()
        .bg(cx.theme().border)
        .into_any_element()
}
