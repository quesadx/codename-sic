//! Colour themes: switching, the picker with live preview, and the guide to making one.
//!
//! The picker is the command palette in `Themes` mode. Moving the highlight applies the
//! theme under it at once; Enter keeps it and saves it to settings; Escape (or any other
//! way out) puts the saved theme back. The editors' own palette follows a moment after
//! the chrome while the highlight is moving, so holding an arrow key stays smooth.

use super::dialogs::dialog_footer;
use super::*;
use crate::theme::scheme::{self, Rgb, Scheme, role};
use crate::theme::{self, user};
use gpui_kit::base::Disableable as _;
use gpui_kit::component::command::CommandGroup;

type Choice = app_runtime::Theme;

/// What a theme change is for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ThemeApply {
    /// The picker's highlight moved: show it, change nothing else.
    Preview,
    /// Put the saved theme back after a preview.
    Restore,
    /// Keep it: show it and write it to settings.json.
    Save,
}

/// How long the editors wait for the highlight to settle before they take the new palette.
const EDITOR_SETTLE: Duration = Duration::from_millis(60);

/// One row of the picker.
#[derive(Clone)]
pub(super) struct ThemeRow {
    choice: Choice,
    name: SharedString,
    /// Page, text, red, green, blue and magenta, as the scheme authored them.
    swatch: [Rgb; 6],
    dark: bool,
    /// A user's own scheme travels with its row; a bundled one is found by id.
    scheme: Option<Scheme>,
}

impl ThemeRow {
    fn of(scheme: &Scheme, keep: bool) -> Self {
        Self {
            choice: Choice::Named(scheme.id.clone()),
            name: scheme.name.clone().into(),
            swatch: swatch(scheme),
            dark: scheme.dark(),
            scheme: keep.then(|| scheme.clone()),
        }
    }

    fn builtin(dark: bool) -> Self {
        let mut row = Self::of(&theme::builtin_scheme(dark), false);
        row.choice = if dark { Choice::Dark } else { Choice::Light };
        row.name = if dark { "ksic dark" } else { "ksic light" }.into();
        row
    }
}

/// A scheme's page, text, red, green, blue and magenta: what a row shows of it.
pub(super) fn swatch(scheme: &Scheme) -> [Rgb; 6] {
    let c = &scheme.colors;
    [
        c[role::BACKGROUND],
        c[role::TEXT],
        c[role::RED],
        c[role::GREEN],
        c[role::BLUE],
        c[role::MAGENTA],
    ]
}

/// The picker's rows, in the groups the palette lists them in.
pub(super) struct ThemePicker {
    groups: Vec<(&'static str, Vec<ThemeRow>)>,
    /// One sentence for each theme file that could not be used.
    problems: Vec<String>,
    /// What to put back when the picker closes without a choice; taken when one is made.
    restore: Option<(Choice, Option<Scheme>)>,
    /// The theme in force before the picker opened: the row that carries the check.
    saved: Choice,
    /// The row now on screen, so the highlight landing on it again changes nothing.
    shown: Option<IndexPath>,
    /// Bumped by each preview; an editor restyle that finds a newer one gives way.
    settle: u64,
}

impl ThemePicker {
    pub(super) fn index_of(&self, choice: &Choice) -> Option<IndexPath> {
        self.groups
            .iter()
            .enumerate()
            .find_map(|(section, (_, rows))| {
                let row = rows.iter().position(|row| &row.choice == choice)?;
                Some(IndexPath::new(row).section(section))
            })
    }

    fn row(&self, index: IndexPath) -> Option<&ThemeRow> {
        self.groups.get(index.section)?.1.get(index.row)
    }
}

impl Shell {
    fn theme_dirs(&self) -> Vec<PathBuf> {
        self.app_paths
            .as_ref()
            .map(|paths| paths.theme_dirs(self.vault_root()))
            .unwrap_or_default()
    }

