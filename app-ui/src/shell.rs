//! The application shell: sidebar, note list, content pane and status bar.
//!
//! The vault is read on this thread, from the filesystem, at startup and on the
//! palette's reload command; no index is involved. Note bodies arrive with M2-004.

use std::path::{Path, PathBuf};

use app_core::vault::Vault;
use gpui_kit::component::command::{Command, CommandItem, CommandState};
use gpui_kit::component::{ActiveTheme, IndexPath, status_bar::StatusBar};
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, Entity, FocusHandle, Hsla, IntoElement, KeyBinding,
    KeyDownEvent, ParentElement, Render, Role, Styled, TestSupportExt, Window, div, prelude::*, px,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

gpui_kit::actions!(palette, [DismissPalette, OpenCommands, OpenNotes]);

/// Fixed command mode until M2-008 makes commands user-configurable.
const COMMANDS: [&str; 3] = ["Reload notes", "Switch to note mode", "Quit"];

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-p", OpenNotes, None),
        KeyBinding::new("ctrl-shift-p", OpenCommands, None),
        // gpui-component clears a palette query before cancelling. Binding the
        // same context later makes Escape close our overlay on the first press.
        KeyBinding::new("escape", DismissPalette, Some("Command")),
    ]);
}

pub struct Shell {
    focus: FocusHandle,
    vault: Option<VaultView>,
    error: Option<String>,
    palette: Option<Palette>,
}

struct VaultView {
    root: PathBuf,
    name: String,
    notes: Vec<String>,
    selected: Option<usize>,
}

struct Palette {
    state: Entity<CommandState>,
    mode: PaletteMode,
    /// Note paths in the order the component shows them.
    ranked: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PaletteMode {
    Notes,
    Commands,
}

impl Shell {
    pub fn new(vault: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);

        let (vault, error) = match vault.map(|path| open_vault(&path)) {
            None => (None, None),
            Some(Ok((root, name, notes))) => {
                let selected = (!notes.is_empty()).then_some(0);
                (
                    Some(VaultView {
                        root,
                        name,
                        notes,
                        selected,
                    }),
                    None,
                )
            }
            Some(Err(error)) => (None, Some(error)),
        };
        Self {
            focus,
            vault,
            error,
            palette: None,
        }
    }

