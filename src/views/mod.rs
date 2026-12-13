mod main_view;
mod navbar_view;
mod settings_view;

use dioxus::prelude::*;

use crate::views::main_view::MainView;
use crate::views::navbar_view::NavbarView;
use crate::views::settings_view::SettingsView;

#[derive(Debug, Clone, Routable, PartialEq)]
#[rustfmt::skip]
pub enum Route {
    #[layout(NavbarView)]
    #[route("/")]
    MainView {},
    #[route("/settings")]
    SettingsView { },
}
