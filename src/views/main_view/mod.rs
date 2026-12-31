mod folder_tree;
pub mod markdown;
pub mod spelling;
#[cfg(feature = "desktop")]
pub mod startup;
mod text_editor;

use dioxus::prelude::*;

use self::folder_tree::FolderTree;
use self::text_editor::EditorTabs;
use crate::services::workspace_state::Workspace;

#[component]
pub fn WorkspaceTitle() -> Element {
    let workspace = use_context::<Workspace>();
    let active = workspace.active.read();
    let title = match active.as_deref() {
        Some(path) => format!("{} - Markdown X-Ray", path.rsplit('/').next().unwrap()),
        None => "Markdown X-Ray".to_owned(),
    };
    rsx! {
        document::Title { "{title}" }
    }
}

#[component]
pub fn MainView() -> Element {
    let workspace = use_context::<Workspace>();
    #[cfg(feature = "desktop")]
    if workspace.library.read().is_none() {
        return rsx! {
            startup::RecentFolders {}
        };
    }
    rsx! {
        main { class: "workspace grid min-w-0 flex-1 grid-rows-[100%] bg-view-backgroundnormal text-(--ink) compact:[--tree-default:34%]",
            FolderTree {}
            if workspace.active.read().is_some() {
                EditorTabs {}
            } else {
                p { class: "m-auto p-6 text-(--muted)",
                    if workspace.library.read().is_some() {
                        "Select a Markdown document or create one in Files."
                    } else {
                        "Open a folder to start editing."
                    }
                }
            }
        }
    }
}
