//! First-run vault setup in its own small window.
//!
//! The workspace window (and the notes, index and calendar it loads) waits
//! until a vault exists, so a first run costs one form, not a shell.

use std::path::PathBuf;

use crate::shell::format::file_url;
use app_runtime::AppPaths;
use gpui_kit::PathPromptOptions;
use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable};
use gpui_kit::{
    AnyElement, AppContext, ClickEvent, Context, Entity, Hsla, IntoElement, ParentElement, Render,
    Role, Styled, Subscription, TestSupportExt, Window, div, img, prelude::*, px, relative, rems,
};

/// Called with the canonical vault root once the user has chosen one.
type OnOpen = Box<dyn FnMut(PathBuf, &mut Window, &mut Context<Onboarding>)>;

/// Which of the two actions an inline refusal belongs under.
#[derive(Clone, Copy)]
enum MessageSlot {
    Create,
    Open,
}

pub struct Onboarding {
    name: Entity<InputState>,
    /// Parent folder the new vault is created in; the vault is one folder under it.
    parent: Option<PathBuf>,
    /// Inline refusals under their own action, cleared on the next edit or success.
    create_message: Option<String>,
    open_message: Option<String>,
    paths: AppPaths,
    /// None once the vault is chosen; the caller owns what happens next.
    on_open: Option<OnOpen>,
    /// Kept so replacing the input removes its observers.
    _events: Vec<Subscription>,
}

