use dioxus::prelude::*;
use tabi_ui::components::*;

#[component]
pub fn SelectFolderButton(show_folder_picker: Signal<bool>) -> Element {
    #[cfg(not(feature = "desktop"))]
    {
        return rsx! {};
    }

    #[cfg(feature = "desktop")]
    {
        rsx! {
            Button { onclick: move |_| show_folder_picker.set(true), "Open folder" }
        }
    }
}

#[component]
pub fn SelectFolderDialog(show_folder_picker: Signal<bool>) -> Element {
    #[cfg(not(feature = "desktop"))]
    {
        return rsx! {};
    }

    #[cfg(feature = "desktop")]
    {
        use std::path::PathBuf;
        use tabi_ui::FolderPickerDialog;
        use crate::views::main_view::Workspace;
        use crate::services::library_data::Library;

        let workspace = use_context::<Workspace>();

        let handle_select = use_callback(move |folder: PathBuf| {
            workspace.report(workspace.open(Library::open(folder.to_owned())));
        });

        rsx! {
            FolderPickerDialog { open: show_folder_picker, on_select: handle_select }
        }
    }
}
