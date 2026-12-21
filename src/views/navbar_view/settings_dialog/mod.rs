use dioxus::prelude::*;
use tabi_ui::components::*;

use crate::views::main_view::spelling::{languages, use_spelling_preferences};

#[component]
pub fn SettingsDialog(
    #[props(default)] open: ReadSignal<Option<bool>>,
    #[props(default)] on_open_change: Callback<bool>,
) -> Element {
    rsx! {
        Dialog { open, on_open_change,
            DialogContent { SettingsDialogCore {} }
        }
    }
}

#[component]
fn SettingsDialogCore() -> Element {
    rsx! {
        DialogHeader {
            DialogTitle { "Settings" }
            table {
                FormSection { label: "On startup" }
                FormEntry { label: "Action",
                    div { "TODO" }
                }
                FormSection { label: "Editor" }
                FormEntry { label: "Tab Size",
                    div { "TODO" }
                }
                FormSection { label: "Spelling" }
                SpellingControls {}
            }
        }
    }
}

#[component]
fn SpellingControls() -> Element {
    let preferences = use_spelling_preferences();
    let options = use_hook(languages);
    let Some(current) = (preferences.settings)() else {
        return rsx! {
            FormEntry { label: "Language", "Loading…" }
        };
    };
    let selected = current.language.unwrap_or_default();
    let label = options
        .iter()
        .find(|(code, _)| *code == selected)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| format!("{selected} (unavailable)"));
    rsx! {
        FormEntry { label: "Language",
            Select::<String> {
                value: Some(Some(selected.clone())),
                on_value_change: move |code: Option<String>| {
                    if let Some(code) = code {
                        preferences.update(|s| s.language = (!code.is_empty()).then_some(code));
                    }
                },
                SelectTrigger::<String> { aria_label: "Spelling language",
                    SelectValue::<String> { class: "text-start", placeholder: label }
                }
                SelectList::<String> {
                    for (index , (code , label)) in options.iter().enumerate() {
                        SelectOption::<String> {
                            key: "{code}",
                            index,
                            value: code.clone(),
                            text_value: label.clone(),
                            "{label}"
                        }
                    }
                }
            }
        }
        FormEntry { label: "Skip all uppercase words",
            Switch {
                aria_label: "Skip all uppercase words",
                value: Some(current.skip_uppercase),
                on_value_change: move |skip| preferences.update(|s| s.skip_uppercase = skip),
            }
        }
        FormEntry { label: "Ignored Words",
            TextArea {
                aria_label: "Ignored words",
                placeholder: "One word per line",
                value: Some(current.ignored_words),
                on_value_change: move |text: String| preferences.update(|s| s.ignored_words = text),
            }
        }
    }
}
