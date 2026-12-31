use std::path::PathBuf;

use dioxus::prelude::*;
use futures_util::StreamExt;
use tabi_ui::components::*;
use tabi_ui::icons::MdClose;

use crate::services::app_data::{SettingsStore, StartupSettings};
use crate::services::library_data::Library;
use crate::services::workspace_state::Workspace;

#[derive(Clone, Copy)]
pub(crate) struct StartupPreferences {
    pub settings: Signal<Option<StartupSettings>>,
    changes: Coroutine<StartupSettings>,
}

impl StartupPreferences {
    pub fn update(mut self, edit: impl FnOnce(&mut StartupSettings)) {
        if let Some(settings) = self.settings.write().as_mut() {
            edit(settings);
            self.changes.send(settings.clone());
        }
    }

    pub fn open_folder(self, workspace: Workspace, path: PathBuf) {
        self.update(|settings| workspace.report(open_folder(workspace, settings, path)));
    }
}

fn open_folder(
    workspace: Workspace,
    settings: &mut StartupSettings,
    path: PathBuf,
) -> Result<(), String> {
    let library = Library::open(path.clone())
        .map_err(|error| format!("Unable to open {}: {error}", path.display()))?;
    let folder = library.label();
    workspace.open(Ok(library))?;
    settings.remember(folder);
    Ok(())
}

pub fn use_startup(workspace: Workspace) {
    let mut settings = use_signal(|| None::<StartupSettings>);
    let mut toast = tabi_ui::use_toast();
    let changes = use_coroutine(
        move |mut changes: UnboundedReceiver<StartupSettings>| async move {
            let mut store = match SettingsStore::connect().await {
                Ok(store) => store,
                Err(error) => {
                    toast.error(format!("Unable to load startup settings: {error}"));
                    settings.set(Some(StartupSettings::default()));
                    return;
                }
            };
            let mut current = store.startup().await.unwrap_or_else(|error| {
                toast.error(format!("Unable to load startup settings: {error}"));
                StartupSettings::default()
            });

            // Only apply the action once. Later edits affect the next launch.
            if let Some(path) = current.target().map(PathBuf::from) {
                let previous = current.recent.first().cloned();
                workspace.report(open_folder(workspace, &mut current, path));
                if current.recent.first() != previous.as_ref() {
                    if let Err(error) = store.save_startup(&current).await {
                        toast.error(format!("Unable to save recent folders: {error}"));
                    }
                }
            }
            settings.set(Some(current));
            while let Some(mut next) = changes.next().await {
                while let Ok(latest) = changes.try_recv() {
                    next = latest;
                }
                if let Err(error) = store.save_startup(&next).await {
                    toast.error(format!("Unable to save startup settings: {error}"));
                }
            }
        },
    );
    use_context_provider(|| StartupPreferences { settings, changes });
}

#[component]
pub fn RecentFolders() -> Element {
    let workspace = use_context::<Workspace>();
    let startup = use_context::<StartupPreferences>();
    let mut picker = workspace.show_folder_picker;
    let Some(settings) = (startup.settings)() else {
        return rsx! {};
    };
    rsx! {
        main { class: "workspace flex flex-1 min-w-0 overflow-auto bg-view-backgroundnormal text-(--ink)",
            section { class: "m-auto p-6 min-w-0 flex flex-col gap-2",
                h1 { class: "font-semibold", "Recent" }
                if let Some(error) = (workspace.error)() {
                    p { role: "alert", class: "wrap-anywhere", "{error}" }
                }
                if settings.recent.is_empty() {
                    p { class: "text-(--muted)", "No recent folders." }
                }
                for folder in settings.recent {
                    div { key: "{folder}", class: "flex gap-2 items-center",
                        a {
                            class: "text-view-foregroundlink cursor-pointer",
                            onclick: {
                                let path = PathBuf::from(&folder);
                                move |_| startup.open_folder(workspace, path.clone())
                            },
                            "{folder}"
                        }
                        Button {
                            class: "px-0! h-auto! cursor-pointer",
                            variant: ButtonVariant::GhostView,
                            title: "Remove from recent folders",
                            aria_label: "Remove {folder} from recent folders",
                            onclick: {
                                let folder = folder.clone();
                                move |_| startup.update(|settings| settings.forget(&folder))
                            },
                            Icon {
                                class: "text-view-foregroundlink",
                                icon: MdClose,
                            }
                        }
                    }
                }
                Button {
                    class: "cursor-pointer rounded-[5px] border border-(--rule) px-2 py-[5px] text-(--accent)",
                    onclick: move |_| picker.set(true),
                    "Open Folder…"
                }
            }
        }
    }
}

#[test]
fn only_successful_opens_move_a_folder_to_the_top() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    VirtualDom::new(super::MainView).in_scope(ScopeId::ROOT, || {
        let workspace = Workspace::new();
        let mut settings = StartupSettings::default();
        for dir in [&first, &second, &first] {
            open_folder(workspace, &mut settings, dir.path().into()).unwrap();
        }
        let label =
            |dir: &tempfile::TempDir| dir.path().canonicalize().unwrap().display().to_string();
        assert_eq!(settings.recent, [label(&first), label(&second)]);
        let before = settings.clone();
        assert!(open_folder(workspace, &mut settings, first.path().join("missing")).is_err());
        assert_eq!(settings, before);
        assert_eq!(
            workspace.library.read().as_ref().unwrap().label(),
            label(&first)
        );
    });
}
