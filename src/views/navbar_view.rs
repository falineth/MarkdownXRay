use dioxus::prelude::*;
use tabi_ui::components::*;
use tabi_ui::icons::{MdAutoStories, MdSettings};

use crate::views::Route;

/// Shared navbar component.
#[component]
pub fn NavbarView() -> Element {
    let nav = navigator();
    use_context_provider(super::main_view::Workspace::mock);

    let handle_click_editor = use_callback(move |_| {
        nav.replace(Route::MainView {});
    });

    let handle_click_settings = use_callback(move |_| {
        nav.replace(Route::SettingsView {});
    });

    rsx! {
        GlobalDraw {
            actions: rsx! {
                DrawAction { icon: MdAutoStories, label: "Editor", onclick: handle_click_editor }
                DrawAction { icon: MdSettings, label: "Settings", onclick: handle_click_settings }
            },
            Outlet::<Route> {}
        }
    }
}
