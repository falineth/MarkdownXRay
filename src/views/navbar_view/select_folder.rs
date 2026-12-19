use dioxus::prelude::*;

#[component]
pub fn SelectFolderButton(show_folder_picker: Signal<bool>) -> Element {
    #[cfg(not(feature = "desktop"))]
    {
        return rsx! {};
    }

    #[cfg(feature = "desktop")]
    {
        let handle_click_editor = use_callback(move |_| {
            show_folder_picker.set(true);
        });

        use tabi_ui::components::*;
        use tabi_ui::icons::MdFolderOpen;

        rsx! {
            DrawAction {
                icon: MdFolderOpen,
                label: "Editor",
                onclick: handle_click_editor,
            }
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

        use crate::services::library_data::Library;
        use crate::views::main_view::Workspace;

        let workspace = use_context::<Workspace>();

        let handle_select = use_callback(move |folder: PathBuf| {
            workspace.report(workspace.open(Library::open(folder.to_owned())));
        });

        rsx! {
            FolderPickerDialog { open: show_folder_picker, on_select: handle_select }
        }
    }
}
