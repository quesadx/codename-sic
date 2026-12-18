//! First-run vault setup in its own small window.
//!
//! The workspace window (and the notes, index and calendar it loads) waits
//! until a vault exists, so a first run costs one form, not a shell.

use std::path::PathBuf;

use crate::shell::format::{file_url, raised, sentence};
use crate::window_chrome;
use app_runtime::AppPaths;
use gpui_kit::PathPromptOptions;
use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable};
use gpui_kit::{
    AnyElement, AppContext, ClickEvent, Context, Entity, HighlightStyle, Hsla, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Render, Role, Styled, StyledText,
    Subscription, TestSupportExt, Window, div, img, prelude::*, px, relative, rems,
};

/// Called with the canonical vault root once the user has chosen one.
type OnOpen = Box<dyn FnMut(PathBuf, &mut Window, &mut Context<Onboarding>)>;

/// Which path's inline refusal a failure fills.
#[derive(Clone, Copy)]
enum MessageSlot {
    Create,
    Open,
}

pub struct Onboarding {
    name: Entity<InputState>,
    /// Parent folder the new vault is created in; the vault is one folder under it.
    parent: Option<PathBuf>,
    /// Inline refusals, one per path; the create one clears on the next edit.
    create_message: Option<String>,
    open_message: Option<String>,
    /// A settings or keymap file that could not be read. A malformed settings.json
    /// also loses the saved vault, so setup would come back on every launch without
    /// saying why.
    config_message: Option<String>,
    paths: AppPaths,
    /// None once the vault is chosen; the caller owns what happens next.
    on_open: Option<OnOpen>,
    /// A press on the client-decorated window bar is waiting to move the window.
    window_drag: bool,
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
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Folder name"));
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
        let warnings = app_runtime::Config::load(&paths).warnings;
        let config_message = warnings.first().map(|first| {
            let first = sentence(first);
            match warnings.len() {
                1 => first,
                more => format!("{first} (+{} more)", more - 1),
            }
        });
        Self {
            name,
            parent: app_runtime::home_dir(),
            create_message: None,
            open_message: None,
            config_message,
            paths,
            on_open: Some(Box::new(on_open)),
            window_drag: false,
            _events: events,
        }
    }

    /// Create one folder under the chosen parent and hand over its root.
    fn create_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        let message = if name.is_empty() {
            Some("A vault needs a name.".to_owned())
        } else if name.contains(['/', '\\']) || name == "." || name == ".." {
            Some("A vault name cannot contain a path separator.".to_owned())
        } else {
            match self.parent.clone() {
                None => Some("Choose where to create the vault.".to_owned()),
                Some(parent) => {
                    let target = parent.join(&name);
                    match app_core::fs::create_dir(&target) {
                        Ok(()) => {
                            self.open_vault(target, MessageSlot::Create, window, cx);
                            return;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                            Some(format!(
                                "A folder named {name} already exists. Open it as a folder instead."
                            ))
                        }
                        Err(error) => Some(sentence(&format!(
                            "Could not create {}: {error}",
                            target.display()
                        ))),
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
                    onboarding.create_message =
                        Some(sentence(&format!("Could not choose a folder: {error}")));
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
                    onboarding.open_message =
                        Some(sentence(&format!("Could not choose a folder: {error}")));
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
        let root = match app_core::fs::canonicalize(&path) {
            Ok(root) => root,
            Err(error) => {
                let message = sentence(&format!("Could not open {}: {error}", path.display()));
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

    fn window_bar(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !window_chrome::shows_window_bar(window) {
            return None;
        }
        let theme = cx.theme();
        let close = cx.listener(|_, _: &ClickEvent, _, cx| cx.quit());
        Some(
            div()
                .id("onboarding-window-bar")
                .test_support()
                .flex()
                .items_center()
                .justify_end()
                .h(rems(crate::scale::BAR))
                .flex_shrink_0()
                .bg(theme.sidebar)
                .border_b_1()
                .border_color(theme.sidebar_border)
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
                .children(window_chrome::window_controls(window, cx, close))
                .into_any_element(),
        )
    }

    fn surface(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = self.window_bar(window, cx);
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let name = self.name.read(cx).value().trim().to_owned();
        let name_empty = name.is_empty();
        let parent_missing = self.parent.is_none();
        let parent = self.parent.as_deref().map(shown_path);
        // The folder Create makes, shown after the parent so the result is visible
        // before the click.
        let suffix = (!name_empty && self.parent.is_some())
            .then(|| format!("{}{name}", std::path::MAIN_SEPARATOR));

        // The form is the create path; the foot row offers the existing folder
        // beside the primary result, so the screen has one decision, not two.
        let form = div()
            .id("onboarding-create")
            .test_support()
            .flex()
            .flex_col()
            .gap_3()
            .child(field(
                "Vault name",
                true,
                "onboarding-name",
                muted,
                danger,
                Input::new(&self.name)
                    .aria_label("Vault name (required)")
                    .text_sm()
                    .w_full()
                    .into_any_element(),
            ))
            .child(field(
                "Location",
                true,
                "onboarding-location",
                muted,
                danger,
                div()
                    .flex()
                    .items_center()
                    .h(px(crate::scale::BAR_PX))
                    .border_1()
                    .border_color(theme.input)
                    // The same fill as the name input, so the two fields read as
                    // one form rather than an input plus an outlined box.
                    .bg(theme.input_background())
                    .child(
                        div()
                            .id("onboarding-parent")
                            .test_support()
                            .aria_label(match &suffix {
                                Some(suffix) => {
                                    format!("{}{suffix}", parent.clone().unwrap_or_default())
                                }
                                None => parent.clone().unwrap_or_default(),
                            })
                            .flex_1()
                            .min_w_0()
                            .px(px(crate::scale::INPUT_PAD_PX))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_start()
                            .text_sm()
                            // A chosen parent is a value, not a hint.
                            .text_color(if self.parent.is_some() {
                                foreground
                            } else {
                                muted
                            })
                            .child(match (parent, suffix) {
                                // One run, so the start ellipsis keeps the new folder.
                                (Some(parent), Some(suffix)) => {
                                    let start = parent.len();
                                    let text = format!("{parent}{suffix}");
                                    let end = text.len();
                                    StyledText::new(text)
                                        .with_highlights([(
                                            start..end,
                                            HighlightStyle::color(muted),
                                        )])
                                        .into_any_element()
                                }
                                (Some(parent), None) => parent.into_any_element(),
                                (None, _) => "Choose a folder".into_any_element(),
                            }),
                    )
                    .child(
                        Button::new("onboarding-change-parent")
                            .label("Change…")
                            // The visible label is an ellipsis word; name the
                            // action for a screen reader.
                            .accessibility_label("Change vault location")
                            .ghost()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.choose_vault_parent(window, cx);
                            })),
                    )
                    .into_any_element(),
            ));

        let mut actions = div().flex().flex_col().gap_2().child(
            div()
                .flex()
                .items_center()
                .justify_end()
                .gap_2()
                .child(
                    Button::new("onboarding-open-button")
                        .label("Open folder…")
                        .ghost()
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.choose_vault(window, cx);
                        })),
                )
                .child(raised(
                    Button::new("onboarding-create-button")
                        .label("Create vault")
                        .primary()
                        .disabled(name_empty || parent_missing)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.create_vault(window, cx);
                        })),
                    name_empty || parent_missing,
                    cx,
                )),
        );
        // A refusal sits under the row that caused it, whichever path failed.
        if let Some(message) = &self.create_message {
            actions = actions.child(refusal("onboarding-create-message", message, danger));
        }
        if let Some(message) = &self.open_message {
            actions = actions.child(refusal("onboarding-open-message", message, danger));
        }
        if let Some(message) = &self.config_message {
            actions = actions.child(refusal("onboarding-config-message", message, danger));
        }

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
                            .child("A vault is a folder of Markdown notes."),
                    ),
            )
            .child(form)
            .child(actions);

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
                .pt_7()
                .child(
                    div()
                        .id("onboarding-column")
                        .test_support()
                        .w_full()
                        .max_w(rems(crate::scale::SETUP_COLUMN))
                        .mx_auto()
                        .pb_7()
                        .child(content),
                ),
        );
        // The config folder is the recovery path when settings need editing; it
        // is a quiet link on the column's foot line, below both vault actions.
        if app_core::fs::is_dir(self.paths.config_dir()) {
            pane = pane.child(
                div().w_full().px_7().pb_7().child(
                    div()
                        .w_full()
                        .max_w(rems(crate::scale::SETUP_COLUMN))
                        .mx_auto()
                        .flex()
                        .child(
                            Button::new("onboarding-config-folder")
                                .label("Open config folder")
                                .small()
                                .ghost()
                                // Hang the label's inset so its text lines up with the
                                // form's left edge.
                                .ml(rems(-crate::scale::X2))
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
            .flex_col()
            .overflow_hidden()
            .bg(theme.background)
            .text_sm()
            .text_color(foreground)
            .when_some(bar, |root, bar| root.child(bar))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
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
                                        img("branding/ksic-original.png")
                                            .size(px(crate::scale::LOGO_PX)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(foreground)
                                                    .child("ksic"),
                                            )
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
                                    .child("No account, no telemetry."),
                            ),
                    )
                    .child(pane),
            )
    }
}