    fn open_palette(&mut self, mode: PaletteMode, window: &mut Window, cx: &mut Context<Self>) {
        let ranked = match (mode, &self.vault) {
            (PaletteMode::Notes, Some(vault)) => vault.notes.clone(),
            _ => Vec::new(),
        };
        let state = cx.new(|cx| CommandState::new(window, cx));
        state.update(cx, |state, cx| state.focus(window, cx));
        self.palette = Some(Palette {
            state,
            mode,
            ranked,
        });
        cx.notify();
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn dismiss_palette(&mut self, _: &DismissPalette, window: &mut Window, cx: &mut Context<Self>) {
        self.close_palette(window, cx);
    }

    fn rank_notes(&mut self, query: &str, cx: &mut Context<Self>) {
        let Some(vault) = &self.vault else {
            return;
        };
        let ranked = rank_paths(&vault.notes, query);
        if let Some(palette) = &mut self.palette {
            palette.ranked = ranked;
        }
        cx.notify();
    }

    fn confirm_palette(&mut self, index: IndexPath, window: &mut Window, cx: &mut Context<Self>) {
        let Some(palette) = &self.palette else {
            return;
        };
        let mode = palette.mode;
        let path = palette.ranked.get(index.row).cloned();
        match mode {
            PaletteMode::Notes => {
                if let Some(path) = path
                    && let Some(vault) = &mut self.vault
                {
                    vault.selected = vault.notes.iter().position(|note| note == &path);
                }
                self.close_palette(window, cx);
            }
            PaletteMode::Commands => match index.row {
                0 => {
                    self.close_palette(window, cx);
                    self.reload(cx);
                }
                1 => self.open_palette(PaletteMode::Notes, window, cx),
                _ => {
                    self.close_palette(window, cx);
                    cx.quit();
                }
            },
        }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.vault.as_ref().map(|vault| vault.root.clone()) else {
            return;
        };
        match open_vault(&root) {
            Ok((root, name, notes)) => {
                let selected_path = self.vault.as_ref().and_then(|vault| {
                    vault
                        .selected
                        .and_then(|selected| vault.notes.get(selected).cloned())
                });
                let selected = selected_path
                    .and_then(|path| notes.iter().position(|note| note == &path))
                    .or((!notes.is_empty()).then_some(0));
                self.vault = Some(VaultView {
                    root,
                    name,
                    notes,
                    selected,
                });
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        cx.notify();
    }

    fn move_selection(&mut self, key: &str) {
        let Some(vault) = &mut self.vault else {
            return;
        };
        let Some(last) = vault.notes.len().checked_sub(1) else {
            return;
        };
        let current = vault.selected.unwrap_or(0);
        let next = match key {
            "up" => current.saturating_sub(1),
            "down" => (current + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        vault.selected = Some(next);
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let foreground = theme.sidebar_foreground;
        let background = theme.sidebar;
        let border = theme.sidebar_border;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;

        let body = if let Some(error) = &self.error {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .id("sidebar-error")
                        .aria_label(error.clone())
                        .test_support()
                        .text_sm()
                        .text_color(danger)
                        .child(error.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Pass a vault folder as the first argument."),
                )
                .into_any_element()
        } else if let Some(vault) = &self.vault {
            if vault.notes.is_empty() {
                empty_state("No notes yet", muted).into_any_element()
            } else {
                let mut rows = Vec::with_capacity(vault.notes.len());
                for (index, path) in vault.notes.iter().enumerate() {
                    rows.push(note_row(index, path, vault.selected == Some(index), cx));
                }
                div()
                    .id("note-list")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            }
        } else {
            empty_state("No vault open", muted).into_any_element()
        };

        div()
            .id("sidebar")
            .test_support()
            .w(px(240.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_2()
            .border_r_1()
            .border_color(border)
            .bg(background)
            .p_4()
            .child(div().text_lg().text_color(foreground).child("sic"))
            .child(body)
    }

    fn content(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let (id, label) = if self.vault.is_some() {
            ("content-empty", "No note open")
        } else {
            ("content", "Open a vault to begin")
        };
        div()
            .id(id)
            .aria_label(label)
            .test_support()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.background)
            .text_color(theme.muted_foreground)
            .child(label)
    }

    fn palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(palette) = &self.palette else {
            return div().into_any_element();
        };
        let confirm = cx.entity().downgrade();
        let on_query = confirm.clone();
        let cancel = confirm.clone();

        let command = match palette.mode {
            PaletteMode::Notes => Command::new(&palette.state)
                .filterable(false)
                .placeholder("Go to a note")
                .items(
                    palette
                        .ranked
                        .iter()
                        .map(|path| CommandItem::new().label(path.clone())),
                )
                .on_query(move |query, _, cx| {
                    let query = query.to_owned();
                    let _ = on_query.update(cx, |shell, cx| shell.rank_notes(&query, cx));
                })
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
            PaletteMode::Commands => Command::new(&palette.state)
                .placeholder("Run a command")
                .items(
                    COMMANDS
                        .iter()
                        .map(|label| CommandItem::new().label(*label)),
                )
                .on_confirm(move |index, window, cx| {
                    let _ =
                        confirm.update(cx, |shell, cx| shell.confirm_palette(index, window, cx));
                })
                .on_cancel(move |window, cx| {
                    let _ = cancel.update(cx, |shell, cx| shell.close_palette(window, cx));
                }),
        };

        div()
            .id("palette")
            .test_support()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .pt(px(96.))
            .bg(gpui_kit::hsla(0., 0., 0., 0.35))
            .on_action(cx.listener(Self::dismiss_palette))
            .child(div().w(px(560.)).max_w_full().child(command))
            .into_any_element()
    }

    fn status_bar(&self) -> impl IntoElement {
        let left = match &self.vault {
            Some(vault) => format!("{} · {}", vault.name, note_count(vault.notes.len())),
            None => "No vault open".to_owned(),
        };
        let version = format!("sic {}", env!("CARGO_PKG_VERSION"));
        div()
            .id("status")
            .role(Role::Status)
            .aria_label(version.clone())
            .test_support()
            .child(
                StatusBar::new()
                    .left(
                        div()
                            .id("status-vault")
                            .aria_label(left.clone())
                            .test_support()
                            .child(left),
                    )
                    .right(version),
            )
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let background = cx.theme().background;
        let foreground = cx.theme().foreground;
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(background)
            .text_color(foreground)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                if this.palette.is_some() {
                    return;
                }
                this.move_selection(&event.keystroke.key);
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &OpenNotes, window, cx| {
                this.open_palette(PaletteMode::Notes, window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenCommands, window, cx| {
                this.open_palette(PaletteMode::Commands, window, cx)
            }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.sidebar(cx))
                    .child(self.content(cx)),
            )
            .child(self.status_bar())
            .child(self.palette(cx))
    }
}

fn open_vault(path: &Path) -> Result<(PathBuf, String, Vec<String>), String> {
    let vault = Vault::open(path).map_err(|error| error.to_string())?;
    let name = vault
        .root()
        .file_name()
        .and_then(|name| name.to_str())
        .map_or_else(|| vault.root().display().to_string(), str::to_owned);
    let notes = vault.list_notes().map_err(|error| error.to_string())?;
    Ok((vault.root().to_path_buf(), name, notes))
}

/// Fuzzy ranks vault-relative paths, best first; an empty query keeps vault order.
fn rank_paths(notes: &[String], query: &str) -> Vec<String> {
    let query = query.trim();
    if query.is_empty() {
        return notes.to_vec();
    }

    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT.match_paths());
    let mut buf = Vec::new();
    let mut scored: Vec<(u32, &String)> = notes
        .iter()
        .filter_map(|path| {
            let haystack = Utf32Str::new(path, &mut buf);
            pattern
                .score(haystack, &mut matcher)
                .map(|score| (score, path))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().map(|(_, path)| path.clone()).collect()
}

fn note_count(count: usize) -> String {
    if count == 1 {
        "1 note".to_owned()
    } else {
        format!("{count} notes")
    }
}

fn empty_state(label: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .id("sidebar-empty")
        .aria_label(label)
        .test_support()
        .text_sm()
        .text_color(color)
        .child(label)
}

fn note_row(
    index: usize,
    path: &str,
    selected: bool,
    cx: &mut Context<Shell>,
) -> impl IntoElement + 'static {
    let theme = cx.theme();
    let foreground = theme.sidebar_foreground;
    let selected_background = theme.list_active;
    let hover_background = theme.list_hover;
    div()
        .id(format!("note-{index}"))
        .role(Role::ListItem)
        .aria_selected(selected)
        .aria_label(path.to_owned())
        .test_support()
        .flex_shrink_0()
        .flex()
        .items_center()
        .h(px(24.))
        .px_2()
        .rounded(px(4.))
        .text_sm()
        .text_color(foreground)
        .when(selected, |row| row.bg(selected_background))
        .hover(|row| row.bg(hover_background))
        .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            if let Some(vault) = &mut this.vault {
                vault.selected = Some(index);
            }
            cx.notify();
        }))
        .child(path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    use gpui_kit::component::{Theme, ThemeMode};
    use gpui_kit::test::{TestQueryExt, TestWindowExt};
    use gpui_kit::{
        AnyWindowHandle, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowOptions, size,
    };
    use tempfile::TempDir;

    fn open_shell(
        vault: Option<PathBuf>,
        cx: &mut TestAppContext,
    ) -> (AnyWindowHandle, Entity<Shell>) {
        cx.update(gpui_kit::init);
        cx.update(crate::shell::init);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(800.), px(600.)),
            })),
            ..Default::default()
        };
        cx.update(|cx| {
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Shell::new(vault, window, cx))
            })
            .expect("open test window")
        })
    }

    fn write(path: &Path, contents: &str) {
        fs::create_dir_all(path.parent().expect("fixture parent")).expect("fixture dir");
        fs::write(path, contents).expect("fixture file");
    }

    fn fixture_vault() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("zeta.md"), "zeta");
        write(&temp.path().join("alpha.md"), "alpha");
        write(&temp.path().join("folder/beta.md"), "beta");
        temp
    }

    #[gpui_kit::test]
    fn theme_is_dark_with_the_single_accent(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::theme::init(cx);

            let theme = Theme::global(cx);
            assert_eq!(theme.mode, ThemeMode::Dark);
            assert_eq!(
                theme.colors.accent,
                gpui_kit::rgb(crate::theme::ACCENT).into()
            );
            assert_eq!(theme.colors.primary, theme.colors.accent);
        });
    }

    #[gpui_kit::test]
    fn shell_renders_its_regions_and_empty_state(cx: &mut TestAppContext) {
        let (handle, _) = open_shell(None, cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("sidebar-empty").label(), Some("No vault open"));
            assert_eq!(
                window.find("content").label(),
                Some("Open a vault to begin")
            );
            let version = format!("sic {}", env!("CARGO_PKG_VERSION"));
            assert_eq!(window.find("status").label(), Some(version.as_str()));
            assert!(window.find("sidebar").bounds().size.width > px(0.));
        })
        .expect("render shell");
    }

    #[gpui_kit::test]
    fn lists_a_temp_vault_sorted(cx: &mut TestAppContext) {
        let temp = fixture_vault();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            let labels: Vec<String> = (0..3)
                .map(|index| {
                    window
                        .find(format!("note-{index}"))
                        .label()
                        .expect("note row label")
                        .to_owned()
                })
                .collect();
            assert_eq!(labels, ["alpha.md", "folder/beta.md", "zeta.md"]);
            assert_eq!(window.find("note-0").selected(), Some(true));

            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("3 notes"), "status was {status:?}");
            let name = temp.path().file_name().expect("vault name");
            assert!(
                status.contains(name.to_str().expect("utf-8 vault name")),
                "status was {status:?}"
            );
        })
        .expect("render vault list");
    }

    #[gpui_kit::test]
    fn selection_moves_with_keys_and_clicks(cx: &mut TestAppContext) {
        let temp = fixture_vault();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            window.press("down", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));
            assert_eq!(window.find("note-0").selected(), Some(false));

            window.press("end", cx);
            assert_eq!(window.find("note-2").selected(), Some(true));

            window.press("down", cx);
            assert_eq!(window.find("note-2").selected(), Some(true));

            window.press("home", cx);
            assert_eq!(window.find("note-0").selected(), Some(true));

            window.press("up", cx);
            assert_eq!(window.find("note-0").selected(), Some(true));

            window.click("note-1", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));
        })
        .expect("move selection");
    }

    #[gpui_kit::test]
    fn empty_vault_has_no_selection(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("empty vault");
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            assert_eq!(window.find("sidebar-empty").label(), Some("No notes yet"));
            assert!(window.try_find("note-0").is_none());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("0 notes"), "status was {status:?}");
        })
        .expect("render empty vault");
    }

    #[gpui_kit::test]
    fn missing_vault_shows_an_error_and_stays_usable(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("temp dir");
        let missing = temp.path().join("missing");
        let (handle, _) = open_shell(Some(missing), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);

            let error = window.find("sidebar-error");
            let error = error.label().expect("error label");
            assert!(
                error.contains("vault does not exist"),
                "error was {error:?}"
            );
            assert_eq!(window.find("status-vault").label(), Some("No vault open"));
            assert_eq!(
                window.find("content").label(),
                Some("Open a vault to begin")
            );
            window.press("down", cx);
        })
        .expect("render missing vault");
    }

    fn palette_fixture() -> TempDir {
        let temp = tempfile::tempdir().expect("temp vault");
        write(&temp.path().join("Home.md"), "home");
        write(&temp.path().join("ahme.md"), "also matches");
        write(&temp.path().join("zeta.md"), "zeta");
        temp
    }

    fn command_rows(window: &Window) -> Vec<String> {
        window
            .find_all_by_role(Role::ListBoxOption)
            .into_iter()
            .filter_map(|row| row.label().map(str::to_owned))
            .collect()
    }

    #[gpui_kit::test]
    fn palette_ranks_hme_and_enter_selects_the_note(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("note-1", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));

            window.press("ctrl-p", cx);
            assert!(window.try_find("palette").is_some());
            window.input("hme", cx);
        })
        .expect("type query");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(command_rows(window), ["Home.md", "ahme.md"]);
        })
        .expect("rank notes");

        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| window.press("enter", cx))
            .expect("confirm note");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("palette").is_none());
            assert_eq!(window.find("note-0").selected(), Some(true));
            assert_eq!(window.find("note-1").selected(), Some(false));
        })
        .expect("selected note");
    }

    #[gpui_kit::test]
    fn escape_closes_the_palette_before_clearing_the_query(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-p", cx);
            window.input("hme", cx);
            assert!(window.try_find("palette").is_some());

            window.press("escape", cx);
            assert!(window.try_find("palette").is_none());

            // Focus returns to the shell, so sidebar keys work again.
            window.press("down", cx);
            assert_eq!(window.find("note-1").selected(), Some(true));
        })
        .expect("escape closes palette");
    }

    #[gpui_kit::test]
    fn command_palette_reloads_notes(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, _) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            assert_eq!(
                command_rows(window),
                ["Reload notes", "Switch to note mode", "Quit"]
            );
        })
        .expect("command palette");

        write(&temp.path().join("added.md"), "added");

        cx.update_window(handle, |_, window, cx| window.press("enter", cx))
            .expect("run reload");
        cx.run_until_parked();

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("palette").is_none());
            let status = window.find("status-vault");
            let status = status.label().expect("status label");
            assert!(status.contains("4 notes"), "status was {status:?}");
        })
        .expect("reloaded notes");
    }

    #[gpui_kit::test]
    fn command_palette_switches_mode_and_quits(cx: &mut TestAppContext) {
        let temp = palette_fixture();
        let (handle, shell) = open_shell(Some(temp.path().to_path_buf()), cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.press("ctrl-shift-p", cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .expect("switch to note mode");
        cx.run_until_parked();

        let mode = cx.update(|cx| shell.read(cx).palette.as_ref().map(|palette| palette.mode));
        assert_eq!(mode, Some(PaletteMode::Notes));

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-shift-p", cx);
            window.press("down", cx);
            window.press("down", cx);
            window.press("enter", cx);
        })
        .expect("run quit");
        cx.run_until_parked();

        cx.update(|cx| assert!(shell.read(cx).palette.is_none()));
    }
}
