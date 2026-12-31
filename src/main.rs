#![allow(
    clippy::needless_return,
    clippy::single_char_add_str,
    clippy::useless_transmute
)]
#![warn(
    clippy::cast_lossless,
    //clippy::cast_possible_truncation,
    //clippy::cast_possible_wrap,
    clippy::redundant_type_annotations,
    //clippy::string_slice,
    clippy::verbose_file_reads
)]

mod services;
mod utils;
mod views;

use dioxus::prelude::*;
use tabi_ui::components::*;

use crate::views::navbar_view::NavbarView;

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/main.css");
const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

#[cfg(feature = "desktop")]
#[tokio::main(flavor = "multi_thread")]
async fn main() {
    use dioxus::desktop::Config;

    let mut config = Config::default();

    if cfg!(not(debug_assertions)) {
        config = config.with_menu(None);
    }

    tokio::task::unconstrained(async move {
        LaunchBuilder::new().with_cfg(config).launch(App);
    })
    .await;
}

#[cfg(feature = "web")]
fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    rsx! {
        document::Link { rel: "icon", href: FAVICON }
        document::Link { rel: "stylesheet", href: MAIN_CSS }
        document::Link { rel: "stylesheet", href: TAILWIND_CSS }

        TabiDefaultContext { class: "h-lvh w-lvw overflow-hidden", NavbarView {} }
    }
}
