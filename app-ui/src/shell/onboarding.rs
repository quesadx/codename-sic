//! First-run vault setup: create a vault folder or open an existing one.

use super::*;
use gpui_kit::PathPromptOptions;

pub(super) fn new_onboarding(window: &mut Window, cx: &mut Context<Shell>) -> Onboarding {
    let name = cx.new(|cx| InputState::new(window, cx).placeholder("My vault"));
    let events = vec![cx.subscribe_in(
        &name,
        window,
        |shell, _, event: &InputEvent, window, cx| match event {
            InputEvent::PressEnter { .. } => shell.create_vault(window, cx),
            // The primary's disabled state follows the name; a refusal clears as
            // soon as the user edits.
            InputEvent::Change => {
                shell.onboarding.message = None;
                cx.notify();
            }
            _ => {}
        },
    )];
    Onboarding {
        name,
        parent: app_runtime::home_dir(),
        message: None,
        _events: events,
    }
}

impl Shell {
    /// Create one folder under the chosen parent and open it as the vault.
    pub(super) fn create_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.onboarding.name.read(cx).value().trim().to_owned();
        let message = if name.is_empty() {
            Some("Name the vault first.".to_owned())
        } else if name.contains(['/', '\\']) || name == "." || name == ".." {
            Some("A vault name cannot contain a path separator.".to_owned())
        } else {
            match self.onboarding.parent.clone() {
                None => Some("Choose where to create the vault.".to_owned()),
                Some(parent) => {
                    let target = parent.join(&name);
                    match std::fs::create_dir(&target) {
                        Ok(()) => {
                            self.open_vault_at(target, window, cx);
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
        self.onboarding.message = message;
        cx.notify();
    }

    /// Pick the parent the new vault folder goes under.
    pub(super) fn choose_vault_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Create the vault here".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver.await;
            let _ = this.update_in(cx, |shell, _, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        shell.onboarding.parent = Some(path);
                        shell.onboarding.message = None;
                        cx.notify();
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    shell.onboarding.message = Some(format!("Could not choose a folder: {error}"));
                    cx.notify();
                }
                Err(_) => {
                    shell.onboarding.message =
                        Some("The folder picker closed unexpectedly.".to_owned());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The window's whole body before a vault exists: the two ways in, plus the
    /// location the new vault is created under.
    pub(super) fn onboarding_surface(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let foreground = theme.foreground;
        let muted = theme.muted_foreground;
        let danger = theme.danger_foreground;
        let border = theme.border;
        let name_empty = self.onboarding.name.read(cx).value().trim().is_empty();
        let parent = self
            .onboarding
            .parent
            .as_ref()
            .map(|path| path.display().to_string());

        let mut create = div()
            .id("onboarding-create")
            .test_support()
            .flex()
            .flex_col()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(border)
            .child(section_label("Create a vault", muted))
            .child(field(
                "Vault name",
                "onboarding-name",
                muted,
                Input::new(&self.onboarding.name)
                    .aria_label("Vault name")
                    .text_sm()
                    .w_full()
                    .into_any_element(),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_xs().text_color(muted).child("Location"))
                    .child(
                        div()
                            .id("onboarding-parent")
                            .test_support()
                            .aria_label(parent.clone().unwrap_or_default())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(muted)
                            .child(parent.unwrap_or_else(|| "Choose a folder".to_owned())),
                    )
                    .child(
                        Button::new("onboarding-change-parent")
                            .label("Change…")
                            .small()
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.choose_vault_parent(window, cx);
                            })),
                    ),
            );
        if let Some(message) = &self.onboarding.message {
            create = create.child(
                div()
                    .id("onboarding-message")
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
                    .small()
                    .disabled(name_empty)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.create_vault(window, cx);
                    })),
            ),
        );

        let open = div()
            .id("onboarding-open")
            .test_support()
            .flex()
            .flex_col()
            .gap_2()
            .pt_4()
            .border_t_1()
            .border_color(border)
            .child(section_label("Open an existing folder", muted))
            .child(
                div()
                    .text_xs()
                    .text_color(muted)
                    .child("A folder of Markdown notes, including one made in Obsidian."),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("onboarding-open-button")
                        .label("Open folder…")
                        .small()
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.choose_vault(window, cx);
                        })),
                ),
            );

        let mut column = div()
            .id("onboarding")
            .test_support()
            .flex()
            .flex_col()
            .gap_4()
            .w(rems(32.))
            .max_w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(foreground)
                            .child("No vault open"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child("A vault is a folder of Markdown notes. Create one here, or open a folder you already have."),
                    ),
            )
            .child(create)
            .child(open);
        // The config folder is the recovery path when settings need editing, so it
        // stays reachable without competing with the two vault actions.
        if self.config_dir.as_ref().is_some_and(|dir| dir.is_dir()) {
            column = column.child(
                div().flex().justify_end().child(
                    Button::new("onboarding-config-folder")
                        .label("Open config folder")
                        .small()
                        .ghost()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            if let Some(dir) = &this.config_dir {
                                cx.open_url(&file_url(dir));
                            }
                        })),
                ),
            );
        }

        div()
            .id("content")
            .test_support()
            .aria_label("No vault open")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .overflow_y_scroll()
            .p_6()
            .child(
                div()
                    .w_full()
                    .my_auto()
                    .flex()
                    .justify_center()
                    .child(column),
            )
            .into_any_element()
    }
}

/// A 12px bold metadata label, the same step the Tasks groups and project
/// sections use.
fn section_label(label: &'static str, color: Hsla) -> AnyElement {
    div()
        .text_xs()
        .font_weight(FontWeight::BOLD)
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
