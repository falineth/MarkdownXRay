use dioxus::prelude::*;

#[component]
pub(super) fn StartupControls() -> Element {
    #[cfg(not(feature = "desktop"))]
    {
        return rsx! {};
    }

    #[cfg(feature = "desktop")]
    {
        use tabi_ui::components::*;

        use crate::services::app_data::StartupAction;
        use crate::views::main_view::startup::StartupPreferences;

        let preferences = use_context::<StartupPreferences>();
        let Some(current) = (preferences.settings)() else {
            return rsx! {};
        };
        let actions = [
            StartupAction::Recent,
            StartupAction::Continue,
            StartupAction::Specific,
        ];
        let label = |action| match action {
            StartupAction::Recent => "Recent Folder List",
            StartupAction::Continue => "Continue where you left off",
            StartupAction::Specific => "Open a specific folder",
        };
        let selected = current.action;
        rsx! {
            FormSection { label: "On startup" }
            FormEntry { label: "Action",
                div { class: "flex flex-col gap-1",
                    Select::<StartupAction> {
                        value: Some(Some(selected)),
                        on_value_change: move |action: Option<StartupAction>| {
                            if let Some(action) = action {
                                preferences.update(|s| s.action = action);
                            }
                        },
                        SelectTrigger::<StartupAction> { class: "w-full", aria_label: "Startup action",
                            SelectValue::<StartupAction> {
                                class: "text-start",
                                placeholder: label(selected),
                            }
                        }
                        SelectList::<StartupAction> {
                            for (index , action) in actions.into_iter().enumerate() {
                                SelectOption::<StartupAction> {
                                    key: "{index}",
                                    index,
                                    value: action,
                                    text_value: label(action).to_owned(),
                                    {label(action)}
                                }
                            }
                        }
                    }
                    TextInput {
                        aria_label: "Startup folder",
                        placeholder: "Folder path",
                        disabled: selected != StartupAction::Specific,
                        value: Some(current.folder),
                        on_value_change: move |folder| preferences.update(|s| s.folder = folder),
                    }
                }
            }
        }
    }
}