impl Onboarding {
    pub fn new(
        paths: AppPaths,
        on_open: impl FnMut(PathBuf, &mut Window, &mut Context<Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("My vault"));
        let events = vec![cx.subscribe_in(
            &name,
            window,
            |onboarding, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => onboarding.create_vault(window, cx),
                // The primary's disabled state follows the name; a refusal clears
                // as soon as the user edits.
                InputEvent::Change => {
                    onboarding.create_message = None;
                    cx.notify();
                }
                _ => {}
            },
        )];
        name.update(cx, |input, cx| input.focus(window, cx));
        Self {
            name,
            parent: app_runtime::home_dir(),
            create_message: None,
            open_message: None,
            paths,
            on_open: Some(Box::new(on_open)),
            _events: events,
        }
    }

    /// Create one folder under the chosen parent and hand over its root.
    fn create_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        let message = if name.is_empty() {
            Some("Name the vault first.".to_owned())
        } else if name.contains(['/', '\\']) || name == "." || name == ".." {
            Some("A vault name cannot contain a path separator.".to_owned())
        } else {
            match self.parent.clone() {
                None => Some("Choose where to create the vault.".to_owned()),
                Some(parent) => {
                    let target = parent.join(&name);
                    match std::fs::create_dir(&target) {
                        Ok(()) => {
                            self.open_vault(target, MessageSlot::Create, window, cx);
                            return;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Some(
                            format!("{name} already exists; open it as a folder instead."),
                        ),
                        Err(error) => {
                            Some(format!("Could not create {}: {error}", target.display()))
                        }
                    }
                }
            }
        };
        self.create_message = message;
        cx.notify();
    }

    /// Pick the parent the new vault folder goes under.
    fn choose_vault_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Create the vault here".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver.await;
            let _ = this.update_in(cx, |onboarding, _, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        onboarding.parent = Some(path);
                        onboarding.create_message = None;
                        cx.notify();
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    onboarding.create_message = Some(format!("Could not choose a folder: {error}"));
                    cx.notify();
                }
                Err(_) => {
                    onboarding.create_message =
                        Some("The folder picker closed unexpectedly.".to_owned());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Open an existing folder as the vault, over the platform picker.
    fn choose_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use this folder".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver.await;
            let _ = this.update_in(cx, |onboarding, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        onboarding.open_vault(path, MessageSlot::Open, window, cx);
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    onboarding.open_message = Some(format!("Could not choose a folder: {error}"));
                    cx.notify();
                }
                Err(_) => {
                    onboarding.open_message =
                        Some("The folder picker closed unexpectedly.".to_owned());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Canonicalize the chosen folder, remember it, and let the caller open the
    /// workspace. A settings write failure must not keep the user out of the vault.
    fn open_vault(
        &mut self,
        path: PathBuf,
        slot: MessageSlot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = match std::fs::canonicalize(&path) {
            Ok(root) => root,
            Err(error) => {
                let message = format!("Could not open {}: {error}", path.display());
                match slot {
                    MessageSlot::Create => self.create_message = Some(message),
                    MessageSlot::Open => self.open_message = Some(message),
                }
                cx.notify();
                return;
            }
        };
        if let Err(error) = self.paths.save_vault(&root) {
            tracing::warn!(%error, "vault chosen, but settings.json was not updated");
        }
        if let Some(mut on_open) = self.on_open.take() {
            on_open(root, window, cx);
        }
    }

    fn surface(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let name_empty = self.name.read(cx).value().trim().is_empty();
        let parent = self.parent.as_ref().map(|path| path.display().to_string());

        let mut create = div()
            .id("onboarding-create")
            .test_support()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_label("Create a vault", muted))
            .child(field(
                "Vault name",
                "onboarding-name",
                muted,
                Input::new(&self.name)
                    .aria_label("Vault name")
                    .text_sm()
                    .w_full()
                    .into_any_element(),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_xs().text_color(muted).child("Location"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .h(px(crate::scale::BAR_PX))
                            .border_1()
                            .border_color(theme.input)
                            .bg(theme.background)
                            .child(
                                div()
                                    .id("onboarding-parent")
                                    .test_support()
                                    .aria_label(parent.clone().unwrap_or_default())
                                    .flex_1()
                                    .min_w_0()
                                    .px_2()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis_start()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(parent.unwrap_or_else(|| "Choose a folder".to_owned())),
                            )
                            .child(
                                Button::new("onboarding-change-parent")
                                    .label("Change…")
                                    .ghost()
                                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                        this.choose_vault_parent(window, cx);
                                    })),
                            ),
                    ),
            );
        if let Some(message) = &self.create_message {
            create = create.child(
                div()
                    .id("onboarding-create-message")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(message.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(message.clone()),
            );
        }
        create = create.child(
            div().flex().justify_end().child(
                Button::new("onboarding-create-button")
                    .label("Create vault")
                    .primary()
                    .disabled(name_empty)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.create_vault(window, cx);
                    })),
            ),
        );

        let mut open = div()
            .id("onboarding-open")
            .test_support()
            .flex()
            .flex_col()
            .gap_3()
            .child(section_label("Open an existing folder", muted))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .line_height(relative(1.4))
                    .child("Choose a folder of Markdown notes, including one made in Obsidian."),
            );
        if let Some(message) = &self.open_message {
            open = open.child(
                div()
                    .id("onboarding-open-message")
                    .test_support()
                    .role(Role::Alert)
                    .aria_label(message.clone())
                    .text_xs()
                    .text_color(danger)
                    .child(message.clone()),
            );
        }
        open = open.child(
            div().flex().justify_end().child(
                Button::new("onboarding-open-button")
                    .label("Open folder…")
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.choose_vault(window, cx);
                    })),
            ),
        );

        let content = div()
            .w_full()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(foreground)
                            .child("Set up a vault"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .line_height(relative(1.5))
                            .text_color(muted)
                            .child("A vault is a folder of Markdown notes. Create one here, or open a folder you already have."),
                    ),
            )
            .child(create)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().flex_1().h(px(crate::scale::HAIRLINE_PX)).bg(border))
                    .child(div().text_xs().text_color(muted).child("or"))
                    .child(div().flex_1().h(px(crate::scale::HAIRLINE_PX)).bg(border)),
            )
            .child(open);

        let mut pane = div().flex_1().min_w_0().flex().flex_col().child(
            div()
                .id("onboarding-scroll")
                .test_support()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .px_7()
                .py_7()
                .child(
                    div()
                        .id("onboarding-column")
                        .test_support()
                        .w_full()
                        .max_w(rems(crate::scale::SETUP_COLUMN))
                        .mx_auto()
                        .child(content),
                ),
        );
        // The config folder is the recovery path when settings need editing, so
        // it stays reachable without competing with the two vault actions.
        if self.paths.config_dir().is_dir() {
            pane = pane.child(
                div().w_full().px_7().pb_5().flex().justify_center().child(
                    div()
                        .w_full()
                        .max_w(rems(crate::scale::SETUP_COLUMN))
                        .flex()
                        .justify_end()
                        .child(
                            Button::new("onboarding-config-folder")
                                .label("Open config folder")
                                .small()
                                .ghost()
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    cx.open_url(&file_url(this.paths.config_dir()));
                                })),
                        ),
                ),
            );
        }

        div()
            .id("onboarding-root")
            .test_support()
            .aria_label("Set up a vault")
            .size_full()
            .flex()
            .overflow_hidden()
            .bg(theme.background)
            .text_sm()
            .text_color(foreground)
            .child(
                div()
                    .id("onboarding-mark")
                    .test_support()
                    .flex_shrink_0()
                    .w(px(crate::scale::SIDEBAR_PX))
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .p_7()
                    .bg(theme.popover)
                    .border_r_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                img("branding/ksic-original.png").size(px(crate::scale::LOGO_PX)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_sm().text_color(foreground).child("ksic"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(muted)
                                            .child("A local-first workspace"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .line_height(relative(1.5))
                            .text_color(muted)
                            .child(
                                "Your files stay in a folder you choose. No account, no telemetry.",
                            ),
                    ),
            )
            .child(pane)
    }
}

