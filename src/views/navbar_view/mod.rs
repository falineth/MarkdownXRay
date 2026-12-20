mod select_folder;

use dioxus::prelude::*;
use tabi_ui::components::*;
use tabi_ui::icons::MdSettings;

use crate::views::navbar_view::select_folder::{SelectFolderButton, SelectFolderDialog};
use crate::views::Route;

/// Shared navbar component.
#[component]
pub fn NavbarView() -> Element {
    let show_folder_picker = use_signal(bool::default);

    let nav = navigator();
    super::main_view::use_workspace();

    let handle_click_settings = use_callback(move |_| {
        nav.replace(Route::SettingsView {});
    });

    rsx! {
        super::main_view::WorkspaceTitle {}
        GlobalDraw {
            actions: rsx! {
                SelectFolderButton { show_folder_picker }
                DrawAction { icon: MdSettings, label: "Settings", onclick: handle_click_settings }
            },
            Outlet::<Route> {}

            SelectFolderDialog { show_folder_picker }
        }
    }
}
