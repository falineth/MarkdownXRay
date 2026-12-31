use dioxus::prelude::*;
use tabi_ui::components::*;
use tabi_ui::icons::{MdChevronRight, MdCreateNewFolder, MdDelete, MdDescription, MdEdit};

use crate::services::library_data::{Directory, LibraryData};
use crate::services::workspace_state::Workspace;

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Create,
    Rename,
    Delete,
}

#[derive(Clone)]
struct Request {
    action: Action,
    path: String,
    folder: bool,
}

impl Request {
    fn destination(&self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if matches!(name, "" | "." | "..") || name.contains(['/', '\\', ':', '\0']) {
            return Err("Enter a single name without path separators or colons.".into());
        }
        let parent = if self.action == Action::Create {
            &self.path
        } else {
            self.path.rsplit_once('/').map_or("", |(parent, _)| parent)
        };
        let mut path = if parent.is_empty() {
            name.into()
        } else {
            format!("{parent}/{name}")
        };
        if !self.folder && !name.contains('.') {
            path.push_str(".md");
        }
        Ok(path)
    }
}

#[component]
fn TreeMenu(path: String, folder: bool) -> Element {
    let mut target = use_context::<Signal<Option<Request>>>();
    let root = path.is_empty();
    let prompt = use_callback(move |(event, action, folder): (MouseEvent, Action, bool)| {
        event.prevent_default();
        event.stop_propagation();
        target.set(Some(Request {
            action,
            path: path.clone(),
            folder,
        }));
    });
    rsx! {
        ContextMenu {
            if folder {
                MenuItem {
                    icon: MdDescription,
                    label: "New File…",
                    onclick: move |event| prompt.call((event, Action::Create, false)),
                }
                MenuItem {
                    icon: MdCreateNewFolder,
                    label: "New Folder…",
                    onclick: move |event| prompt.call((event, Action::Create, true)),
                }
            }
            if !root {
                MenuItem {
                    icon: MdEdit,
                    label: "Rename…",
                    onclick: move |event| prompt.call((event, Action::Rename, folder)),
                }
                MenuItem {
                    icon: MdDelete,
                    label: "Delete…",
                    onclick: move |event| prompt.call((event, Action::Delete, folder)),
                }
            }
        }
    }
}

fn dialog(request: Request, mut target: Signal<Option<Request>>, workspace: Workspace) -> Element {
    let close = move |open: bool| {
        if !open {
            target.set(None);
        }
    };
    let kind = if request.folder { "Folder" } else { "File" };
    if request.action == Action::Delete {
        let message = if request.folder {
            format!("Permanently delete “{}” and everything inside it, including files hidden from this tree? This cannot be undone.", request.path)
        } else {
            format!(
                "Permanently delete “{}”? This cannot be undone.",
                request.path
            )
        };
        let buttons = vec![
            ButtonDetails {
                text: "Cancel".into(),
                variant: ButtonVariant::Outline,
                handler: None,
            },
            ButtonDetails {
                text: "Delete".into(),
                variant: ButtonVariant::Destructive,
                handler: Some(Callback::new(move |_| {
                    workspace.report(workspace.delete(&request.path, request.folder));
                })),
            },
        ];
        return rsx! {
            MessageDialog {
                open: Some(true),
                title: "Delete {kind}?",
                message,
                buttons,
                on_open_change: close,
            }
        };
    }
    let rename = request.action == Action::Rename;
    let title = if rename { "Rename" } else { "New" };
    let default_value = if rename {
        request.path.rsplit('/').next().unwrap().to_owned()
    } else {
        String::new()
    };
    rsx! {
        TextInputDialog {
            open: Some(true),
            title: "{title} {kind}",
            default_value,
            placeholder: if request.folder { "Folder name" } else { "File name (e.g. Ideas.md)" },
            accept_text: if rename { "Rename" } else { "Create" },
            on_open_change: close,
            on_accept_value: move |name: String| {
                let path = match request.destination(&name) {
                    Ok(path) => path,
                    Err(error) => return Some(error),
                };
                let result = if rename {
                    workspace.rename(&request.path, &path, request.folder)
                } else {
                    workspace.create(&path, request.folder)
                };
                workspace.report(result.clone());
                result.err()
            },
        }
    }
}