    /// Flip between ksic's own dark and light, from the View menu or the palette.
    pub(super) fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        let next = if cx.theme().is_dark() {
            Choice::Light
        } else {
            Choice::Dark
        };
        self.set_theme(&next, None, ThemeApply::Save, cx);
    }

    /// Show `choice` (with `scheme` when it is a user's file) in every window.
    pub(super) fn set_theme(
        &mut self,
        choice: &Choice,
        scheme: Option<&Scheme>,
        apply: ThemeApply,
        cx: &mut Context<Self>,
    ) {
        let applied = theme::apply(cx, choice, scheme);
        // A mode change reloads the registered theme, so restore the zoomed sizes.
        let zoom = self.zoom;
        let editor_font = self.editor_font_size;
        gpui_kit::component::Theme::update(cx, |theme| {
            theme.font_size = px(BASE_FONT_SIZE * zoom);
            theme.mono_font_size = px(editor_font as f32 * zoom);
        });
        if apply == ThemeApply::Preview {
            self.settle_editors(cx);
        } else {
            self.restyle_editors(cx);
            // Zorite keeps its palette per editor, so every window's Live tabs take it.
            let me = cx.entity_id();
            let others: Vec<_> = cx
                .try_global::<ShellWindows>()
                .map(|windows| {
                    windows
                        .live
                        .borrow()
                        .iter()
                        .filter_map(|(_, shell)| shell.upgrade())
                        .filter(|shell| shell.entity_id() != me)
                        .collect()
                })
                .unwrap_or_default();
            for shell in others {
                shell.update(cx, |shell, cx| {
                    shell.restyle_editors(cx);
                    cx.notify();
                });
            }
        }
        if apply == ThemeApply::Save
            && let Some(Err(error)) = self
                .app_paths
                .as_ref()
                .map(|paths| paths.save_theme(self.vault_root(), &applied))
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

    /// Hand every open Live editor the active theme's Markdown palette, and retypeset math.
    pub(super) fn restyle_editors(&mut self, cx: &mut Context<Self>) {
        self.refresh_math_look(cx);
        let style = theme::syntax_style(cx);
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
    }

    /// Restyle the editors once the highlight has stopped moving for a moment.
    fn settle_editors(&mut self, cx: &mut Context<Self>) {
        let Some(picker) = self.palette.as_mut().and_then(|p| p.themes.as_mut()) else {
            return;
        };
        picker.settle += 1;
        let settle = picker.settle;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(EDITOR_SETTLE).await;
            let _ = this.update(cx, |shell, cx| {
                let current = shell
                    .palette
                    .as_ref()
                    .and_then(|p| p.themes.as_ref())
                    .is_some_and(|picker| picker.settle == settle);
                if current {
                    shell.restyle_editors(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn theme_picker(&self, cx: &App) -> ThemePicker {
        let loaded = user::load(&self.theme_dirs());
        let mut dark = Vec::new();
        let mut light = Vec::new();
        for scheme in scheme::bundled() {
            // A user's file with a bundled scheme's id stands in for it.
            if loaded.schemes.iter().any(|mine| mine.id == scheme.id) {
                continue;
            }
            let row = ThemeRow::of(&scheme, false);
            if row.dark { &mut dark } else { &mut light }.push(row);
        }
        for rows in [&mut dark, &mut light] {
            rows.sort_by_cached_key(|row| row.name.to_lowercase());
        }
        let mine: Vec<_> = loaded
            .schemes
            .iter()
            .map(|scheme| ThemeRow::of(scheme, true))
            .collect();
        let saved = theme::active(cx);
        let scheme = mine
            .iter()
            .find(|row| row.choice == saved)
            .and_then(|row| row.scheme.clone());
        let groups = [
            (
                "Built in",
                vec![ThemeRow::builtin(true), ThemeRow::builtin(false)],
            ),
            ("Your themes", mine),
            ("Dark", dark),
            ("Light", light),
        ]
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .collect();
        ThemePicker {
            groups,
            problems: loaded.problems,
            restore: Some((saved.clone(), scheme)),
            saved,
            shown: None,
            settle: 0,
        }
    }

    /// `Choose theme`: the palette over every theme, highlighting the one in force.
    pub(super) fn open_theme_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut picker = self.theme_picker(cx);
        let at = picker.index_of(&picker.saved);
        picker.shown = at;
        self.open_palette(PaletteMode::Themes, window, cx);
        let Some(palette) = self.palette.as_mut() else {
            return;
        };
        let state = palette.state.clone();
        palette.themes = Some(picker);
        let Some(at) = at else {
            return;
        };
        // The component lists the rows when it first draws, so the highlight can only
        // move to the saved theme after that; it never fires a preview of itself.
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..30 {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                let placed = this.update_in(cx, |_, window, cx| {
                    state.update(cx, |state, cx| {
                        if state.matched_count() == 0 {
                            return false;
                        }
                        state.set_selected_index(Some(at), window, cx);
                        true
                    })
                });
                if placed.unwrap_or(true) {
                    break;
                }
            }
        })
        .detach();
    }

    fn theme_row(&self, index: IndexPath) -> Option<ThemeRow> {
        self.palette.as_ref()?.themes.as_ref()?.row(index).cloned()
    }

    /// The highlight moved onto a row: show that theme.
    pub(super) fn preview_theme(&mut self, index: IndexPath, cx: &mut Context<Self>) {
        let Some(row) = self.theme_row(index) else {
            return;
        };
        let Some(picker) = self.palette.as_mut().and_then(|p| p.themes.as_mut()) else {
            return;
        };
        if picker.shown == Some(index) {
            return;
        }
        picker.shown = Some(index);
        self.set_theme(&row.choice, row.scheme.as_ref(), ThemeApply::Preview, cx);
    }

    /// Enter on a row: keep that theme and save it.
    pub(super) fn confirm_theme(
        &mut self,
        index: IndexPath,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.theme_row(index) else {
            return;
        };
        if let Some(picker) = self.palette.as_mut().and_then(|p| p.themes.as_mut()) {
            picker.restore = None;
        }
        self.close_palette(window, cx);
        self.set_theme(&row.choice, row.scheme.as_ref(), ThemeApply::Save, cx);
    }

    /// The picker closed without a choice: put the saved theme back.
    pub(super) fn restore_theme_after_preview(
        &mut self,
        picker: Option<ThemePicker>,
        cx: &mut Context<Self>,
    ) {
        if let Some((choice, scheme)) = picker.and_then(|picker| picker.restore) {
            self.set_theme(&choice, scheme.as_ref(), ThemeApply::Restore, cx);
        }
    }

    /// The palette listing for `Themes` mode.
    pub(super) fn theme_command(
        &self,
        state: &Entity<CommandState>,
        cx: &mut Context<Self>,
    ) -> Command {
        let weak = cx.entity().downgrade();
        let mut command = Command::new(state)
            .placeholder("Choose a theme")
            .empty(|_, _, cx| {
                div()
                    .id("theme-empty")
                    .role(Role::Status)
                    .test_support()
                    .aria_label("No themes match.")
                    .py_6()
                    .w_full()
                    .text_center()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child("No themes match.")
            })
            .on_select(move |index, _, cx| {
                let _ = weak.update(cx, |shell, cx| shell.preview_theme(index, cx));
            });
        let Some(picker) = self.palette.as_ref().and_then(|p| p.themes.as_ref()) else {
            return command;
        };
        for (heading, rows) in &picker.groups {
            command = command.group(
                CommandGroup::new().label(*heading).items(
                    rows.iter()
                        .map(|row| theme_item(row, row.choice == picker.saved)),
                ),
            );
        }
        command
    }

    /// The picker's footer: why a theme file was left out.
    pub(super) fn theme_problems(&self) -> Option<Notice> {
        let problems = &self.palette.as_ref()?.themes.as_ref()?.problems;
        let first = problems.first()?;
        Some(Notice::danger(match problems.len() - 1 {
            0 => format!("Skipped {first}"),
            more => format!("Skipped {first} (+{more} more)"),
        }))
    }

    /// Help > Create a theme: how a theme file works, with the two things that start one.
    pub(super) fn open_theme_guide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let width = window.rem_size() * scale::DIALOG;
        let top = rems(scale::PANEL_TOP).to_pixels(window.rem_size());
        let shell = cx.entity().downgrade();
        let can_write = self.app_paths.is_some();
        window.open_dialog(cx, move |dialog, _, cx| {
            let theme = cx.theme();
            // Read each frame, so a theme chosen behind the dialog repaints it.
            let (foreground, muted, border, popover) = (
                theme.foreground,
                theme.muted_foreground,
                theme.border,
                theme.popover,
            );
            let start = shell.clone();
            let folder = shell.clone();
            let confirm = shell.clone();
            let line = |text: &'static str| {
                div()
                    .id(text)
                    .test_support()
                    .aria_label(text)
                    .line_height(relative(1.45))
                    .child(text)
            };
            let roles = [
                ("base00", "the page"),
                ("base01", "strips and sidebar"),
                ("base02", "selected text"),
                ("base03", "quiet text"),
                ("base05", "text"),
                ("base08", "red: errors, roses"),
                ("base0A", "yellow: sunflowers"),
                ("base0B", "green: leaves"),
                ("base0C", "cyan: notes and info"),
                ("base0D", "blue: accent, links"),
                ("base0E", "magenta: lilies"),
            ];
            let role_row = |(key, what): (&'static str, &'static str)| {
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .h(rems(scale::ROW))
                    .px_2()
                    .text_xs()
                    .child(
                        div()
                            .w(rems(scale::X10))
                            .flex_none()
                            .text_color(foreground)
                            .child(key),
                    )
                    .child(div().min_w_0().truncate().text_color(muted).child(what))
            };
            let (left, right) = roles.split_at(6);
            let table = div()
                .id("theme-guide-roles")
                .test_support()
                .aria_label("Colour roles")
                .border_1()
                .border_color(border)
                .flex()
                .child(div().flex_1().min_w_0().children(left.iter().copied().map(role_row)))
                .child(super::format::divider(cx))
                .child(div().flex_1().min_w_0().children(right.iter().copied().map(role_row)));
            dialog
                .w(width)
                .margin_top(top)
                .bg(popover)
                .entrance(DialogEntrance::None)
                .title("Create a theme")
                .close_button(false)
                .on_ok(move |_, _, cx| {
                    if can_write {
                        let _ = confirm.update(cx, |shell, cx| shell.start_theme_file(cx));
                    }
                    true
                })
                .child(
                    div()
                        .id("theme-guide")
                        .test_support()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .text_sm()
                        .text_color(foreground)
                        .child(line("A theme is a short text file in the base16 format: sixteen colours, one per line. Any base16 scheme works as it is."))
                        .child(line("1. Press Start from this theme. ksic copies the theme in use into your themes folder and opens the copy."))
                        .child(line("2. Change the colours and save. ksic reads these keys, in #rrggbb:"))
                        .child(table)
                        .child(line("3. Open Choose theme. Your file is listed under Your themes: move through the list to preview it, Enter to keep it."))
                        .child(
                            div()
                                .id("theme-guide-note")
                                .test_support()
                                .aria_label("ksic adjusts text that would be hard to read. A themes folder inside a vault's .ksic folder is shared with the vault.")
                                .text_xs()
                                .line_height(relative(1.45))
                                .text_color(muted)
                                .child("ksic nudges text colours that would be hard to read on your page. Files in a vault's .ksic/themes folder travel with the vault."),
                        ),
                )
                .footer(dialog_footer(
                    None,
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("theme-guide-folder")
                                .label("Open themes folder")
                                .ghost()
                                .disabled(!can_write)
                                .on_click(move |_, _, cx| {
                                    let _ = folder.update(cx, |shell, cx| shell.open_themes_folder(cx));
                                }),
                        )
                        .child(
                            Button::new("theme-guide-close")
                                .label("Close")
                                .ghost()
                                .on_click(|_, window, cx| window.close_dialog(cx)),
                        ),
                    Some(format::raised(
                        Button::new("theme-guide-start")
                            .label("Start from this theme")
                            .primary()
                            .disabled(!can_write)
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                let _ = start.update(cx, |shell, cx| shell.start_theme_file(cx));
                            }),
                        !can_write,
                        cx,
                    )),
                ))
        });
        cx.notify();
    }

    /// The scheme the active theme paints from, for a file that starts from it.
    fn active_scheme(&self, cx: &App) -> Scheme {
        match theme::active(cx) {
            Choice::Dark => theme::builtin_scheme(true),
            Choice::Light => theme::builtin_scheme(false),
            Choice::Named(id) => user::find(&self.theme_dirs(), &id)
                .or_else(|| scheme::find_bundled(&id))
                .unwrap_or_else(|| theme::builtin_scheme(true)),
        }
    }

    /// Write the active theme as a new file in the themes folder and open it to edit.
    pub(super) fn start_theme_file(&mut self, cx: &mut Context<Self>) {
        let Some(paths) = self.app_paths.as_ref() else {
            return;
        };
        let text = scheme::to_yaml(&self.active_scheme(cx), "My theme", "You");
        match paths.create_theme_file("my-theme", &text) {
            Ok(path) => {
                let name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("my-theme.yaml")
                    .to_owned();
                cx.open_url(&file_url(&path));
                self.show_notice(
                    Notice::info(format!("Created {name} in your themes folder.")),
                    cx,
                );
            }
            Err(error) => {
                tracing::warn!(%error, "could not create a theme file");
                self.show_notice(Notice::danger("Could not create the theme file."), cx);
            }
        }
        cx.notify();
    }

    /// Open the themes folder in the system's file manager, making it first.
    pub(super) fn open_themes_folder(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self
            .app_paths
            .as_ref()
            .map(|paths| paths.config_dir().join("themes"))
        else {
            return;
        };
        match app_core::fs::create_dir_all(&dir) {
            Ok(()) => cx.open_url(&file_url(&dir)),
            Err(error) => {
                tracing::warn!(%error, "could not create the themes folder");
                self.show_notice(Notice::danger("Could not create the themes folder."), cx);
            }
        }
        cx.notify();
    }
}

