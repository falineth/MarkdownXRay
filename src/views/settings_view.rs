use dioxus::prelude::*;

/// Blog page
#[component]
pub fn SettingsView() -> Element {
    rsx! {
        div { id: "settings",

            // Content
            h1 { "Settings" }
            p { "Settings Page" }
        }
    }
}