impl Render for Onboarding {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.surface(window, cx)
    }
}

/// A folder as the form shows it: under the home folder it starts with `~`, the
/// short form a Unix user reads at a glance.
fn shown_path(path: &std::path::Path) -> String {
    #[cfg(unix)]
    if let Some(rest) = app_runtime::home_dir()
        .and_then(|home| path.strip_prefix(home).ok().map(|rest| rest.to_owned()))
    {
        return if rest.as_os_str().is_empty() {
            "~".to_owned()
        } else {
            format!("~/{}", rest.display())
        };
    }
    path.display().to_string()
}

/// One inline refusal, in the same 12px step as the form's labels.
fn refusal(id: &'static str, message: &str, color: Hsla) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .role(Role::Alert)
        .aria_label(message.to_owned())
        .text_xs()
        .text_color(color)
        .child(message.to_owned())
        .into_any_element()
}

fn field(
    label: &'static str,
    required: bool,
    id: &'static str,
    color: Hsla,
    danger: Hsla,
    input: AnyElement,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(color)
                .child(label)
                .when(required, |row| {
                    row.child(
                        div()
                            .id(format!("{id}-required"))
                            .test_support()
                            .aria_label("Required")
                            .text_color(danger)
                            .child("*"),
                    )
                }),
        )
        .child(div().id(id).test_support().child(input))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::fs;
    use std::cell::RefCell;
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
        open_with(cx, None)
    }

    fn open_with(
        cx: &mut TestAppContext,
        settings: Option<&str>,
    ) -> (
        AnyWindowHandle,
        Entity<Onboarding>,
        Chosen,
        AppPaths,
        tempfile::TempDir,
    ) {
        cx.update(gpui_kit::init);
        cx.update(|cx| crate::theme::init(cx, &app_runtime::Theme::Dark, &[]));
        let app = tempfile::tempdir().expect("app dirs");
        let paths = AppPaths::from_dirs(
            app.path().join("config"),
            app.path().join("data"),
            app.path().join("state"),
        );
        fs::create_dir_all(paths.config_dir()).expect("config dir");
        if let Some(text) = settings {
            fs::write(paths.config_dir().join("settings.json"), text).expect("settings");
        }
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
            assert!(window.try_find("onboarding-name-required").is_some());
            assert!(window.try_find("onboarding-location-required").is_some());
            assert_eq!(
                window.find("onboarding-create-button").disabled(),
                Some(true),
                "Create vault waits for a name"
            );
            view.update(cx, |view, _| {
                view.parent = Some(parent.path().to_path_buf())
            });
            // The name field holds focus on a first run.
            window.input("Notes", cx);
            window.render_frame(cx);
            assert_ne!(
                window.find("onboarding-create-button").disabled(),
                Some(true),
                "typing enables Create vault"
            );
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
            Some("A folder named Taken already exists. Open it as a folder instead.".to_owned())
        );

        cx.update_window(handle, |_, window, cx| {
            window.press("secondary-a", cx);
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
    fn client_decorated_setup_window_draws_its_own_bar(cx: &mut TestAppContext) {
        let (handle, _, _, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("onboarding-window-bar").is_none());
        })
        .expect("render server-decorated setup window");
        cx.simulate_window_decorations_change(
            handle,
            gpui_kit::Decorations::Client {
                tiling: gpui_kit::Tiling::default(),
            },
        );

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let bar = window.find("onboarding-window-bar").bounds();
            let root = window.find("onboarding-root").bounds();
            let close = window.find("window-close").bounds();
            assert_eq!(bar.top(), root.top());
            assert_eq!(bar.size.height, px(crate::scale::BAR_PX));
            assert_eq!(close.right(), bar.right(), "close is flush with the edge");
            assert_eq!(close.size.height, bar.size.height - px(1.));
            assert_eq!(
                window.find("onboarding-mark").bounds().top(),
                bar.bottom(),
                "the setup content starts under its bar"
            );
        })
        .expect("render client-decorated setup window");
    }

    #[gpui_kit::test]
    fn create_vault_waits_for_a_name_and_a_location(cx: &mut TestAppContext) {
        let (handle, view, chosen, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(
                window.find("onboarding-create-button").disabled(),
                Some(true)
            );
            window.input("Notes", cx);
            view.update(cx, |view, _| view.parent = None);
            window.render_frame(cx);
            assert_eq!(
                window.find("onboarding-create-button").disabled(),
                Some(true),
                "Create vault waits for a location"
            );
            window.press("enter", cx);
        })
        .expect("create vault waits");
        cx.run_until_parked();
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window
                .find("onboarding-create-message")
                .label()
                .map(str::to_owned);
            assert!(
                message
                    .as_deref()
                    .is_some_and(|text| text.contains("Choose where")),
                "{message:?}"
            );
        })
        .expect("refusal visible");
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

        // The folder Create would make follows the typed name.
        cx.update_window(handle, |_, window, cx| {
            window.input("Notes", cx);
            window.render_frame(cx);
            let label = window.find("onboarding-parent").label().map(str::to_owned);
            let expected = format!(
                "{}{}Notes",
                shown_path(second.path()),
                std::path::MAIN_SEPARATOR
            );
            assert_eq!(label.as_deref(), Some(expected.as_str()));
        })
        .expect("the target path");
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
    fn the_form_fits_the_minimum_window_size(cx: &mut TestAppContext) {
        let (handle, _, _, _, _app) = open(cx);

        cx.update_window(handle, |_, window, cx| {
            window.resize(size(px(560.), px(480.)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            // The distilled form fits without scrolling; the scroll stays for a
            // long refusal or a future field.
            let scroll = window.find("onboarding-scroll").bounds();
            let column = window.find("onboarding-column").bounds();
            assert!(
                column.size.height <= scroll.size.height,
                "the setup form overflows the minimum window: {column:?} in {scroll:?}"
            );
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

    #[gpui_kit::test]
    fn a_malformed_settings_file_is_shown_instead_of_asking_silently(cx: &mut TestAppContext) {
        let (handle, _, _, _, _app) = open_with(cx, Some(r#"{"vault": "/notes", "#));

        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let message = window.find("onboarding-config-message");
            let label = message.label();
            assert!(
                label.is_some_and(|label| label.contains("settings.json")),
                "{label:?}"
            );
        })
        .expect("the setup window");
    }
}