/// A row's swatch strip: the scheme's page, text and four hues, flat squares in a hairline.
pub(super) fn swatch_strip(swatch: [Rgb; 6], border: Hsla) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .border_1()
        .border_color(border)
        .children(swatch.map(|color| div().size(rems(scale::X3)).bg(swatch_color(color))))
}

fn swatch_color(color: Rgb) -> Hsla {
    gpui_kit::rgb((u32::from(color[0]) << 16) | (u32::from(color[1]) << 8) | u32::from(color[2]))
        .into()
}

fn theme_item(row: &ThemeRow, saved: bool) -> CommandItem {
    let name = row.name.clone();
    let swatch = row.swatch;
    let id = format!("theme-row-{}", row.choice.as_str());
    let label = format!(
        "{name}, {}{}",
        if row.dark { "dark" } else { "light" },
        if saved { ", current" } else { "" }
    );
    CommandItem::new()
        .label(row.name.clone())
        // "dark" and "light" find a whole group; the id finds a file by its name.
        .keywords([
            row.choice.as_str().to_owned(),
            if row.dark { "dark" } else { "light" }.to_owned(),
        ])
        .child(move |_, cx| {
            let theme = cx.theme();
            div()
                .id(id.clone())
                .test_support()
                .aria_label(label.clone())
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
                        .text_color(theme.foreground)
                        .child(name.clone()),
                )
                .child(swatch_strip(swatch, theme.border))
                .child(
                    div()
                        .flex_none()
                        .w(rems(scale::ICON))
                        .text_color(theme.muted_foreground)
                        .when(saved, |slot| {
                            slot.child(Icon::new(IconName::Check).size(rems(scale::ICON)))
                        }),
                )
                .into_any_element()
        })
}