const TREE_ROW: &str =
    "flex w-full cursor-pointer items-center gap-2 rounded-[5px] px-2 py-[7px] select-none";

fn rows<T>(tree: &Directory<T>, prefix: &str, workspace: Workspace) -> Element {
    rsx! {
        for (name , child) in &tree.folders {
            details { key: "dir-{name}",
                summary {
                    class: "list-none font-medium hover:bg-window-backgroundalternate",
                    oncontextmenu: move |event| event.stop_propagation(),
                    ContextMenuArea { class: "{TREE_ROW}",
                        Icon {
                            class: "arrow text-(--muted)",
                            icon: MdChevronRight,
                        }
                        span { class: "truncate", "{name}" }
                        TreeMenu { path: "{prefix}{name}", folder: true }
                    }
                }
                div { class: "pl-[19px]", {rows(child, &format!("{prefix}{name}/"), workspace)} }
            }
        }
        for name in tree.files.keys() {
            {
                let path = format!("{prefix}{name}");
                let current = workspace.active.read().as_ref() == Some(&path);
                rsx! {
                    div { key: "file-{name}", oncontextmenu: move |event| event.stop_propagation(),
                        ContextMenuArea {
                            button {
                                class: "{TREE_ROW} hover:bg-window-backgroundalternate aria-current:font-medium aria-current:text-(--accent) aria-current:bg-window-foregroundlink/14",
                                aria_current: if current { "true" },
                                onclick: move |_| workspace.report(workspace.select(path.clone())),
                                Icon {
                                    class: if current { "text-inherit" } else { "text-(--muted)" },
                                    icon: MdDescription,
                                }
                                span { class: "truncate", "{name}" }
                            }
                            TreeMenu { path: "{prefix}{name}", folder: false }
                        }
                    }
                }
            }
        }
    }
}

#[component]
pub fn FolderTree() -> Element {
    let workspace = use_context::<Workspace>();
    let target = use_context_provider(|| Signal::new(None::<Request>));
    let library = workspace.library.read();
    rsx! {
        aside {
            id: "file-tree",
            class: "file-tree overflow-auto bg-window-backgroundnormal text-(--ink)",
            aria_label: "Files",
            ContextMenuArea { class: "min-h-full",
                header { class: "flex h-[46px] items-center gap-2 border-b border-(--rule) px-4.5 text-[13px] font-semibold",
                    "Files"
                }
                div {
                    class: "flex flex-wrap gap-1.5 border-b border-(--rule) p-3 text-[13px] wrap-anywhere",
                    oncontextmenu: move |event| event.stop_propagation(),
                    if let Some(library) = library.as_ref() {
                        button {
                            class: "cursor-pointer rounded-[5px] border border-(--rule) px-2 py-[5px] text-(--accent)",
                            onclick: move |_| workspace.report(workspace.refresh()),
                            "Refresh"
                        }
                        small { class: "w-full text-(--muted)", "{library.label()}" }
                    }
                    if let Some(error) = (workspace.error)() {
                        p { class: "w-full font-semibold", role: "alert", "{error}" }
                    }
                }
                if let Some(library) = library.as_ref() {
                    TreeMenu { path: "", folder: true }
                    nav { class: "px-2 py-2.5 compact:px-0.5! compact:[&_details_button]:pl-4.5",
                        {rows(library.tree(), "", workspace)}
                    }
                }
            }
            if let Some(request) = target() {
                {dialog(request, target, workspace)}
            }
        }
        div {
            class: "tree-divider relative z-2 -mx-1 cursor-col-resize touch-none select-none",
            role: "separator",
            tabindex: "0",
            aria_label: "Files",
            aria_controls: "file-tree",
            aria_orientation: "vertical",
            title: "Drag or use arrow keys to resize. Double-click to reset.",
            onmounted: move |_| {
                document::eval(include_str!("tree_divider.js"));
            },
        }
    }
}