impl Render for Onboarding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.surface(cx)
    }
}

/// A 12px metadata label, the same step the Tasks groups and project sections
/// use.
fn section_label(label: &'static str, color: Hsla) -> AnyElement {
    div()
        .text_xs()
        .text_color(color)
        .child(label)
        .into_any_element()
}

fn field(label: &'static str, id: &'static str, color: Hsla, input: AnyElement) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(color).child(label))
        .child(div().id(id).test_support().child(input))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::fs;
    use std::path::PathBuf;
    use std::rc::Rc;

    use gpui_kit::base::Root;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, TestAppContext, size};

    type Chosen = Rc<RefCell<Option<PathBuf>>>;

    fn open(
        cx: &mut TestAppContext,
    ) -> (
        AnyWindowHandle,
        Entity<Onboarding>,
        Chosen,
        AppPaths,
        tempfile::TempDir,
    ) {
        cx.update(gpui_kit::init);
        cx.update(|cx| crate::theme::init(cx, app_runtime::Theme::Dark));
        let app = tempfile::tempdir().expect("app dirs");
        let paths = AppPaths::from_dirs(
            app.path().join("config"),
            app.path().join("data"),
            app.path().join("state"),
        );
        fs::create_dir_all(paths.config_dir()).expect("config dir");
        let chosen: Chosen = Rc::new(RefCell::new(None));
        let mut view = None;
        let window = cx.open_window(
            size(px(crate::scale::SETUP_W), px(crate::scale::SETUP_H)),
            |window, cx| {
                let chosen = chosen.clone();
                let entity = cx.new(|cx| {
                    Onboarding::new(
                        paths.clone(),
                        move |path, _, _| *chosen.borrow_mut() = Some(path),
                        window,
                        cx,
                    )
                });
                view = Some(entity.clone());
                Root::new(entity, window, cx)
            },
        );
        (
            window.into(),
            view.expect("the window ran its builder"),
            chosen,
            paths,
            app,
        )
    }

    #[gpui_kit::test]
    fn creates_a_vault_and_hands_it_to_the_workspace(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().expect("parent");
        let (handle, view, chosen, paths, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("onboarding-mark").is_some());
            assert!(window.try_find("onboarding-open-button").is_some());
            view.update(cx, |view, _| {
                view.parent = Some(parent.path().to_path_buf())
            });
            // The name field holds focus on a first run.
            window.input("Notes", cx);
            assert_eq!(view.read(cx).name.read(cx).value().to_string(), "Notes");
            window.press("enter", cx);
        })
        .expect("create a vault");
        cx.run_until_parked();

        let created = parent.path().join("Notes");
        assert!(created.is_dir(), "the vault folder was not created");
        assert_eq!(
            chosen.borrow().clone(),
            Some(fs::canonicalize(&created).expect("canonical vault"))
        );
        let settings =
            fs::read_to_string(paths.config_dir().join("settings.json")).expect("settings");
        assert!(settings.contains("Notes"));
    }

    #[gpui_kit::test]
    fn refuses_a_name_that_exists_or_has_a_separator(cx: &mut TestAppContext) {
        let parent = tempfile::tempdir().expect("parent");
        fs::create_dir(parent.path().join("Taken")).expect("existing folder");
        let (handle, view, chosen, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            view.update(cx, |view, _| {
                view.parent = Some(parent.path().to_path_buf())
            });
            window.input("Taken", cx);
            window.press("enter", cx);
        })
        .expect("refuse an existing folder");
        assert_eq!(
            cx.update(|cx| view.read(cx).create_message.clone()),
            Some("Taken already exists; open it as a folder instead.".to_owned())
        );

        cx.update_window(handle, |_, window, cx| {
            window.press("ctrl-a", cx);
            window.input("a/b", cx);
            window.press("enter", cx);
        })
        .expect("refuse a nested name");
        assert_eq!(
            cx.update(|cx| view.read(cx).create_message.clone()),
            Some("A vault name cannot contain a path separator.".to_owned())
        );
        assert!(!parent.path().join("a").exists());
        assert!(chosen.borrow().is_none());
    }

    #[gpui_kit::test]
    fn the_location_picker_updates_the_parent(cx: &mut TestAppContext) {
        let first = tempfile::tempdir().expect("first parent");
        let second = tempfile::tempdir().expect("second parent");
        let (handle, view, _, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            view.update(cx, |view, _| view.parent = Some(first.path().to_path_buf()));
            window.click("onboarding-change-parent", cx);
        })
        .expect("choose a parent");
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response({
            let chosen = second.path().to_path_buf();
            move |options| {
                assert!(options.directories);
                assert!(!options.files);
                assert!(!options.multiple);
                Some(vec![chosen])
            }
        });
        cx.run_until_parked();

        assert_eq!(
            cx.update(|cx| view.read(cx).parent.clone()),
            Some(second.path().to_path_buf())
        );
    }

    #[gpui_kit::test]
    fn the_form_keeps_its_column_when_the_window_widens(cx: &mut TestAppContext) {
        let (handle, _, _, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.resize(size(px(1000.), px(740.)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            let column = window.find("onboarding-column").bounds();
            assert_eq!(
                column.size.width,
                px(crate::scale::SETUP_COLUMN * f32::from(window.rem_size())),
                "the setup form stretched: {column:?}"
            );
        })
        .expect("a wider setup window");
    }

    #[gpui_kit::test]
    fn the_form_scrolls_at_the_minimum_window_size(cx: &mut TestAppContext) {
        let (handle, _, _, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.resize(size(px(560.), px(480.)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            let scroll = window.find("onboarding-scroll").bounds();
            let column = window.find("onboarding-column").bounds();
            assert!(column.size.height > scroll.size.height);
        })
        .expect("the minimum setup window");
    }

    #[gpui_kit::test]
    fn opens_an_existing_folder_as_the_vault(cx: &mut TestAppContext) {
        let vault = tempfile::tempdir().expect("vault");
        let (handle, _, chosen, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("onboarding-open-button", cx);
        })
        .expect("open an existing folder");
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response({
            let chosen = vault.path().to_path_buf();
            move |_| Some(vec![chosen])
        });
        cx.run_until_parked();

        assert_eq!(
            chosen.borrow().clone(),
            Some(fs::canonicalize(vault.path()).expect("canonical vault"))
        );
    }
}
