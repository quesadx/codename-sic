//! Choosing the vault folder in place.

use gpui_kit::PathPromptOptions;

use super::*;

impl Shell {
    /// Open the platform folder picker and switch to the chosen vault.
    pub(super) fn choose_vault(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notes().any(|tab| tab.is_dirty(cx)) {
            self.show_notice(Notice::danger(UNSAVED_VAULT.to_owned()), cx);
            cx.notify();
            return;
        }
        if self.calendar_editor.is_some() {
            self.refuse_editor_switch(cx);
            return;
        }

        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Use this folder".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = receiver.await;
            let _ = this.update_in(cx, |shell, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        shell.open_vault_at(path, window, cx);
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) => {
                    shell.vault_notice(format!("Could not choose a vault folder: {error}"), cx);
                }
                Err(_) => {
                    shell.vault_notice("The folder picker closed unexpectedly.".to_owned(), cx);
                }
            });
        })
        .detach();
    }

    /// Replace the startup vault with `path`, resetting everything scoped to it.
    pub(super) fn open_vault_at(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opened = match open_vault(&path) {
            Ok(opened) => opened,
            Err(error) => {
                self.vault_notice(format!("Could not open {}: {error}", path.display()), cx);
                return;
            }
        };
        let root = opened.vault.root().to_path_buf();
        let saved = self.app_paths.as_ref().map(|paths| paths.save_vault(&root));
        // shortcut: only the inbox follows a vault switch; its keymap and theme apply
        // from the next launch, upgrade when bindings can be rebound at runtime.
        let config = vault_config(self.app_paths.as_ref(), Some(&root));
        self.inbox = config.settings.inbox;
        self.daily_folder = config.settings.daily_folder;
        self.repos_root = config.settings.repos_root;
        self.apply_editor_font_size(config.settings.editor_font_size, window, cx);
        self.garden_time = config.settings.garden_time;
        self.garden_daylight = config.settings.garden_daylight;
        let name = opened.name.clone();
        // The previous vault keeps its tabs when the user comes back to it.
        self.save_workspace();
        images::set_image_root(&root, cx);
        self.vault = Some(VaultView {
            vault: opened.vault,
            name: name.clone(),
            notes: opened.notes,
            drawings: opened.drawings,
            folders: opened.folders,
            repos: opened.repos,
            selected: None,
        });
        self.index_path = self.app_paths.as_ref().map(|paths| paths.index_path(&root));
        self.error = None;
        self.open_menu = None;
        self.palette = None;
        self.pending_replace = None;
        self.load_seq = self.load_seq.wrapping_add(1);
        let workspace = Workspace::load(&root);
        self.task_filter = workspace.task_filter;
        self.task_grouping = workspace.task_grouping;
        self.collapsed = workspace
            .collapsed
            .iter()
            .filter(|folder| {
                self.vault
                    .as_ref()
                    .is_some_and(|view| view.folders.binary_search(folder).is_ok())
            })
            .cloned()
            .collect();
        let mut restored = match self.vault.as_ref() {
            Some(view) => restore_tabs(view, &workspace, window, cx),
            None => Restored::default(),
        };
        // A vault with nothing saved opens on Home, like a first launch.
        if restored.tabs.is_empty() && self.vault.is_some() {
            restored = Restored::home();
        }
        self.tabs = restored.tabs;
        self.selected = restored.selected;
        self.active = restored.active;
        self.sync_selection();
        // Drop the old vault's rows; the bumped ids invalidate project, task and
        // calendar loads still in flight for the previous vault.
        self.task_load_id = self.task_load_id.wrapping_add(1);
        self.tasks = TaskList::Loading;
        self.task_message = None;
        self.task_visible.clear();
        self.task_groups.clear();
        self.task_owners.clear();
        self.project_message = None;
        self.project_load_id = self.project_load_id.wrapping_add(1);
        self.projects = ProjectState::Loading;
        self.calendar_load_id = self.calendar_load_id.wrapping_add(1);
        self.calendar_data = CalendarLoad::Loading;
        self.repo_message = None;
        self.garden_load_id = self.garden_load_id.wrapping_add(1);
        self.calendar_editor = None;
        self.home_recent.clear();
        self.home_load_id = self.home_load_id.wrapping_add(1);
        self.backlinks = BacklinkLoad::Loaded(Vec::new());
        self.backlink_load_id = self.backlink_load_id.wrapping_add(1);
        let notice = match saved {
            Some(Err(error)) => Notice::danger(format!(
                "Vault opened, but settings.json was not updated: {error}"
            )),
            _ => config_notice(&config.warnings)
                .unwrap_or_else(|| Notice::info(format!("Opened vault {name}."))),
        };
        self.show_notice(notice, cx);
        self.rebuild_tree();
        crate::reminders::set_vault(Some(root));
        // A rescan started for the old vault must not block this one.
        self.index_rescanning = false;
        window.focus(&self.focus, cx);
        // The new vault's saved view tab loads like any other entry into it.
        self.enter_selected_view(window, cx);
        self.rescan_index(window, cx);
        self.start_watch(window, cx);
        cx.notify();
    }

    /// Show a vault-level message where the current pane can see it.
    fn vault_notice(&mut self, message: String, cx: &mut Context<Self>) {
        if self.vault.is_some() {
            self.show_notice(Notice::danger(message), cx);
        } else {
            self.error = Some(message);
        }
        cx.notify();
    }
}
