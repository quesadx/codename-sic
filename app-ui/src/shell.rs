//! The application shell: sidebar, note list, content pane and status bar.
//!
//! The vault is read once at startup, on this thread, from the filesystem; no
//! index is involved. Note bodies arrive with M2-004.

use std::path::{Path, PathBuf};

use app_core::vault::Vault;
use gpui_kit::component::{ActiveTheme, status_bar::StatusBar};
use gpui_kit::{
    App, ClickEvent, Context, FocusHandle, Hsla, IntoElement, KeyDownEvent, ParentElement, Render,
    Role, Styled, TestSupportExt, Window, div, prelude::*, px,
};

pub struct Shell {
    focus: FocusHandle,
    vault: Option<VaultView>,
    error: Option<String>,
}

struct VaultView {
    name: String,
    notes: Vec<String>,
    selected: Option<usize>,
}

impl Shell {
    pub fn new(vault: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);

        let (vault, error) = match vault.map(|path| open_vault(&path)) {
            None => (None, None),
            Some(Ok((name, notes))) => {
                let selected = (!notes.is_empty()).then_some(0);
                (
                    Some(VaultView {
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
        }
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
            .flex()
            .flex_col()
            .bg(background)
            .text_color(foreground)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _window, cx| {
                this.move_selection(&event.keystroke.key);
                cx.notify();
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
    }
}

fn open_vault(path: &Path) -> Result<(String, Vec<String>), String> {
    let vault = Vault::open(path).map_err(|error| error.to_string())?;
    let name = vault
        .root()
        .file_name()
        .and_then(|name| name.to_str())
        .map_or_else(|| vault.root().display().to_string(), str::to_owned);
    let notes = vault.list_notes().map_err(|error| error.to_string())?;
    Ok((name, notes))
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
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AnyWindowHandle, Bounds, Entity, Point, TestAppContext, WindowBounds, WindowOptions, size,
    };
    use tempfile::TempDir;

    fn open_shell(
        vault: Option<PathBuf>,
        cx: &mut TestAppContext,
    ) -> (AnyWindowHandle, Entity<Shell>) {
        cx.update(gpui_kit::init);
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
}
