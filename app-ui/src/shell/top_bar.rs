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
            .child(
                Button::new("menu-file")
                    .label("File")
                    .ghost()
                    .small()
                    .compact()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::File, cx))),
            )
            .child(
                Button::new("menu-view")
                    .label("View")
                    .ghost()
                    .small()
                    .compact()
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::View, cx))),
            )
            .child(
                Button::new("menu-settings")
                    .label("Settings")
                    .ghost()
                    .small()
                    .compact()
                    .on_click(
                        cx.listener(|this, _, _, cx| this.toggle_menu(TopMenu::Settings, cx)),
                    ),
            )
            .child(div().flex_1())
            .when_some(self.vault.as_ref(), |bar, vault| {
                bar.child(
                    div()
                        .id("vault-name")
                        .test_support()
                        .aria_label(vault.name.clone())
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .text_color(muted)
                        .child(vault.name.clone()),
                )
            })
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
        let mut rows: Vec<AnyElement> = Vec::new();

        match menu {
            TopMenu::File => {
                let has_vault = self.vault.is_some();
                let has_note = self.active_tab().is_some();
                rows.push(top_menu_item(
                    "menu-file-new-note",
                    "New note",
                    has_vault,
                    false,
                    cx,
                    |this, window, cx| this.new_note_prompt(&NewNote, window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-file-save",
                    "Save",
                    has_note,
                    false,
                    cx,
                    |this, window, cx| this.save_note(&SaveNote, window, cx),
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
            }
            TopMenu::View => {
                let has_vault = self.vault.is_some();
                let has_note = self.active_tab().is_some();
                let notes = self.pane == SidebarPane::Notes && self.calendar.is_none();
                let tasks = self.pane == SidebarPane::Tasks && self.calendar.is_none();
                let agenda = self.pane == SidebarPane::Agenda && self.calendar.is_none();
                let projects = self.pane == SidebarPane::Projects && self.calendar.is_none();
                let preview = self.active_tab().is_some_and(|tab| tab.preview);
                let calendar = self.calendar.is_some();
                let can_zoom_in = self.zoom < 2.0;
                let can_zoom_out = self.zoom > 0.5;
                let can_reset_zoom = self.zoom != 1.0;
                rows.push(top_menu_item(
                    "menu-view-notes",
                    "Notes",
                    true,
                    notes,
                    cx,
                    |this, window, cx| this.show_notes(window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-tasks",
                    "Tasks",
                    true,
                    tasks,
                    cx,
                    |this, window, cx| this.show_tasks(window, cx),
                ));
                rows.push(top_menu_item(
                    "menu-view-agenda",
                    "Agenda",
                    true,
                    agenda,
                    cx,
                    |this, window, cx| this.show_agenda(window, cx),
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
                rows.push(top_menu_item(
                    "menu-view-calendar",
                    "Calendar",
                    has_vault,
                    calendar,
                    cx,
                    |this, window, cx| this.toggle_calendar(&ToggleCalendar, window, cx),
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
            }
            TopMenu::Settings => {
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

                let enabled = folder.is_some();
                rows.push(top_menu_item(
                    "menu-settings-folder",
                    "Open config folder",
                    enabled,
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
            }
        }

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
            .border_1()
            .border_color(border)
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.open_menu = None;
                cx.notify();
            }))
            .children(rows)
            .into_any_element()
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
