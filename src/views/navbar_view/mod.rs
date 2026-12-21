mod select_folder;
mod settings_dialog;

use dioxus::prelude::*;
use tabi_ui::components::*;
use tabi_ui::icons::MdSettings;

use crate::views::main_view::MainView;
use crate::views::navbar_view::select_folder::{SelectFolderButton, SelectFolderDialog};
use crate::views::navbar_view::settings_dialog::SettingsDialog;

/// Shared navbar component.
#[component]
pub fn NavbarView() -> Element {
    let show_folder_picker = use_signal(bool::default);

    super::main_view::use_workspace();

    let mut open_settings = use_signal(|| Some(false));

    let handle_open_settings_change = use_callback(move |value: bool| {
        open_settings.set(Some(value));
    });

    let handle_click_settings = use_callback(move |_| {
        open_settings.set(Some(true));
    });

    rsx! {
        super::main_view::WorkspaceTitle {}
        GlobalDraw {
            actions: rsx! {
                SelectFolderButton { show_folder_picker }
                DrawAction { icon: MdSettings, label: "Settings", onclick: handle_click_settings }
            },
            MainView {}

            SelectFolderDialog { show_folder_picker }
            SettingsDialog {
                open: open_settings,
                on_open_change: handle_open_settings_change,
            }
        }
    }
}
