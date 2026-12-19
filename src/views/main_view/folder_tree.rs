use dioxus::prelude::*;
use tabi_ui::components::*;
use tabi_ui::icons::{MdChevronRight, MdCreateNewFolder, MdDescription};

use super::Workspace;
use crate::services::library_data::{Directory, LibraryData};
use crate::views::main_view::select_folder::{SelectFolderButton, SelectFolderDialog};

#[derive(Clone)]
struct CreateTarget {
    prefix: String,
    folder: bool,
}

impl CreateTarget {
    fn path(&self, name: &str) -> Result<String, String> {
        let name = name.trim();
        if matches!(name, "" | "." | "..") || name.contains(['/', '\\', ':', '\0']) {
            return Err("Enter a single name without path separators or colons.".into());
        }
        let mut path = format!("{}{name}", self.prefix);
        if !self.folder && !name.contains('.') {
            path.push_str(".md");
        }
        Ok(path)
    }
}

#[component]
fn CreateMenu(prefix: String) -> Element {
    let mut target = use_context::<Signal<Option<CreateTarget>>>();
    let prompt = use_callback(move |(event, folder): (MouseEvent, bool)| {
        // Keep menu clicks from toggling the folder summary.
        event.prevent_default();
        target.set(Some(CreateTarget {
            prefix: prefix.clone(),
            folder,
        }));
    });
    rsx! {
        ContextMenu {
            MenuItem {
                icon: MdDescription,
                label: "New File…",
                onclick: move |event| prompt.call((event, false)),
            }
            MenuItem {
                icon: MdCreateNewFolder,
                label: "New Folder…",
                onclick: move |event| prompt.call((event, true)),
            }
        }
    }
}

fn rows<T>(tree: &Directory<T>, prefix: &str, workspace: Workspace) -> Element {
    rsx! {
        for (name , child) in &tree.folders {
            details { key: "dir-{name}",
                summary { oncontextmenu: move |event| event.stop_propagation(),
                    ContextMenuArea { class: "folder-row",
                        Icon { class: "arrow", icon: MdChevronRight }
                        "{name}"
                        CreateMenu { prefix: "{prefix}{name}/" }
                    }
                }
                div { class: "tree-children", {rows(child, &format!("{prefix}{name}/"), workspace)} }
            }
        }
        for name in tree.files.keys() {
            {
                let path = format!("{prefix}{name}");
                rsx! {
                    button {
                        key: "file-{name}",
                        class: "file-row",
                        oncontextmenu: move |event| event.stop_propagation(),
                        aria_current: if workspace.active.read().as_ref() == Some(&path) { "true" },
                        onclick: move |_| workspace.report(workspace.select(path.clone())),
                        Icon { icon: MdDescription }
                        span { "{name}" }
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn FolderTree() -> Element {
    let show_folder_picker = use_signal(bool::default);
    let workspace = use_context::<Workspace>();
    let mut target = use_context_provider(|| Signal::new(None::<CreateTarget>));
    let library = workspace.library.read();
    rsx! {
        aside { id: "file-tree", class: "file-tree", aria_label: "Files",
            ContextMenuArea { class: "tree-root",
                header { "Files" }
                div {
                    class: "file-actions",
                    oncontextmenu: move |event| event.stop_propagation(),
                    SelectFolderButton { show_folder_picker }
                    if let Some(library) = library.as_ref() {
                        button { onclick: move |_| workspace.report(workspace.refresh()),
                            "Refresh"
                        }
                        small { "{library.label()}" }
                    }
                    if let Some(error) = (workspace.error)() {
                        p { role: "alert", "{error}" }
                        if (workspace.dirty)() {
                            button {
                                onclick: move |_| {
                                    workspace.show(None, String::new());
                                    workspace.report(workspace.refresh());
                                },
                                "Discard edits"
                            }
                        }
                    }
                }
                if let Some(library) = library.as_ref() {
                    CreateMenu { prefix: "" }
                    nav { {rows(library.tree(), "", workspace)} }
                }
            }
            if let Some(request) = target() {
                TextInputDialog {
                    open: Some(true),
                    title: if request.folder { "New Folder" } else { "New File" },
                    placeholder: if request.folder { "Folder name" } else { "File name (e.g. Ideas.md)" },
                    accept_text: "Create",
                    on_open_change: move |open: bool| {
                        if !open {
                            target.set(None);
                        }
                    },
                    on_accept_value: move |name: String| {
                        let path = match request.path(&name) {
                            Ok(path) => path,
                            Err(error) => return Some(error),
                        };
                        let result = workspace.create(&path, request.folder);
                        workspace.report(result.clone());
                        result.err()
                    },
                }
            }
        }
        div {
            class: "tree-divider",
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
        if show_folder_picker() {
            SelectFolderDialog { show_folder_picker }
        }
    }
}
