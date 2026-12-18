mod services;
mod views;

use dioxus::prelude::*;
use tabi_ui::components::*;

use crate::views::Route;

const FAVICON: Asset = asset!("/assets/favicon.ico");
const MAIN_CSS: Asset = asset!("/assets/main.css");
const TAILWIND_CSS: Asset = asset!("/assets/tailwind.css");

#[cfg(all(feature = "desktop", not(feature = "desktop-blitz")))]
#[tokio::main(flavor = "multi_thread")]
async fn main() {
    tokio::task::unconstrained(async move {
        dioxus::launch(App);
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

        TabiDefaultContext { class: "h-lvh w-lvw overflow-hidden", Router::<Route> {} }
    }
}
