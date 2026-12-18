mod services;
mod views;

use dioxus::prelude::*;
use tabi_ui::components::*;

use crate::views::navbar_view::NavbarView;

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/main.css");
const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

#[cfg(all(feature = "desktop", not(feature = "desktop-blitz")))]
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

#[cfg(all(feature = "desktop", feature = "desktop-blitz"))]
#[tokio::main(flavor = "multi_thread")]
async fn main() {
    tokio::task::unconstrained(async move {
        dioxus_native::launch(App);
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
